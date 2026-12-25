/**
 * CastPlay Feedback Worker (Cloudflare Workers -> GitHub Issues)
 *
 * Accepts POST JSON feedback from CastPlay's About tab, validates and sanitizes
 * all fields, enforces per-IP rate limiting via Cloudflare Cache API, and opens
 * a formatted GitHub Issue on `Goichi24/CastPlay` (GitHub emails the owner automatically).
 *
 * Required Cloudflare Worker Secret:
 *   - GITHUB_TOKEN : Fine-Grained Personal Access Token with `Issues: Read and write`
 *                    scoped strictly to `Goichi24/CastPlay`.
 * Optional Environment Variable:
 *   - GITHUB_REPO  : Target repository in `owner/repo` format (default: "Goichi24/CastPlay").
 */

const DEFAULT_REPO = "Goichi24/CastPlay";
const MAX_BODY_BYTES = 16 * 1024;
const MIN_MESSAGE_CHARS = 5;
const MAX_MESSAGE_CHARS = 2000;
const MAX_CONTACT_CHARS = 120;
const MAX_DIAG_CHARS = 1600;

// Rate limit: max 5 submissions per IP per 10 minutes
const RATE_LIMIT_MAX = 5;
const RATE_LIMIT_WINDOW_SEC = 600;

const CATEGORY_MAP = {
  bug: { label: "bug", prefix: "[Bug]", display: "Bug Report" },
  bug_report: { label: "bug", prefix: "[Bug]", display: "Bug Report" },
  feature: { label: "enhancement", prefix: "[Feature]", display: "Feature Request" },
  feature_request: { label: "enhancement", prefix: "[Feature]", display: "Feature Request" },
  general: { label: "feedback", prefix: "[Feedback]", display: "General Feedback" },
};

function jsonResponse(body, status = 200, extraHeaders = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "POST, OPTIONS",
      "Access-Control-Allow-Headers": "Content-Type",
      "Cache-Control": "no-store",
      ...extraHeaders,
    },
  });
}

function stripControlChars(str) {
  // Keep \n and \t, strip all other ASCII control characters
  return String(str ?? "").replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/g, "");
}

function sanitizeMarkdown(str, maxLen) {
  let clean = stripControlChars(str).trim();
  if (clean.length > maxLen) {
    clean = clean.slice(0, maxLen);
  }
  // Prevent raw HTML/XSS injection, fence breakouts, and unintended GitHub @mentions
  clean = clean
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/```/g, "` ` `")
    .replace(/(^|[\s(])@([a-zA-Z0-9-]+)/g, "$1`@$2`");
  return clean;
}

function sanitizeCodeBlock(str, maxLen) {
  let clean = stripControlChars(str).trim();
  if (clean.length > maxLen) {
    clean = clean.slice(0, maxLen);
  }
  return clean.replace(/```/g, "'''");
}

function sanitizeSingleLine(str, maxLen) {
  return sanitizeMarkdown(String(str ?? "").replace(/[\r\n]+/g, " "), maxLen);
}

async function checkRateLimit(request) {
  const ip =
    request.headers.get("CF-Connecting-IP") ||
    request.headers.get("X-Forwarded-For")?.split(",")[0]?.trim() ||
    "unknown";

  const bucket = Math.floor(Date.now() / 1000 / RATE_LIMIT_WINDOW_SEC);
  const cacheKey = new Request(`https://rate-limit.castplay.internal/fb/${encodeURIComponent(ip)}/${bucket}`);
  const cache = caches.default;

  const existing = await cache.match(cacheKey);
  let count = 0;
  if (existing) {
    const parsed = Number.parseInt(await existing.text(), 10);
    if (Number.isFinite(parsed) && parsed > 0) {
      count = parsed;
    }
  }

  if (count >= RATE_LIMIT_MAX) {
    return { allowed: false, remaining: 0 };
  }

  const nextCount = count + 1;
  await cache.put(
    cacheKey,
    new Response(String(nextCount), {
      headers: { "Cache-Control": `public, max-age=${RATE_LIMIT_WINDOW_SEC}` },
    })
  );

  return { allowed: true, remaining: RATE_LIMIT_MAX - nextCount };
}

export default {
  async fetch(request, env) {
    if (request.method === "OPTIONS") {
      return new Response(null, {
        status: 204,
        headers: {
          "Access-Control-Allow-Origin": "*",
          "Access-Control-Allow-Methods": "POST, OPTIONS",
          "Access-Control-Allow-Headers": "Content-Type",
          "Access-Control-Max-Age": "86400",
        },
      });
    }

    if (request.method !== "POST") {
      return jsonResponse({ ok: false, error: "Method Not Allowed. Use POST / with JSON body." }, 405);
    }

    if (!env.GITHUB_TOKEN) {
      return jsonResponse({ ok: false, error: "Worker misconfigured: missing GITHUB_TOKEN secret." }, 500);
    }

    // Per-IP Rate Limit (5 requests / 10 minutes)
    const rate = await checkRateLimit(request);
    if (!rate.allowed) {
      return jsonResponse(
        { ok: false, error: "Too many feedback submissions. Please try again in 10 minutes." },
        429,
        { "Retry-After": String(RATE_LIMIT_WINDOW_SEC) }
      );
    }

    // Read & bound raw body size
    let rawText;
    try {
      rawText = await request.text();
    } catch {
      return jsonResponse({ ok: false, error: "Unable to read request body." }, 400);
    }
    if (new TextEncoder().encode(rawText).length > MAX_BODY_BYTES) {
      return jsonResponse({ ok: false, error: "Payload too large." }, 413);
    }

    let payload;
    try {
      payload = JSON.parse(rawText);
    } catch {
      return jsonResponse({ ok: false, error: "Invalid JSON payload." }, 400);
    }

    if (!payload || typeof payload !== "object") {
      return jsonResponse({ ok: false, error: "JSON body must be an object." }, 400);
    }

    const catKey = String(payload.category ?? "general").trim().toLowerCase();
    const cat = CATEGORY_MAP[catKey];
    if (!cat) {
      return jsonResponse({ ok: false, error: "Invalid category. Expected bug, feature, or general." }, 400);
    }

    const rawMessage = stripControlChars(payload.message).trim();
    const msgChars = Array.from(rawMessage).length;
    if (msgChars < MIN_MESSAGE_CHARS || msgChars > MAX_MESSAGE_CHARS) {
      return jsonResponse(
        {
          ok: false,
          error: `Message length must be between ${MIN_MESSAGE_CHARS} and ${MAX_MESSAGE_CHARS} characters.`,
        },
        400
      );
    }

    const safeMessage = sanitizeMarkdown(rawMessage, MAX_MESSAGE_CHARS);
    const safeContact = sanitizeSingleLine(payload.contact || "", MAX_CONTACT_CHARS);
    const safeVersion = sanitizeSingleLine(payload.app_version || "unknown", 32);
    const safeOs = sanitizeSingleLine(payload.os_info || "unknown", 120);
    const safeLang = sanitizeSingleLine(payload.language || "unknown", 16);
    const safeDiag = sanitizeCodeBlock(payload.diagnostics_summary || "", MAX_DIAG_CHARS);

    const firstLine = rawMessage
      .split(/\r?\n/)
      .map((l) => l.trim())
      .find((l) => l.length > 0) || cat.display;
    const titleSummary = sanitizeSingleLine(firstLine, 72);
    const issueTitle = `${cat.prefix} ${titleSummary}`;

    const sections = [
      `## ${cat.display}`,
      safeMessage,
      "",
      "## Metadata",
      `- **App Version:** \`v${safeVersion}\``,
      `- **OS:** ${safeOs}`,
      `- **UI Language:** \`${safeLang}\``,
    ];

    if (safeContact) {
      sections.push(`- **Contact:** ${safeContact}`);
    }

    if (safeDiag) {
      sections.push("", "## System Info (Sanitized)", "```text", safeDiag, "```");
    }

    sections.push("", "---", "_Submitted via CastPlay In-App Feedback_");

    const repo = String(env.GITHUB_REPO || DEFAULT_REPO).trim();
    const ghUrl = `https://api.github.com/repos/${repo}/issues`;

    const ghResp = await fetch(ghUrl, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${env.GITHUB_TOKEN}`,
        Accept: "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "CastPlay-Feedback-Worker/1.0",
        "Content-Type": "application/json",
      },
      body: JSON.stringify({
        title: issueTitle,
        body: sections.join("\n"),
        labels: ["user-feedback", cat.label],
      }),
    });

    if (!ghResp.ok) {
      const errText = await ghResp.text().catch(() => "");
      return jsonResponse(
        {
          ok: false,
          error: `GitHub API error (HTTP ${ghResp.status})`,
          details: errText.slice(0, 200),
        },
        502
      );
    }

    const issue = await ghResp.json();
    return jsonResponse(
      {
        ok: true,
        issue_number: issue.number,
      },
      201
    );
  },
};
