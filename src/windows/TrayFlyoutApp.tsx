import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ExternalLink, Power, Volume2, VolumeX } from "lucide-react";
import castplayLogo from "../assets/castplay-logo.png";
import { getStrings } from "../i18n";
import { AppStateSnapshot } from "../types";
import { applyAccentCssVariables, DEFAULT_ACCENT_HEX } from "../utils/accent";

function opacityModeFromValue(opacity: number): "clear" | "normal" | "frosted" | "solid" {
  if (opacity <= 5) return "clear";
  if (opacity >= 96) return "solid";
  if (opacity >= 55) return "frosted";
  return "normal";
}

export function TrayFlyoutApp() {
  const [appState, setAppState] = useState<AppStateSnapshot | null>(null);
  const [busy, setBusy] = useState(false);
  const [liveVolume, setLiveVolume] = useState<number>(100);
  const [sessionText, setSessionText] = useState<string>("");
  const [recText, setRecText] = useState<string>("● REC 00:00");

  useEffect(() => {
    let disposed = false;

    void invoke<AppStateSnapshot>("get_app_state")
      .then((snap) => {
        if (!disposed) {
          setAppState(snap);
          setLiveVolume(snap.streamVolume ?? 100);
        }
      })
      .catch(() => {});

    const unlistenPromise = listen<AppStateSnapshot>("app-state-changed", (e) => {
      if (!disposed) {
        setAppState(e.payload);
        setLiveVolume(e.payload.streamVolume ?? 100);
      }
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void invoke("hide_tray_flyout");
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      disposed = true;
      window.removeEventListener("keydown", onKeyDown);
      void unlistenPromise.then((un) => un());
    };
  }, []);

  const isDark = appState?.effectiveDarkMode ?? true;
  const transparencyOn = appState?.windowsTransparencyEnabled ?? true;
  const glassOpacity = appState?.settings.GlassOpacity ?? 33;
  const effectiveAccent = appState?.effectiveAccentColor || DEFAULT_ACCENT_HEX;
  const t = getStrings(appState?.effectiveLanguage ?? "th");

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", isDark ? "dark" : "light");
    document.documentElement.setAttribute("data-transparency", transparencyOn ? "on" : "off");
    document.documentElement.setAttribute("data-opacity-mode", opacityModeFromValue(glassOpacity));
  }, [isDark, transparencyOn, glassOpacity]);

  useEffect(() => {
    applyAccentCssVariables(effectiveAccent);
  }, [effectiveAccent]);

  // Pause idle CSS animations when Tray Flyout is hidden so WebView2 uses 0% GPU
  useEffect(() => {
    const syncVisibility = () => {
      document.documentElement.setAttribute("data-hidden", document.hidden ? "true" : "false");
    };
    syncVisibility();
    document.addEventListener("visibilitychange", syncVisibility);
    return () => document.removeEventListener("visibilitychange", syncVisibility);
  }, []);

  const isRunning = appState?.isRunning ?? false;
  const receiverState = appState?.receiverState ?? "Stopped";
  const isMuted = appState?.streamMuted ?? false;

  useEffect(() => {
    const connStart = appState?.connectedStartedAtMs ?? null;
    const recStart = appState?.isRecording ? appState?.recordingStartedAtMs ?? null : null;
    if (!connStart && !recStart) {
      setSessionText("");
      setRecText("● REC 00:00");
      return;
    }
    const fmt = (ms: number) => {
      const sec = Math.max(0, Math.floor((Date.now() - ms) / 1000));
      const h = Math.floor(sec / 3600);
      const m = Math.floor((sec % 3600) / 60);
      const s = sec % 60;
      const pad = (n: number) => String(n).padStart(2, "0");
      return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
    };
    const update = () => {
      setSessionText(connStart ? fmt(connStart) : "");
      setRecText(recStart ? `● REC ${fmt(recStart)}` : "● REC 00:00");
    };
    update();
    const id = window.setInterval(update, 1000);
    return () => window.clearInterval(id);
  }, [appState?.connectedStartedAtMs, appState?.isRecording, appState?.recordingStartedAtMs]);

  const handleToggleMute = async () => {
    try {
      await invoke<boolean>("toggle_stream_mute");
    } catch {
      // Ignore
    }
  };

  const handleVolumeChange = (vol: number, persist: boolean) => {
    const clamped = Math.max(0, Math.min(100, Math.round(vol)));
    setLiveVolume(clamped);
    void invoke("set_stream_volume", { volume: clamped, persist });
  };

  const dotClass =
    receiverState === "Connected"
      ? "connected"
      : receiverState === "Starting" || receiverState === "WaitingForDevice"
        ? "waiting"
        : receiverState === "Error"
          ? "error"
          : "stopped";

  const orbStateClass =
    receiverState === "Connected"
      ? "orb-state-connected"
      : receiverState === "Starting" || receiverState === "WaitingForDevice"
        ? "orb-state-waiting"
        : receiverState === "Error"
          ? "orb-state-error"
          : "orb-state-stopped";

  const handleToggle = async () => {
    if (busy) return;
    setBusy(true);
    try {
      await invoke("toggle_receiver");
    } catch {
      // Handled via Rust event toast
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="tray-shell">
      <div className="tray-header">
        <img src={castplayLogo} alt="CastPlay" className="tray-logo" />
        <div className="tray-identity">
          <div className="tray-title-row">
            <span className="tray-app-name">CastPlay</span>
            <span className={`tray-dot ${dotClass}`} />
          </div>
          <div className="tray-device-name">
            {appState?.isConnected && appState.connectedDeviceName
              ? appState.connectedDeviceName
              : appState?.settings.DeviceName || "CastPlay TV"}
          </div>
          {(sessionText || (appState?.isRecording && appState?.recordingStartedAtMs)) && (
            <div className="tray-live-badges">
              {sessionText && <span className="tray-timer-pill">{sessionText}</span>}
              {appState?.isRecording && appState?.recordingStartedAtMs && (
                <span className="rec-badge tray-rec-badge">{recText}</span>
              )}
            </div>
          )}
        </div>
        <span className={`tray-mini-badge ${isRunning ? "is-on" : "is-off"}`}>
          {isRunning ? "ON" : "OFF"}
        </span>
      </div>

      {/* Mini Liquid Glass Power Orb (matches Main Window 1:1) */}
      <div className="tray-orb-stage">
        <div className={`orb-container tray-orb ${orbStateClass}`}>
          <div className="power-orb-halo">
            <span className="power-orb-pulse" />
            <button
              type="button"
              className="power-orb-btn"
              aria-label={isRunning ? t.trayStop : t.trayStart}
              title={isRunning ? t.trayStop : t.trayStart}
              disabled={busy}
              onClick={() => void handleToggle()}
            >
              <Power size={28} strokeWidth={2.2} className="power-orb-icon" />
            </button>
          </div>
        </div>
      </div>

      {/* Synced Audio Mute & Volume Slider */}
      <div className="tray-audio-strip">
        <button
          type="button"
          className={`tray-mute-btn ${isMuted ? "muted" : ""}`}
          title={isMuted ? t.unmute : t.mute}
          aria-label={isMuted ? t.unmute : t.mute}
          onClick={() => void handleToggleMute()}
        >
          {isMuted || liveVolume === 0 ? <VolumeX size={14} /> : <Volume2 size={14} />}
        </button>
        <input
          type="range"
          min={0}
          max={100}
          step={1}
          value={isMuted ? 0 : liveVolume}
          className="tray-volume-slider"
          aria-label={t.streamVolumeLabel}
          onChange={(e) => handleVolumeChange(Number(e.target.value), false)}
          onMouseUp={(e) =>
            handleVolumeChange(Number((e.target as HTMLInputElement).value), true)
          }
          onTouchEnd={(e) =>
            handleVolumeChange(Number((e.target as HTMLInputElement).value), true)
          }
          onKeyUp={(e) =>
            handleVolumeChange(Number((e.target as HTMLInputElement).value), true)
          }
        />
        <span className="tray-volume-pct">{isMuted ? "0%" : `${liveVolume}%`}</span>
      </div>

      <div className="tray-footer">
        <div className="tray-tip-wrap">
          <button
            type="button"
            className="glass-btn tray-icon-only-btn"
            aria-label={t.trayOpenMain}
            onClick={() => void invoke("open_main_window")}
          >
            <ExternalLink size={15} />
          </button>
          <span className="tray-hover-tooltip" role="tooltip">
            {t.trayOpenMain}
          </span>
        </div>

        <button
          type="button"
          className="glass-btn danger tray-exit-btn"
          onClick={() => void invoke("exit_application")}
        >
          <Power size={13} />
          <span>{t.trayExit}</span>
        </button>
      </div>
    </div>
  );
}
