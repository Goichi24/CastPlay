import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import {
  ArrowLeft,
  BookOpen,
  Camera,
  FileText,
  Info,
  Maximize2,
  Minimize2,
  Minus,
  Pause,
  Pin,
  Play,
  Power,
  Settings,
  SlidersHorizontal,
  Square,
  Tv,
  Volume2,
  VolumeX,
  Wrench,
  X,
} from "lucide-react";
import castplayLogo from "../assets/castplay-logo.png";
import { getStrings } from "../i18n";
import { SettingsTab } from "../components/settings/SettingsTab";
import { GuideTab } from "../components/settings/GuideTab";
import { SystemTab } from "../components/settings/SystemTab";
import { AboutTab } from "../components/settings/AboutTab";
import { LicensesTab } from "../components/settings/LicensesTab";
import {
  AirPlaySettings,
  AppStateSnapshot,
  DisplayMode,
  DisplayStatePayload,
  DownloadProgressEvent,
  GearTabId,
  ToastEvent,
  UpdateCheckResult,
  UpdaterProgressEvent,
} from "../types";
import { applyAccentCssVariables, DEFAULT_ACCENT_HEX } from "../utils/accent";

const COMPACT_SIZE = { width: 440, height: 540 };
const EXPANDED_SIZE = { width: 820, height: 620 };

function opacityModeFromValue(opacity: number): "clear" | "normal" | "frosted" | "solid" {
  if (opacity <= 5) return "clear";
  if (opacity >= 96) return "solid";
  if (opacity >= 55) return "frosted";
  return "normal";
}

export function MainApp() {
  const [appState, setAppState] = useState<AppStateSnapshot | null>(null);
  const [displayState, setDisplayState] = useState<DisplayStatePayload | null>(null);
  const [gearOpen, setGearOpen] = useState(false);
  const [activeTab, setActiveTab] = useState<GearTabId>("settings");
  const [logs, setLogs] = useState<string[]>([]);
  const [toast, setToast] = useState<ToastEvent | null>(null);
  const [busyToggle, setBusyToggle] = useState(false);
  const [isExpandedSize, setIsExpandedSize] = useState(false);
  const [orbHovered, setOrbHovered] = useState(false);
  const [liveOpacity, setLiveOpacity] = useState<number>(33);
  const [liveAccent, setLiveAccent] = useState<string>(DEFAULT_ACCENT_HEX);
  const [liveVolume, setLiveVolume] = useState<number>(100);
  const [recText, setRecText] = useState("● REC 00:00");
  const [sessionText, setSessionText] = useState("00:00");
  const [showFsHint, setShowFsHint] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdaterProgressEvent | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateStatusText, setUpdateStatusText] = useState("");
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const startupUpdateCheckedRef = useRef(false);
  const canvasRef = useRef<HTMLElement | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const hintTimerRef = useRef<number | null>(null);

  const t = getStrings(appState?.effectiveLanguage ?? "th");

  const showToast = useCallback((ev: ToastEvent) => {
    setToast(ev);
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, 4000);
  }, []);

  useEffect(() => {
    let disposed = false;

    const boot = async () => {
      try {
        const [snap, disp, initialLogs] = await Promise.all([
          invoke<AppStateSnapshot>("get_app_state"),
          invoke<DisplayStatePayload>("get_display_state"),
          invoke<string[]>("get_logs"),
        ]);
        if (!disposed) {
          setAppState(snap);
          setLiveOpacity(snap.settings.GlassOpacity ?? 33);
          setLiveAccent(snap.effectiveAccentColor || DEFAULT_ACCENT_HEX);
          setLiveVolume(snap.streamVolume ?? 100);
          setDisplayState(disp);
          setLogs(initialLogs);
        }
      } catch {
        // Ignore startup race
      }
    };
    void boot();

    const unlisteners: Promise<() => void>[] = [
      listen<AppStateSnapshot>("app-state-changed", (e) => {
        if (!disposed) {
          setAppState(e.payload);
          setLiveOpacity(e.payload.settings.GlassOpacity ?? 33);
          setLiveAccent(e.payload.effectiveAccentColor || DEFAULT_ACCENT_HEX);
          setLiveVolume(e.payload.streamVolume ?? 100);
        }
      }),
      listen<DisplayStatePayload>("display-state-changed", (e) => {
        if (!disposed) {
          setDisplayState(e.payload);
          if (e.payload.visible) {
            setGearOpen(false);
          }
        }
      }),
      listen<string[]>("engine-logs-batch", (e) => {
        if (!disposed) {
          setLogs((prev) => {
            const next = [...prev, ...e.payload];
            return next.length > 400 ? next.slice(next.length - 400) : next;
          });
        }
      }),
      listen("engine-logs-cleared", () => {
        if (!disposed) setLogs([]);
      }),
      listen<ToastEvent>("app-toast", (e) => {
        if (!disposed) showToast(e.payload);
      }),
      listen<DownloadProgressEvent>("engine-download-progress", (e) => {
        if (!disposed) {
          setAppState((prev) =>
            prev
              ? {
                  ...prev,
                  isDownloadingEngine: e.payload.isDownloading,
                  downloadProgress: e.payload.percent,
                  downloadStatus: e.payload.status,
                }
              : prev
          );
        }
      }),
      listen<UpdaterProgressEvent>("updater-progress", (e) => {
        if (!disposed) {
          setUpdateProgress(e.payload);
        }
      }),
    ];

    const onResize = () => {
      void invoke("display_sync_layout");
    };
    window.addEventListener("resize", onResize);

    return () => {
      disposed = true;
      window.removeEventListener("resize", onResize);
      for (const p of unlisteners) {
        void p.then((un) => un());
      }
    };
  }, [showToast]);

  // Apply theme, transparency & continuous 4-level opacity attributes
  const isDark = appState?.effectiveDarkMode ?? true;
  const transparencyOn = appState?.windowsTransparencyEnabled ?? true;
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", isDark ? "dark" : "light");
    document.documentElement.setAttribute("data-transparency", transparencyOn ? "on" : "off");
    document.documentElement.setAttribute("data-opacity-mode", opacityModeFromValue(liveOpacity));
  }, [isDark, transparencyOn, liveOpacity]);

  useEffect(() => {
    applyAccentCssVariables(liveAccent);
  }, [liveAccent]);

  // Pause idle CSS animations when hidden in System Tray so WebView2 uses 0% GPU
  useEffect(() => {
    const syncVisibility = () => {
      document.documentElement.setAttribute("data-hidden", document.hidden ? "true" : "false");
    };
    syncVisibility();
    document.addEventListener("visibilitychange", syncVisibility);
    return () => document.removeEventListener("visibilitychange", syncVisibility);
  }, []);

  const inStreamMode = Boolean(displayState?.visible);
  const isFullScreen = inStreamMode && displayState?.displayMode === "FullScreen" && !gearOpen;

  // Live MP4 recording elapsed timer
  useEffect(() => {
    if (!displayState?.isRecording || !displayState.recordingStartedAtMs) {
      setRecText("● REC 00:00");
      return;
    }
    const startMs = displayState.recordingStartedAtMs;
    const update = () => {
      const sec = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
      const h = Math.floor(sec / 3600);
      const m = Math.floor((sec % 3600) / 60);
      const s = sec % 60;
      const pad = (n: number) => String(n).padStart(2, "0");
      setRecText(h > 0 ? `● REC ${pad(h)}:${pad(m)}:${pad(s)}` : `● REC ${pad(m)}:${pad(s)}`);
    };
    update();
    const id = window.setInterval(update, 1000);
    return () => window.clearInterval(id);
  }, [displayState?.isRecording, displayState?.recordingStartedAtMs]);

  // Live connected duration timer
  useEffect(() => {
    const startMs = displayState?.connectedStartedAtMs ?? appState?.connectedStartedAtMs ?? null;
    if (!startMs) {
      setSessionText("00:00");
      return;
    }
    const update = () => {
      const sec = Math.max(0, Math.floor((Date.now() - startMs) / 1000));
      const h = Math.floor(sec / 3600);
      const m = Math.floor((sec % 3600) / 60);
      const s = sec % 60;
      const pad = (n: number) => String(n).padStart(2, "0");
      setSessionText(h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`);
    };
    update();
    const id = window.setInterval(update, 1000);
    return () => window.clearInterval(id);
  }, [displayState?.connectedStartedAtMs, appState?.connectedStartedAtMs]);

  useEffect(() => {
    if (isFullScreen) {
      setShowFsHint(true);
      if (hintTimerRef.current !== null) window.clearTimeout(hintTimerRef.current);
      hintTimerRef.current = window.setTimeout(() => {
        setShowFsHint(false);
        hintTimerRef.current = null;
      }, 3800);
    } else {
      setShowFsHint(false);
    }
  }, [isFullScreen]);

  const openGearPanel = useCallback(
    async (tab: GearTabId = "settings") => {
      setActiveTab(tab);
      setGearOpen(true);
      void invoke("display_set_overlay_open", { open: true });
      if (!inStreamMode) {
        try {
          const win = getCurrentWindow();
          const maxed = await win.isMaximized();
          if (!maxed) {
            await win.setSize(new LogicalSize(EXPANDED_SIZE.width, EXPANDED_SIZE.height));
            setIsExpandedSize(true);
          }
        } catch {
          // Ignore
        }
      }
    },
    [inStreamMode]
  );

  const closeGearPanel = useCallback(async () => {
    setGearOpen(false);
    void invoke("display_set_overlay_open", { open: false });
    if (!inStreamMode) {
      try {
        const win = getCurrentWindow();
        const maxed = await win.isMaximized();
        if (!maxed) {
          await win.setSize(new LogicalSize(COMPACT_SIZE.width, COMPACT_SIZE.height));
          setIsExpandedSize(false);
        }
      } catch {
        // Ignore
      }
    }
  }, [inStreamMode]);

  const toggleDisplayMode = useCallback(async () => {
    const next: DisplayMode =
      displayState?.displayMode === "FullScreen" ? "Windowed" : "FullScreen";
    await invoke("display_set_mode", { mode: next });
  }, [displayState?.displayMode]);

  const handleTogglePause = useCallback(async () => {
    try {
      await invoke<boolean>("display_toggle_pause");
    } catch (err) {
      showToast({ message: String(err), kind: "error", actionTab: null });
    }
  }, [showToast]);

  const handleScreenshot = useCallback(async () => {
    try {
      const defaultPath = await invoke<string>("display_get_default_screenshot_path");
      const target = await save({
        title: t.saveScreenshotDialogTitle,
        defaultPath,
        filters: [
          { name: "PNG Image", extensions: ["png"] },
          { name: "JPEG Image", extensions: ["jpg", "jpeg"] },
        ],
      });
      if (!target) return;
      const [w, h] = await invoke<[number, number]>("display_save_screenshot", { path: target });
      showToast({ message: t.savedScreenshotToast(w, h), kind: "success", actionTab: null });
    } catch (err) {
      showToast({
        message: t.saveScreenshotError(String(err)),
        kind: "error",
        actionTab: null,
      });
    }
  }, [showToast, t]);

  const handleTogglePin = useCallback(async () => {
    const pinned = await invoke<boolean>("display_toggle_always_on_top");
    showToast({
      message: pinned ? t.pinnedToast : t.unpinnedToast,
      kind: "info",
      actionTab: null,
    });
  }, [showToast, t]);

  const handleToggleMute = useCallback(async () => {
    try {
      await invoke<boolean>("toggle_stream_mute");
    } catch {
      // Ignore
    }
  }, []);

  const handleVolumeChange = useCallback((vol: number, persist: boolean) => {
    const clamped = Math.max(0, Math.min(100, Math.round(vol)));
    setLiveVolume(clamped);
    void invoke("set_stream_volume", { volume: clamped, persist });
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (gearOpen) {
        if (e.key === "Escape") {
          void closeGearPanel();
        }
        return;
      }

      if (!inStreamMode) return;

      if (e.key === "F11") {
        e.preventDefault();
        void toggleDisplayMode();
      } else if (e.key === "Escape" && displayState?.displayMode === "FullScreen") {
        e.preventDefault();
        void invoke("display_set_mode", { mode: "Windowed" });
      } else if (e.key === " " || e.key.toLowerCase() === "p") {
        e.preventDefault();
        void handleTogglePause();
      } else if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        void handleScreenshot();
      } else if (e.key.toLowerCase() === "m") {
        e.preventDefault();
        void handleToggleMute();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    gearOpen,
    inStreamMode,
    displayState?.displayMode,
    closeGearPanel,
    toggleDisplayMode,
    handleTogglePause,
    handleScreenshot,
    handleToggleMute,
  ]);

  const handleToggleWindowSize = async () => {
    try {
      const win = getCurrentWindow();
      if (inStreamMode) {
        await win.toggleMaximize();
        return;
      }
      const maxed = await win.isMaximized();
      if (maxed) {
        await win.unmaximize();
        setIsExpandedSize(gearOpen);
        return;
      }
      if (isExpandedSize) {
        await win.setSize(new LogicalSize(COMPACT_SIZE.width, COMPACT_SIZE.height));
        setIsExpandedSize(false);
      } else {
        await win.setSize(new LogicalSize(EXPANDED_SIZE.width, EXPANDED_SIZE.height));
        setIsExpandedSize(true);
      }
    } catch {
      // Ignore
    }
  };

  const handlePowerToggle = async () => {
    if (busyToggle) return;
    setBusyToggle(true);
    try {
      await invoke("toggle_receiver");
    } catch {
      // Toast emitted by Rust
    } finally {
      setBusyToggle(false);
    }
  };

  const handleUpdateSettings = async (next: AirPlaySettings) => {
    setAppState((prev) => (prev ? { ...prev, settings: next } : prev));
    try {
      const updated = await invoke<AppStateSnapshot>("update_settings", { settings: next });
      setAppState(updated);
    } catch (err) {
      showToast({
        message: t.saveSettingsError(String(err)),
        kind: "error",
        actionTab: null,
      });
    }
  };

  const handleOpacityLiveChange = (opacity: number, persist: boolean) => {
    setLiveOpacity(opacity);
    setAppState((prev) =>
      prev ? { ...prev, settings: { ...prev.settings, GlassOpacity: opacity } } : prev
    );
    void invoke("set_glass_opacity_live", { opacity, persist });
  };

  const handleAccentLiveChange = (rawColor: string, persist: boolean) => {
    const resolved = rawColor || appState?.systemAccentColor || DEFAULT_ACCENT_HEX;
    setLiveAccent(resolved);
    setAppState((prev) =>
      prev
        ? {
            ...prev,
            effectiveAccentColor: resolved,
            settings: { ...prev.settings, AccentColor: rawColor },
          }
        : prev
    );
    void invoke("set_accent_color_live", { color: rawColor, persist });
  };

  const handleToggleStartup = async (enable: boolean) => {
    try {
      const updated = await invoke<AppStateSnapshot>("set_run_at_startup", { enable });
      setAppState(updated);
    } catch (err) {
      showToast({ message: String(err), kind: "error", actionTab: null });
    }
  };

  const handleCopyLogs = async () => {
    try {
      await navigator.clipboard.writeText(logs.join("\n"));
      showToast({ message: t.copiedLogsToast, kind: "success", actionTab: null });
    } catch {
      showToast({ message: t.copyLogsFailedToast, kind: "error", actionTab: null });
    }
  };

  const handleCopyDiagnosticReport = async () => {
    try {
      const report = await invoke<string>("get_diagnostic_report");
      await navigator.clipboard.writeText(report);
      showToast({ message: t.copiedDiagReportToast, kind: "success", actionTab: null });
    } catch {
      showToast({ message: t.copyLogsFailedToast, kind: "error", actionTab: null });
    }
  };

  const handleCheckForUpdates = useCallback(
    async (isStartup: boolean) => {
      if (checkingUpdate) return;
      setCheckingUpdate(true);
      if (!isStartup) {
        setUpdateStatusText(t.updaterChecking);
      }
      try {
        const res = await invoke<UpdateCheckResult>("check_for_updates", { startup: isStartup });
        setUpdateInfo(res);
        if (res.updateAvailable) {
          setUpdateBannerDismissed(false);
          setUpdateStatusText(t.updaterAvailable(res.latestVersion));
        } else {
          setUpdateStatusText(t.updaterUpToDate(res.currentVersion));
        }
      } catch {
        if (!isStartup) {
          setUpdateStatusText(t.updaterOffline);
        }
      } finally {
        setCheckingUpdate(false);
      }
    },
    [checkingUpdate, t]
  );

  const handleInstallUpdate = useCallback(async () => {
    if (!updateInfo || !updateInfo.updateAvailable) return;
    try {
      await invoke("install_available_update", { info: updateInfo });
    } catch (err) {
      setUpdateProgress(null);
      showToast({ message: String(err), kind: "error", actionTab: null });
    }
  }, [updateInfo, showToast]);

  // Brief non-blocking Discord-style startup update check (max 3.5s, never blocks app usage)
  useEffect(() => {
    if (!appState || startupUpdateCheckedRef.current) return;
    startupUpdateCheckedRef.current = true;
    if (appState.settings.AutoCheckUpdates !== false) {
      void handleCheckForUpdates(true);
    }
  }, [appState, handleCheckForUpdates]);

  const receiverState = appState?.receiverState ?? "Stopped";
  const isReceiverOn = appState?.isRunning ?? false;
  const engineMissing = appState ? !appState.diagnostics.engineFound : false;

  const orbStateClass =
    receiverState === "Error" || (engineMissing && receiverState === "Stopped")
      ? "orb-state-error"
      : receiverState === "Connected"
        ? "orb-state-connected"
        : receiverState === "Starting" || receiverState === "WaitingForDevice"
          ? "orb-state-waiting"
          : "orb-state-stopped";

  const hoverStatusText = (() => {
    if (receiverState === "Connected") {
      return appState?.connectedDeviceName
        ? t.connectedTo(appState.connectedDeviceName)
        : t.connectedGeneric;
    }
    if (receiverState === "Starting") return t.starting;
    if (receiverState === "WaitingForDevice") {
      return t.waitingReady(appState?.settings.DeviceName ?? "CastPlay");
    }
    if (receiverState === "Error") return t.statusError;
    if (engineMissing) return t.engineMissingHint;
    return t.statusOff(appState?.settings.DeviceName ?? "CastPlay");
  })();

  const hoverDotClass =
    receiverState === "Connected"
      ? "connected"
      : receiverState === "Starting" || receiverState === "WaitingForDevice"
        ? "waiting"
        : receiverState === "Error" || engineMissing
          ? "error"
          : "stopped";

  return (
    <div className={`glass-window ${inStreamMode && !gearOpen ? "stream-active" : ""}`}>
      {!isFullScreen && (
        <header className="titlebar" data-tauri-drag-region>
          <div className="titlebar-brand" data-tauri-drag-region>
            <img src={castplayLogo} alt="" className="titlebar-logo" />
            <span className="titlebar-name">castplay</span>

            {inStreamMode && !gearOpen && (
              <div className="stream-meta" data-tauri-drag-region>
                <span
                  className="tray-dot"
                  style={{ background: displayState?.isPaused ? "#f59e0b" : "#22c55e" }}
                />
                <span className="stream-device-label">
                  {displayState?.deviceName || appState?.settings.DeviceName || "AirPlay"}
                </span>
                {(displayState?.connectedStartedAtMs ?? appState?.connectedStartedAtMs) && (
                  <span className="session-timer-pill">{sessionText}</span>
                )}
                {displayState?.isRecording && <span className="rec-badge">{recText}</span>}
              </div>
            )}
          </div>

          <div className="titlebar-right">
            {inStreamMode && !gearOpen && (
              <div className="stream-toolbar">
                <div className="stream-audio-group">
                  <button
                    type="button"
                    className={`stream-ctl-btn ${displayState?.streamMuted ? "active" : ""}`}
                    title={`${displayState?.streamMuted ? t.unmute : t.mute} (M)`}
                    onClick={() => void handleToggleMute()}
                  >
                    {displayState?.streamMuted || liveVolume === 0 ? (
                      <VolumeX size={13} />
                    ) : (
                      <Volume2 size={13} />
                    )}
                  </button>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={1}
                    value={displayState?.streamMuted ? 0 : liveVolume}
                    className="stream-volume-slider"
                    aria-label={t.streamVolumeLabel}
                    title={`${t.streamVolumeLabel}: ${displayState?.streamMuted ? 0 : liveVolume}%`}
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
                  <span className="stream-volume-pct">
                    {displayState?.streamMuted ? "0%" : `${liveVolume}%`}
                  </span>
                </div>

                <button
                  type="button"
                  className={`stream-ctl-btn ${displayState?.isPaused ? "active" : ""}`}
                  title={`${t.pause} (Space / P)`}
                  onClick={() => void handleTogglePause()}
                >
                  {displayState?.isPaused ? <Play size={13} /> : <Pause size={13} />}
                  <span>{displayState?.isPaused ? t.resume : t.pause}</span>
                </button>

                <button
                  type="button"
                  className="stream-ctl-btn"
                  title={`${t.screenshot} (S)`}
                  onClick={() => void handleScreenshot()}
                >
                  <Camera size={13} />
                  <span>{t.screenshot}</span>
                </button>

                <button
                  type="button"
                  className={`stream-ctl-btn ${displayState?.alwaysOnTop ? "active" : ""}`}
                  title={t.pinTooltip}
                  onClick={() => void handleTogglePin()}
                >
                  <Pin size={13} />
                </button>

                <button
                  type="button"
                  className="stream-ctl-btn accent"
                  title={t.fullscreenTooltip}
                  onClick={() => void toggleDisplayMode()}
                >
                  <Maximize2 size={13} />
                  <span>F11</span>
                </button>

                <button
                  type="button"
                  className="stream-ctl-btn"
                  title={t.settingsBtnTitle}
                  onClick={() => void openGearPanel("settings")}
                >
                  <Settings size={13} />
                </button>
              </div>
            )}

            <div className="titlebar-controls">
              <button
                type="button"
                className="win-btn"
                title={t.minimize}
                onClick={() => void getCurrentWindow().minimize()}
              >
                <Minus size={14} />
              </button>
              <button
                type="button"
                className="win-btn"
                title={t.resizeReset}
                onClick={() => void handleToggleWindowSize()}
              >
                <Square size={12} />
              </button>
              <button
                type="button"
                className="win-btn close"
                title={t.hideToTray}
                onClick={() => void invoke("hide_main_to_tray")}
              >
                <X size={15} />
              </button>
            </div>
          </div>
        </header>
      )}

      {/* VIEW 1: Gear Settings Overlay (5 Tabs including How to Use!) */}
      {gearOpen ? (
        <section className="gear-overlay" aria-label={t.tabSettings}>
          <div className="gear-header">
            <button
              type="button"
              className="back-btn"
              onClick={() => void closeGearPanel()}
            >
              <ArrowLeft size={15} />
              {inStreamMode ? t.backToStream : t.back}
            </button>

            <nav className="gear-tabs" role="tablist">
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === "settings"}
                className={`gear-tab-btn ${activeTab === "settings" ? "active" : ""}`}
                onClick={() => setActiveTab("settings")}
              >
                <SlidersHorizontal size={14} />
                {t.tabSettings}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === "guide"}
                className={`gear-tab-btn ${activeTab === "guide" ? "active" : ""}`}
                onClick={() => setActiveTab("guide")}
              >
                <BookOpen size={14} />
                {t.tabGuide}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === "system"}
                className={`gear-tab-btn ${activeTab === "system" ? "active" : ""}`}
                onClick={() => setActiveTab("system")}
              >
                <Wrench size={14} />
                {t.tabSystem}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === "about"}
                className={`gear-tab-btn ${activeTab === "about" ? "active" : ""}`}
                onClick={() => setActiveTab("about")}
              >
                <Info size={14} />
                {t.tabAbout}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === "licenses"}
                className={`gear-tab-btn ${activeTab === "licenses" ? "active" : ""}`}
                onClick={() => setActiveTab("licenses")}
              >
                <FileText size={14} />
                {t.tabLicenses}
              </button>
            </nav>
          </div>

          <div className="gear-scroll">
            {activeTab === "settings" && appState && (
              <SettingsTab
                t={t}
                settings={appState.settings}
                availableNetworks={appState.diagnostics.availableNetworks}
                availableMonitors={appState.diagnostics.availableMonitors ?? []}
                runAtWindowsStartup={appState.runAtWindowsStartup}
                systemAccentColor={appState.systemAccentColor || DEFAULT_ACCENT_HEX}
                effectiveAccentColor={liveAccent}
                onUpdateSettings={(next) => void handleUpdateSettings(next)}
                onOpacityLiveChange={handleOpacityLiveChange}
                onAccentLiveChange={handleAccentLiveChange}
                onShowToast={showToast}
                onToggleStartup={(en) => void handleToggleStartup(en)}
              />
            )}
            {activeTab === "guide" && <GuideTab t={t} />}
            {activeTab === "system" && appState && (
              <SystemTab
                t={t}
                diagnostics={appState.diagnostics}
                isDownloading={appState.isDownloadingEngine}
                downloadProgress={appState.downloadProgress}
                downloadStatus={appState.downloadStatus}
                logs={logs}
                onRefresh={() => void invoke("refresh_diagnostics")}
                onCopyLogs={() => void handleCopyLogs()}
                onClearLogs={() => void invoke("clear_logs")}
              />
            )}
            {activeTab === "about" && appState && (
              <AboutTab
                t={t}
                appVersion={appState.appVersion || "1.6.0"}
                autoCheckUpdates={appState.settings.AutoCheckUpdates !== false}
                logs={logs}
                updateInfo={updateInfo}
                updateProgress={updateProgress}
                checkingUpdate={checkingUpdate}
                updateStatusText={updateStatusText}
                onToggleAutoCheckUpdates={(en) =>
                  void handleUpdateSettings({ ...appState.settings, AutoCheckUpdates: en })
                }
                onCheckForUpdates={() => void handleCheckForUpdates(false)}
                onInstallUpdate={() => void handleInstallUpdate()}
                onCopyDiagnosticReport={() => void handleCopyDiagnosticReport()}
                onClearLogs={() => void invoke("clear_logs")}
              />
            )}
            {activeTab === "licenses" && <LicensesTab t={t} />}
          </div>
        </section>
      ) : inStreamMode ? (
        /* VIEW 2: Unified Embedded AirPlay Stream Canvas (Native 60 FPS GPU Direct3D11) */
        <main ref={canvasRef} className="display-canvas">
          {displayState?.isPaused && displayState.pausedFrameDataUrl ? (
            <>
              <img
                src={displayState.pausedFrameDataUrl}
                alt="Paused AirPlay Frame"
                className="display-paused-img"
              />
              <div className="paused-pill">
                <Pause size={14} />
                <span>{t.pausedBanner}</span>
                <button
                  type="button"
                  className="glass-btn primary"
                  style={{ padding: "4px 10px", fontSize: 11.5 }}
                  onClick={() => void handleTogglePause()}
                >
                  <Play size={12} />
                  {t.resumeShortcut}
                </button>
                <button
                  type="button"
                  className="glass-btn"
                  style={{ padding: "4px 10px", fontSize: 11.5 }}
                  onClick={() => void handleScreenshot()}
                >
                  <Camera size={12} />
                  {t.screenshotShortcut}
                </button>
              </div>
            </>
          ) : !displayState?.hasVideo ? (
            <div className="display-waiting">
              <Tv size={52} color="#38bdf8" />
              <div style={{ fontSize: 18, fontWeight: 600 }}>{t.connectingVideo}</div>
              <div style={{ fontSize: 13, color: "#94a3b8" }}>{t.shortcutsLine}</div>
            </div>
          ) : null}

          {isFullScreen && showFsHint && (
            <button
              type="button"
              className="fullscreen-hint"
              onClick={() => void invoke("display_set_mode", { mode: "Windowed" })}
            >
              <Minimize2 size={12} style={{ marginRight: 6, verticalAlign: "middle" }} />
              {t.fsHint}
            </button>
          )}
        </main>
      ) : (
        /* VIEW 3: Minimal Liquid Glass Home (ON/OFF badge + Power Orb + Gear icon) */
        <main className="main-stage">
          {updateInfo?.updateAvailable &&
            updateInfo.updateMode !== "none" &&
            !updateBannerDismissed && (
              <div className="updater-banner" role="status">
                <div className="updater-banner-row">
                  <span className="updater-banner-text">
                    {updateProgress
                      ? updateProgress.message
                      : t.updaterAvailable(updateInfo.latestVersion)}
                  </span>
                  {!updateProgress && (
                    <div className="updater-banner-actions">
                      <button
                        type="button"
                        className="glass-btn primary"
                        style={{ padding: "4px 10px", fontSize: 11.5 }}
                        onClick={() => void handleInstallUpdate()}
                      >
                        {t.updaterInstallNow}
                      </button>
                      <button
                        type="button"
                        className="glass-btn"
                        style={{ padding: "4px 8px", fontSize: 11.5 }}
                        onClick={() => setUpdateBannerDismissed(true)}
                      >
                        {t.updaterLater}
                      </button>
                    </div>
                  )}
                </div>
                {updateProgress && (
                  <div className="progress-track" style={{ marginTop: 6 }}>
                    <div
                      className="progress-fill"
                      style={{ width: `${Math.min(100, Math.max(0, updateProgress.percent))}%` }}
                    />
                  </div>
                )}
              </div>
            )}
          <div className="orb-stage">
            <div
              className={`power-status-badge ${isReceiverOn ? "is-on" : "is-off"}`}
              aria-live="polite"
            >
              <span className="power-status-dot" />
              <span>{isReceiverOn ? "ON" : "OFF"}</span>
            </div>

            <div
              className={`orb-container ${orbStateClass}`}
              onMouseEnter={() => setOrbHovered(true)}
              onMouseLeave={() => setOrbHovered(false)}
            >
              <div className="power-orb-halo">
                <span className="power-orb-pulse" />
                <button
                  type="button"
                  className="power-orb-btn"
                  aria-label={t.powerAria}
                  disabled={busyToggle}
                  onClick={() => void handlePowerToggle()}
                >
                  <Power size={54} strokeWidth={2.1} className="power-orb-icon" />
                </button>
              </div>
            </div>

            <div
              className={`orb-hover-pill ${orbHovered ? "visible" : ""}`}
              aria-live="polite"
            >
              <span className={`orb-hover-dot ${hoverDotClass}`} />
              <span className="orb-hover-text">{hoverStatusText}</span>
            </div>
          </div>

          <div className="gear-dock">
            <button
              type="button"
              className="gear-btn"
              title={t.settingsBtnTitle}
              aria-label={t.settingsBtnTitle}
              onClick={() => void openGearPanel("settings")}
            >
              <Settings size={21} strokeWidth={1.9} />
            </button>
          </div>
        </main>
      )}

      {toast && (
        <div className={`glass-toast ${toast.kind}`} role="status">
          <span>{toast.message}</span>
          {toast.actionTab && (
            <button
              type="button"
              className="glass-toast-action"
              onClick={() => {
                const target = toast.actionTab!;
                setToast(null);
                void openGearPanel(target);
              }}
            >
              {t.goToSystem}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
