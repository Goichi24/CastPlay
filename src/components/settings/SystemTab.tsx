import { useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Copy,
  Download,
  ExternalLink,
  FolderSearch,
  RefreshCw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { UIStrings } from "../../i18n";
import { SystemDiagnostics } from "../../types";

interface SystemTabProps {
  t: UIStrings;
  diagnostics: SystemDiagnostics;
  isDownloading: boolean;
  downloadProgress: number;
  downloadStatus: string;
  logs: string[];
  onRefresh: () => void;
  onCopyLogs: () => void;
  onClearLogs: () => void;
}

export function SystemTab({
  t,
  diagnostics,
  isDownloading,
  downloadProgress,
  downloadStatus,
  logs,
  onRefresh,
  onCopyLogs,
  onClearLogs,
}: SystemTabProps) {
  const logBoxRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const el = logBoxRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [logs.length]);

  const handleBrowseEngine = async () => {
    const selected = await open({
      title: t.sysBrowseTitle,
      multiple: false,
      filters: [{ name: "UxPlay Executable", extensions: ["exe"] }],
    });
    if (typeof selected === "string" && selected.length > 0) {
      await invoke("set_custom_engine_path", { path: selected });
    }
  };

  return (
    <>
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <span className="setting-title">{t.sysEngineTitle}</span>
              <span className={`status-badge ${diagnostics.engineFound ? "ok" : "warn"}`}>
                {diagnostics.engineFound ? t.sysReady : t.sysMissing}
              </span>
            </div>
            <span className="setting-desc" style={{ wordBreak: "break-all" }}>
              {diagnostics.engineFound ? diagnostics.enginePath : t.sysMissingDesc}
            </span>
          </div>
          <div style={{ display: "flex", gap: 8, flexShrink: 0 }}>
            <button
              type="button"
              className="glass-btn primary"
              disabled={isDownloading}
              onClick={() => void invoke("download_engine")}
            >
              <Download size={14} />
              {t.sysAutoDownload}
            </button>
            <button type="button" className="glass-btn" onClick={() => void handleBrowseEngine()}>
              <FolderSearch size={14} />
              {t.sysBrowse}
            </button>
          </div>
        </div>

        {isDownloading && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{ width: `${Math.min(100, Math.max(0, downloadProgress))}%` }}
              />
            </div>
            <span className="setting-desc">{downloadStatus}</span>
          </div>
        )}
      </div>

      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              <span className="setting-title">{t.sysMdnsTitle}</span>
              <span className="status-badge ok">{t.sysReady}</span>
            </div>
            <span className="setting-desc">
              {diagnostics.bonjourRunning ? t.sysMdnsBonjourActive : t.sysMdnsBuiltinActive}
            </span>
          </div>
          <button
            type="button"
            className="glass-btn"
            onClick={() => void invoke("open_bonjour_page")}
          >
            <ExternalLink size={14} />
            {t.sysBonjourBtn}
          </button>
        </div>
      </div>

      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.sysFirewallTitle}</span>
            <span className="setting-desc">
              IP: {diagnostics.localIpAddress} ({diagnostics.networkInterfaceName})
              {diagnostics.physicalMacAddress ? ` • MAC: ${diagnostics.physicalMacAddress}` : ""}
            </span>
          </div>
          <div style={{ display: "flex", gap: 8, flexShrink: 0 }}>
            <button
              type="button"
              className="glass-btn"
              onClick={() => void invoke("configure_firewall")}
            >
              <ShieldCheck size={14} />
              {t.sysFirewallBtn}
            </button>
            <button type="button" className="glass-btn" onClick={onRefresh}>
              <RefreshCw size={14} />
              {t.sysRefreshBtn}
            </button>
          </div>
        </div>
      </div>

      <div className="glass-card">
        <div className="setting-row">
          <span className="setting-title">{t.sysLogsTitle}</span>
          <div style={{ display: "flex", gap: 6 }}>
            <button type="button" className="glass-btn" onClick={onCopyLogs}>
              <Copy size={13} />
              {t.sysCopy}
            </button>
            <button type="button" className="glass-btn" onClick={onClearLogs}>
              <Trash2 size={13} />
              {t.sysClear}
            </button>
          </div>
        </div>
        <div ref={logBoxRef} className="log-viewer">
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
      </div>
    </>
  );
}
