export type DisplayMode = "Windowed" | "FullScreen";
export type AppThemeMode = "System" | "Dark" | "Light";
export type AppLanguage = "Auto" | "th" | "en";
export type EffectiveLang = "th" | "en";
export type ReceiverState =
  | "Stopped"
  | "Starting"
  | "WaitingForDevice"
  | "Connected"
  | "Error";

export interface WindowBounds {
  X: number;
  Y: number;
  Width: number;
  Height: number;
}

export interface MonitorOption {
  id: string;
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  workX: number;
  workY: number;
  workWidth: number;
  workHeight: number;
  isPrimary: boolean;
}

export interface RecentDeviceEntry {
  Name: string;
  LastConnectedAtMs: number;
  ConnectionCount: number;
}

export interface AirPlaySettings {
  DeviceName: string;
  DisplayMode: DisplayMode;
  Resolution: string;
  Fps: number;
  EnableHevc: boolean;
  SmoothBufferMode: boolean;
  AlwaysOnTop: boolean;
  UseFixedPorts: boolean;
  AutoStartReceiver: boolean;
  Theme: AppThemeMode;
  CustomEnginePath: string;
  PreventScreenSleep: boolean;
  EnablePinProtection: boolean;
  AccessPin: string;
  RememberTrustedDevices: boolean;
  EnableMp4Recording: boolean;
  PreferredNetworkInterface: string;
  GlassOpacity: number;
  Language: AppLanguage;
  AccentColor: string;
  StreamVolume: number;
  MainWindowBounds?: WindowBounds | null;
  DisplayWindowBounds?: WindowBounds | null;
  TargetMonitor: string;
  EnableConnectionNotifications: boolean;
  EnableConnectionSound: boolean;
  RecentDevices: RecentDeviceEntry[];
  AutoCheckUpdates: boolean;
}

export interface NetworkAdapterOption {
  name: string;
  ipAddress: string;
  macAddress: string;
  isVirtual: boolean;
}

export interface SystemDiagnostics {
  engineFound: boolean;
  enginePath: string;
  bonjourInstalled: boolean;
  bonjourRunning: boolean;
  localIpAddress: string;
  networkInterfaceName: string;
  physicalMacAddress: string;
  availableNetworks: NetworkAdapterOption[];
  availableMonitors: MonitorOption[];
}

export interface AppStateSnapshot {
  receiverState: ReceiverState;
  isRunning: boolean;
  isConnected: boolean;
  connectedDeviceName: string;
  settings: AirPlaySettings;
  runAtWindowsStartup: boolean;
  diagnostics: SystemDiagnostics;
  isDownloadingEngine: boolean;
  downloadProgress: number;
  downloadStatus: string;
  effectiveDarkMode: boolean;
  windowsTransparencyEnabled: boolean;
  effectiveLanguage: EffectiveLang;
  systemAccentColor: string;
  effectiveAccentColor: string;
  streamVolume: number;
  streamMuted: boolean;
  connectedStartedAtMs: number | null;
  isRecording: boolean;
  recordingStartedAtMs: number | null;
  appVersion: string;
}

export interface DisplayStatePayload {
  visible: boolean;
  deviceName: string;
  displayMode: DisplayMode;
  alwaysOnTop: boolean;
  isRecording: boolean;
  recordingStartedAtMs: number | null;
  hasVideo: boolean;
  isPaused: boolean;
  pausedFrameDataUrl: string | null;
  effectiveDarkMode: boolean;
  effectiveLanguage: EffectiveLang;
  streamVolume: number;
  streamMuted: boolean;
  connectedStartedAtMs: number | null;
}

export interface ToastEvent {
  message: string;
  kind: "info" | "success" | "error";
  actionTab: GearTabId | null;
}

export interface DownloadProgressEvent {
  isDownloading: boolean;
  percent: number;
  status: string;
}

export interface UpdateCheckResult {
  updateAvailable: boolean;
  currentVersion: string;
  latestVersion: string;
  releaseNotes: string;
  releaseUrl: string;
  updateMode: "fast" | "installer" | "none";
  downloadUrl: string;
  expectedSha256: string;
  assetName: string;
}

export interface UpdaterProgressEvent {
  stage: string;
  percent: number;
  message: string;
  latestVersion: string | null;
}

export type GearTabId = "settings" | "guide" | "system" | "about" | "licenses";

export function isValidPin(pin: string): boolean {
  const trimmed = pin.trim();
  if (!/^\d{4}$/.test(trimmed)) return false;
  const num = Number(trimmed);
  return num >= 1 && num <= 9999;
}
