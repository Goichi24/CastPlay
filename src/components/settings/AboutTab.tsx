import { useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  Copy,
  Download,
  RefreshCw,
  Terminal,
  Trash2,
} from "lucide-react";
import castplayLogo from "../../assets/castplay-logo.png";
import { UIStrings } from "../../i18n";
import { UpdateCheckResult, UpdaterProgressEvent } from "../../types";

interface AboutTabProps {
  t: UIStrings;
  appVersion: string;
  autoCheckUpdates: boolean;
  logs: string[];
  updateInfo: UpdateCheckResult | null;
  updateProgress: UpdaterProgressEvent | null;
  checkingUpdate: boolean;
  updateStatusText: string;
  onToggleAutoCheckUpdates: (enable: boolean) => void;
  onCheckForUpdates: () => void;
  onInstallUpdate: () => void;
  onCopyDiagnosticReport: () => void;
  onClearLogs: () => void;
}

export function AboutTab({
  t,
  appVersion,
  autoCheckUpdates,
  logs,
  updateInfo,
  updateProgress,
  checkingUpdate,
  updateStatusText,
  onToggleAutoCheckUpdates,
  onCheckForUpdates,
  onInstallUpdate,
  onCopyDiagnosticReport,
  onClearLogs,
}: AboutTabProps) {
  const [showLogs, setShowLogs] = useState(false);
  const isInstalling =
    updateProgress?.stage === "downloading" ||
    updateProgress?.stage === "verifying" ||
    updateProgress?.stage === "applying";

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
              <span className="version-pill">v{appVersion}</span>
            </div>
            <span className="setting-desc">
              {t.aboutSubtitle} • {t.aboutAuthorLabel}{" "}
              <strong style={{ color: "var(--accent)" }}>By.Goichi24</strong>
            </span>
            <span className="setting-desc">{t.aboutDesc}</span>
          </div>
        </div>
      </div>

      {/* Auto-Updater Card */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.updaterTitle}</span>
            <span className="setting-desc">
              {updateStatusText || t.updaterDesc}
            </span>
          </div>
          <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
            {updateInfo?.updateAvailable && updateInfo.updateMode !== "none" && (
              <button
                type="button"
                className="glass-btn primary"
                disabled={isInstalling}
                onClick={onInstallUpdate}
              >
                <Download size={13} />
                {t.updaterInstallNow} (v{updateInfo.latestVersion})
              </button>
            )}
            <button
              type="button"
              className="glass-btn"
              disabled={checkingUpdate || isInstalling}
              onClick={onCheckForUpdates}
            >
              <RefreshCw size={13} />
              {checkingUpdate ? t.updaterChecking : t.updaterCheckBtn}
            </button>
          </div>
        </div>

        {isInstalling && updateProgress && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6, marginTop: 6 }}>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{ width: `${Math.min(100, Math.max(0, updateProgress.percent))}%` }}
              />
            </div>
            <span className="setting-desc">{updateProgress.message}</span>
          </div>
        )}

        <div className="setting-row" style={{ marginTop: 6 }}>
          <div className="setting-meta">
            <span className="setting-desc">{t.updaterAutoCheckTitle}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={autoCheckUpdates}
            className={`toggle-switch ${autoCheckUpdates ? "checked" : ""}`}
            onClick={() => onToggleAutoCheckUpdates(!autoCheckUpdates)}
          />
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
            <div className="stack-item-title">Rust mDNS, WASAPI2 &amp; Auto-Updater</div>
            <div className="stack-item-desc">
              Adapter-bound mDNS, per-app WASAPI volume/mute &amp; SHA-256 self-updating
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
