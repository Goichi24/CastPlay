import { useState } from "react";
import { ChevronDown, ChevronUp, Copy, Terminal, Trash2 } from "lucide-react";
import castplayLogo from "../../assets/castplay-logo.png";
import { UIStrings } from "../../i18n";

interface AboutTabProps {
  t: UIStrings;
  logs: string[];
  onCopyDiagnosticReport: () => void;
  onClearLogs: () => void;
}

export function AboutTab({ t, logs, onCopyDiagnosticReport, onClearLogs }: AboutTabProps) {
  const [showLogs, setShowLogs] = useState(false);

  return (
    <>
      <div className="glass-card">
        <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
          <img
            src={castplayLogo}
            alt="CastPlay Logo"
            style={{ width: 64, height: 64, borderRadius: 16, flexShrink: 0 }}
          />
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
              <span style={{ fontSize: 20, fontWeight: 700 }}>CastPlay</span>
              <span className="version-pill">v1.5.0</span>
            </div>
            <span className="setting-desc">
              {t.aboutSubtitle} • {t.aboutAuthorLabel}{" "}
              <strong style={{ color: "var(--accent)" }}>By.Goichi24</strong>
            </span>
            <span className="setting-desc">{t.aboutDesc}</span>
          </div>
        </div>
      </div>

      {/* Diagnostic Logs Card */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.diagTitle}</span>
            <span className="setting-desc">{t.diagDesc}</span>
          </div>
          <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
            <button
              type="button"
              className="glass-btn primary"
              onClick={onCopyDiagnosticReport}
            >
              <Copy size={13} />
              {t.diagCopyBtn}
            </button>
            <button
              type="button"
              className="glass-btn"
              onClick={() => setShowLogs((v) => !v)}
            >
              <Terminal size={13} />
              {showLogs ? t.diagHideLogs : t.diagShowLogs}
              {showLogs ? <ChevronUp size={13} /> : <ChevronDown size={13} />}
            </button>
          </div>
        </div>

        {showLogs && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6, marginTop: 6 }}>
            <div className="log-viewer" style={{ maxHeight: 180 }}>
              {logs.length === 0 ? (
                <div className="log-line" style={{ opacity: 0.6 }}>
                  {t.sysLogsEmpty}
                </div>
              ) : (
                logs.map((line, i) => (
                  <div key={i} className="log-line">
                    {line}
                  </div>
                ))
              )}
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end" }}>
              <button type="button" className="glass-btn" onClick={onClearLogs}>
                <Trash2 size={13} />
                {t.sysClear}
              </button>
            </div>
          </div>
        )}
      </div>

      <div className="glass-card">
        <span className="setting-title">{t.aboutTechTitle}</span>
        <div className="stack-grid">
          <div className="stack-item">
            <div className="stack-item-title">Rust + Tauri v2 + Tokio Async</div>
            <div className="stack-item-desc">
              Non-blocking async backend with Mutex, Debounce, CancellationToken &amp; Job Objects
            </div>
          </div>
          <div className="stack-item">
            <div className="stack-item-title">Liquid Glass (Win32 Acrylic)</div>
            <div className="stack-item-desc">
              Real OS desktop translucency with 4-level continuous opacity slider &amp; native corners
            </div>
          </div>
          <div className="stack-item">
            <div className="stack-item-title">UxPlay + GStreamer D3D11</div>
            <div className="stack-item-desc">
              GPU H.264 / H.265 decoding, Zero-CPU MP4 recording &amp; Auto-Crop Screenshot
            </div>
          </div>
          <div className="stack-item">
            <div className="stack-item-title">Rust mDNS &amp; WASAPI2 Branding</div>
            <div className="stack-item-desc">
              Adapter-selectable mDNS (LAN/Wi-Fi/VPN) + Windows Volume Mixer branding
            </div>
          </div>
        </div>
      </div>

      <div className="glass-card">
        <span className="setting-title">{t.aboutReleaseTitle}</span>
        <ul className="release-list">
          {t.aboutReleaseNotes.map((note, idx) => (
            <li key={idx}>{note}</li>
          ))}
        </ul>
      </div>
    </>
  );
}
