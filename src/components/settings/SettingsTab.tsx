import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  ClipboardPaste,
  Cloud,
  Copy,
  Droplet,
  FolderOpen,
  Pipette,
  Smartphone,
  Square,
  SunMedium,
  Trash2,
} from "lucide-react";
import { GlassSelect } from "../GlassSelect";
import { UIStrings } from "../../i18n";
import {
  AirPlaySettings,
  AppLanguage,
  AppThemeMode,
  DisplayMode,
  isValidPin,
  MonitorOption,
  NetworkAdapterOption,
  ToastEvent,
} from "../../types";
import { ACCENT_PRESETS, normalizeHexColor } from "../../utils/accent";

interface SettingsTabProps {
  t: UIStrings;
  settings: AirPlaySettings;
  availableNetworks: NetworkAdapterOption[];
  availableMonitors: MonitorOption[];
  runAtWindowsStartup: boolean;
  systemAccentColor: string;
  effectiveAccentColor: string;
  onUpdateSettings: (next: AirPlaySettings) => void;
  onOpacityLiveChange: (opacity: number, persist: boolean) => void;
  onAccentLiveChange: (color: string, persist: boolean) => void;
  onShowToast: (toast: ToastEvent) => void;
  onToggleStartup: (enable: boolean) => void;
}

const RESOLUTIONS = ["1280x720", "1920x1080", "2560x1440", "3840x2160"];

export function SettingsTab({
  t,
  settings,
  availableNetworks,
  availableMonitors,
  runAtWindowsStartup,
  systemAccentColor,
  effectiveAccentColor,
  onUpdateSettings,
  onOpacityLiveChange,
  onAccentLiveChange,
  onShowToast,
  onToggleStartup,
}: SettingsTabProps) {
  const [deviceNameDraft, setDeviceNameDraft] = useState(settings.DeviceName);
  const [pinDraft, setPinDraft] = useState(settings.AccessPin);
  const [opacityDraft, setOpacityDraft] = useState(settings.GlassOpacity ?? 33);
  const [hexDraft, setHexDraft] = useState(effectiveAccentColor);
  const [hexInvalid, setHexInvalid] = useState(false);

  useEffect(() => {
    setDeviceNameDraft(settings.DeviceName);
  }, [settings.DeviceName]);

  useEffect(() => {
    setPinDraft(settings.AccessPin);
  }, [settings.AccessPin]);

  useEffect(() => {
    setOpacityDraft(settings.GlassOpacity ?? 33);
  }, [settings.GlassOpacity]);

  useEffect(() => {
    setHexDraft(effectiveAccentColor);
    setHexInvalid(false);
  }, [effectiveAccentColor]);

  const patch = (partial: Partial<AirPlaySettings>) => {
    onUpdateSettings({ ...settings, ...partial });
  };

  const handleDeviceNameChange = (val: string) => {
    setDeviceNameDraft(val);
    if (val.trim().length > 0) {
      patch({ DeviceName: val });
    }
  };

  const handlePinChange = (raw: string) => {
    const digits = raw.replace(/\D/g, "").slice(0, 4);
    setPinDraft(digits);
    if (isValidPin(digits)) {
      patch({ AccessPin: digits });
    }
  };

  const handleOpacityInput = (val: number) => {
    setOpacityDraft(val);
    onOpacityLiveChange(val, false);
  };

  const handleOpacityCommit = (val: number) => {
    setOpacityDraft(val);
    onOpacityLiveChange(val, true);
  };

  const isSystemAccent = !settings.AccentColor;

  const handleUseSystemAccent = () => {
    setHexDraft(systemAccentColor);
    setHexInvalid(false);
    onAccentLiveChange("", true);
  };

  const handleSelectColor = (hex: string, persist: boolean) => {
    const norm = normalizeHexColor(hex);
    if (!norm) return;
    setHexDraft(norm);
    setHexInvalid(false);
    onAccentLiveChange(norm, persist);
  };

  const handleHexInputChange = (raw: string) => {
    const filtered = raw.replace(/[^#0-9a-fA-F]/g, "").slice(0, 7);
    setHexDraft(filtered);
    const digitsOnly = filtered.replace(/^#+/, "");
    // Apply live on full 6-digit hex while typing so typing #FF4D8D doesn't jump at 3rd char (#FF4)
    if (digitsOnly.length === 6) {
      const norm = normalizeHexColor(filtered);
      if (norm) {
        setHexInvalid(false);
        onAccentLiveChange(norm, true);
        return;
      }
    }
    setHexInvalid(filtered.trim().length > 0 && digitsOnly.length === 6);
  };

  const commitHexDraft = () => {
    const trimmed = hexDraft.trim();
    if (!trimmed) {
      handleUseSystemAccent();
      return;
    }
    const norm = normalizeHexColor(trimmed);
    if (norm) {
      setHexDraft(norm);
      setHexInvalid(false);
      onAccentLiveChange(norm, true);
    } else {
      setHexDraft(effectiveAccentColor);
      setHexInvalid(false);
    }
  };

  const handlePasteHex = async () => {
    try {
      const clip = await navigator.clipboard.readText();
      const norm = normalizeHexColor(clip);
      if (norm) {
        setHexDraft(norm);
        setHexInvalid(false);
        onAccentLiveChange(norm, true);
      } else {
        setHexDraft(clip.trim().slice(0, 7));
        setHexInvalid(true);
        onShowToast({ message: t.accentInvalidHex, kind: "error", actionTab: null });
      }
    } catch {
      onShowToast({ message: t.accentInvalidHex, kind: "error", actionTab: null });
    }
  };

  const handleCopyHex = async () => {
    try {
      await navigator.clipboard.writeText(effectiveAccentColor);
      onShowToast({
        message: t.accentCopiedToast(effectiveAccentColor),
        kind: "success",
        actionTab: null,
      });
    } catch {
      // Ignore clipboard permission errors
    }
  };

  const pinInvalid = !isValidPin(pinDraft);

  const opacityPresets = [
    { value: 0, label: t.opacityClear, Icon: Droplet },
    { value: 33, label: t.opacityNormal, Icon: SunMedium },
    { value: 66, label: t.opacityFrosted, Icon: Cloud },
    { value: 100, label: t.opacitySolid, Icon: Square },
  ];

  const activePresetValue =
    opacityDraft <= 10 ? 0 : opacityDraft <= 50 ? 33 : opacityDraft <= 88 ? 66 : 100;

  const handleClearRecentDevices = async () => {
    try {
      await invoke("clear_recent_devices");
      onShowToast({ message: t.recentDevicesClearedToast, kind: "info", actionTab: null });
    } catch {
      // Ignore
    }
  };

  const formatLastConnected = (ms: number) => {
    try {
      return new Date(ms).toLocaleString(undefined, {
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return "";
    }
  };

  return (
    <>
      {/* AirPlay Device Name & Network Adapter Selector */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.deviceNameTitle}</span>
            <span className="setting-desc">{t.deviceNameDesc}</span>
          </div>
          <input
            className="glass-input"
            style={{ width: 200 }}
            value={deviceNameDraft}
            onChange={(e) => handleDeviceNameChange(e.target.value)}
            placeholder="My Windows TV"
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.networkTitle}</span>
            <span className="setting-desc">{t.networkDesc}</span>
          </div>
          <GlassSelect
            width={235}
            value={settings.PreferredNetworkInterface || ""}
            options={[
              { value: "", label: t.networkAuto },
              ...availableNetworks.map((nic) => ({
                value: nic.name,
                label: `${nic.name} (${nic.ipAddress})${nic.isVirtual ? " [VPN]" : ""}`,
              })),
            ]}
            onChange={(val) => patch({ PreferredNetworkInterface: val })}
          />
        </div>
      </div>

      {/* Glass Opacity (4-Level Icons + Free-Drag Slider) & Theme & Language */}
      <div className="glass-card">
        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <div className="setting-row">
            <div className="setting-meta">
              <span className="setting-title">{t.opacityTitle}</span>
              <span className="setting-desc">{t.opacityDesc}</span>
            </div>
            <span className="kbd-pill">{opacityDraft}%</span>
          </div>

          <div className="opacity-control-wrap">
            <input
              type="range"
              min={0}
              max={100}
              step={1}
              value={opacityDraft}
              className="opacity-slider"
              aria-label={t.opacityTitle}
              onChange={(e) => handleOpacityInput(Number(e.target.value))}
              onMouseUp={(e) => handleOpacityCommit(Number((e.target as HTMLInputElement).value))}
              onTouchEnd={(e) => handleOpacityCommit(Number((e.target as HTMLInputElement).value))}
              onKeyUp={(e) => handleOpacityCommit(Number((e.target as HTMLInputElement).value))}
            />
            <div className="opacity-presets">
              {opacityPresets.map(({ value, label, Icon }) => (
                <button
                  key={value}
                  type="button"
                  className={`opacity-preset-btn ${activePresetValue === value ? "active" : ""}`}
                  onClick={() => handleOpacityCommit(value)}
                >
                  <Icon
                    size={13}
                    fill={value === 100 ? "currentColor" : "none"}
                  />
                  <span>{label}</span>
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.themeTitle}</span>
            <span className="setting-desc">{t.themeDesc}</span>
          </div>
          <div className="segmented">
            {(["System", "Light", "Dark"] as AppThemeMode[]).map((th) => (
              <button
                key={th}
                type="button"
                className={`seg-btn ${settings.Theme === th ? "active" : ""}`}
                onClick={() => patch({ Theme: th })}
              >
                {th}
              </button>
            ))}
          </div>
        </div>

        <div className="accent-control-wrap">
          <div className="setting-row">
            <div className="setting-meta">
              <span className="setting-title">{t.accentTitle}</span>
              <span className="setting-desc">{t.accentDesc}</span>
            </div>
            <span className="kbd-pill" style={{ borderColor: "rgba(var(--accent-rgb), 0.45)" }}>
              {isSystemAccent ? `${t.accentSystem} • ${effectiveAccentColor}` : effectiveAccentColor}
            </span>
          </div>

          <div className="accent-bar">
            <div className="accent-swatches">
              <button
                type="button"
                className={`accent-sys-btn ${isSystemAccent ? "active" : ""}`}
                onClick={handleUseSystemAccent}
                title={`${t.accentSystem} (${systemAccentColor})`}
              >
                <span
                  className="accent-sys-dot"
                  style={{ background: systemAccentColor }}
                />
                <span>{t.accentSystem}</span>
              </button>

              {ACCENT_PRESETS.map((preset) => {
                const isSelected =
                  !isSystemAccent &&
                  effectiveAccentColor.toUpperCase() === preset.hex.toUpperCase();
                return (
                  <button
                    key={preset.hex}
                    type="button"
                    className={`accent-swatch-btn ${isSelected ? "active" : ""}`}
                    style={{ background: preset.hex }}
                    title={`${preset.nameTh} (${preset.hex})`}
                    aria-label={preset.nameEn}
                    onClick={() => handleSelectColor(preset.hex, true)}
                  >
                    {isSelected && <Check size={12} color="#ffffff" strokeWidth={3} />}
                  </button>
                );
              })}
            </div>

            <div className="accent-custom-row">
              <label
                className="accent-picker-label"
                style={{ background: effectiveAccentColor }}
                title={t.accentCustomPickerTitle}
              >
                <Pipette size={14} color="var(--accent-contrast)" />
                <input
                  type="color"
                  className="accent-native-picker"
                  aria-label={t.accentCustomPickerTitle}
                  value={effectiveAccentColor.toLowerCase()}
                  onInput={(e) =>
                    handleSelectColor((e.target as HTMLInputElement).value, false)
                  }
                  onChange={(e) => handleSelectColor(e.target.value, true)}
                />
              </label>

              <input
                type="text"
                className={`accent-hex-input ${hexInvalid ? "invalid" : ""}`}
                value={hexDraft}
                onChange={(e) => handleHexInputChange(e.target.value)}
                onBlur={commitHexDraft}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    commitHexDraft();
                    (e.target as HTMLInputElement).blur();
                  }
                }}
                placeholder="#38BDF8"
                maxLength={7}
                spellCheck={false}
                aria-label="Hex color code"
              />

              <button
                type="button"
                className="accent-icon-btn"
                title={t.accentPaste}
                onClick={() => void handlePasteHex()}
              >
                <ClipboardPaste size={13} />
                <span>{t.accentPaste}</span>
              </button>

              <button
                type="button"
                className="accent-icon-btn"
                title={t.accentCopy}
                onClick={() => void handleCopyHex()}
              >
                <Copy size={13} />
              </button>
            </div>
          </div>

          {hexInvalid && <span className="setting-warn">{t.accentInvalidHex}</span>}
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.languageTitle}</span>
            <span className="setting-desc">{t.languageDesc}</span>
          </div>
          <div className="segmented">
            {(
              [
                { value: "Auto", label: t.languageAuto },
                { value: "th", label: t.languageTh },
                { value: "en", label: t.languageEn },
              ] as { value: AppLanguage; label: string }[]
            ).map((opt) => (
              <button
                key={opt.value}
                type="button"
                className={`seg-btn ${settings.Language === opt.value ? "active" : ""}`}
                onClick={() => patch({ Language: opt.value })}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Display Mode, Resolution & FPS */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.displayModeTitle}</span>
            <span className="setting-desc">{t.displayModeDesc}</span>
          </div>
          <div className="segmented">
            {(["Windowed", "FullScreen"] as DisplayMode[]).map((mode) => (
              <button
                key={mode}
                type="button"
                className={`seg-btn ${settings.DisplayMode === mode ? "active" : ""}`}
                onClick={() => patch({ DisplayMode: mode })}
              >
                {mode === "Windowed" ? "Windowed" : "Full Screen"}
              </button>
            ))}
          </div>
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.targetMonitorTitle}</span>
            <span className="setting-desc">{t.targetMonitorDesc}</span>
          </div>
          <GlassSelect
            width={235}
            value={settings.TargetMonitor || ""}
            options={[
              { value: "", label: t.targetMonitorAuto },
              ...availableMonitors.map((mon) => ({
                value: mon.id,
                label: `${mon.name}${mon.isPrimary ? ` • ${t.targetMonitorPrimaryTag}` : ""}`,
              })),
            ]}
            onChange={(val) => patch({ TargetMonitor: val })}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.resolutionTitle}</span>
            <span className="setting-desc">{t.resolutionDesc}</span>
          </div>
          <GlassSelect
            width={155}
            value={settings.Resolution}
            options={RESOLUTIONS.map((res) => ({ value: res, label: res }))}
            onChange={(val) => patch({ Resolution: val })}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.fpsTitle}</span>
            <span className="setting-desc">{t.fpsDesc}</span>
          </div>
          <div className="segmented">
            {[30, 60].map((fps) => (
              <button
                key={fps}
                type="button"
                className={`seg-btn ${settings.Fps === fps ? "active" : ""}`}
                onClick={() => patch({ Fps: fps })}
              >
                {fps} FPS
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Video & Audio Quality */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.smoothTitle}</span>
            <span className="setting-desc">{t.smoothDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.SmoothBufferMode}
            className={`toggle-switch ${settings.SmoothBufferMode ? "checked" : ""}`}
            onClick={() => patch({ SmoothBufferMode: !settings.SmoothBufferMode })}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.hevcTitle}</span>
            <span className="setting-desc">{t.hevcDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.EnableHevc}
            className={`toggle-switch ${settings.EnableHevc ? "checked" : ""}`}
            onClick={() => patch({ EnableHevc: !settings.EnableHevc })}
          />
        </div>
      </div>

      {/* Screen Sleep, Access PIN & Zero-CPU Native MP4 Recording */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.sleepTitle}</span>
            <span className="setting-desc">{t.sleepDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.PreventScreenSleep}
            className={`toggle-switch ${settings.PreventScreenSleep ? "checked" : ""}`}
            onClick={() => patch({ PreventScreenSleep: !settings.PreventScreenSleep })}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.pinTitle}</span>
            <span className="setting-desc">{t.pinDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.EnablePinProtection}
            className={`toggle-switch ${settings.EnablePinProtection ? "checked" : ""}`}
            onClick={() => patch({ EnablePinProtection: !settings.EnablePinProtection })}
          />
        </div>

        {settings.EnablePinProtection && (
          <>
            <div className="setting-row">
              <div className="setting-meta">
                <span className="setting-title">{t.pinInputTitle}</span>
                {pinInvalid ? (
                  <span className="setting-warn">{t.pinInvalidWarn}</span>
                ) : (
                  <span className="setting-desc">{t.pinValidOk}</span>
                )}
              </div>
              <input
                className="glass-input"
                style={{ width: 110, textAlign: "center", letterSpacing: "0.2em" }}
                maxLength={4}
                value={pinDraft}
                onChange={(e) => handlePinChange(e.target.value)}
                placeholder="1234"
              />
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="setting-title">{t.trustedTitle}</span>
                <span className="setting-desc">{t.trustedDesc}</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={settings.RememberTrustedDevices}
                className={`toggle-switch ${settings.RememberTrustedDevices ? "checked" : ""}`}
                onClick={() =>
                  patch({ RememberTrustedDevices: !settings.RememberTrustedDevices })
                }
              />
            </div>
          </>
        )}

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.mp4Title}</span>
            <span className="setting-desc">{t.mp4Desc}</span>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <button
              type="button"
              className="glass-btn"
              onClick={() => void invoke("open_recordings_folder")}
            >
              <FolderOpen size={14} />
              {t.openFolder}
            </button>
            <button
              type="button"
              role="switch"
              aria-checked={settings.EnableMp4Recording}
              className={`toggle-switch ${settings.EnableMp4Recording ? "checked" : ""}`}
              onClick={() => patch({ EnableMp4Recording: !settings.EnableMp4Recording })}
            />
          </div>
        </div>
      </div>

      {/* Window, Ports & Startup */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.alwaysOnTopTitle}</span>
            <span className="setting-desc">{t.alwaysOnTopDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.AlwaysOnTop}
            className={`toggle-switch ${settings.AlwaysOnTop ? "checked" : ""}`}
            onClick={() => patch({ AlwaysOnTop: !settings.AlwaysOnTop })}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.fixedPortsTitle}</span>
            <span className="setting-desc">{t.fixedPortsDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.UseFixedPorts}
            className={`toggle-switch ${settings.UseFixedPorts ? "checked" : ""}`}
            onClick={() => patch({ UseFixedPorts: !settings.UseFixedPorts })}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.startupTitle}</span>
            <span className="setting-desc">{t.startupDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={runAtWindowsStartup}
            className={`toggle-switch ${runAtWindowsStartup ? "checked" : ""}`}
            onClick={() => onToggleStartup(!runAtWindowsStartup)}
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.autoStartTitle}</span>
            <span className="setting-desc">{t.autoStartDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.AutoStartReceiver}
            className={`toggle-switch ${settings.AutoStartReceiver ? "checked" : ""}`}
            onClick={() => patch({ AutoStartReceiver: !settings.AutoStartReceiver })}
          />
        </div>
      </div>

      {/* Connection Notifications & Sound */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.notifTitle}</span>
            <span className="setting-desc">{t.notifDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.EnableConnectionNotifications}
            className={`toggle-switch ${settings.EnableConnectionNotifications ? "checked" : ""}`}
            onClick={() =>
              patch({ EnableConnectionNotifications: !settings.EnableConnectionNotifications })
            }
          />
        </div>

        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.notifSoundTitle}</span>
            <span className="setting-desc">{t.notifSoundDesc}</span>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={settings.EnableConnectionSound}
            className={`toggle-switch ${settings.EnableConnectionSound ? "checked" : ""}`}
            onClick={() => patch({ EnableConnectionSound: !settings.EnableConnectionSound })}
          />
        </div>
      </div>

      {/* Recent Devices History */}
      <div className="glass-card">
        <div className="setting-row">
          <div className="setting-meta">
            <span className="setting-title">{t.recentDevicesTitle}</span>
            <span className="setting-desc">{t.recentDevicesDesc}</span>
          </div>
          {(settings.RecentDevices?.length ?? 0) > 0 && (
            <button
              type="button"
              className="glass-btn"
              onClick={() => void handleClearRecentDevices()}
            >
              <Trash2 size={13} />
              {t.recentDevicesClear}
            </button>
          )}
        </div>

        {(settings.RecentDevices?.length ?? 0) === 0 ? (
          <div className="recent-empty">{t.recentDevicesEmpty}</div>
        ) : (
          <div className="recent-devices-list">
            {settings.RecentDevices.map((dev, idx) => (
              <div key={`${dev.Name}-${idx}`} className="recent-device-row">
                <div className="recent-device-left">
                  <Smartphone size={14} className="recent-device-icon" />
                  <span className="recent-device-name">{dev.Name}</span>
                </div>
                <div className="recent-device-right">
                  <span className="recent-device-count">
                    {t.recentDevicesTimes(dev.ConnectionCount || 1)}
                  </span>
                  <span className="recent-device-time">
                    {formatLastConnected(dev.LastConnectedAtMs)}
                  </span>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </>
  );
}
