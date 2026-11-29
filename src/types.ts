export type ReceiverStatus = 'stopped' | 'starting' | 'waiting' | 'connected' | 'error';
export type VideoProfile = '1080p30' | '1080p60' | '4k30' | '4k60' | '1080p120';
export type AvSyncMode = 'sync' | 'lowLatency';
export type ConnectBehavior = 'keep' | 'hide';
export type Theme = 'light' | 'dark' | 'midnight';
export type Locale = 'fr' | 'en' | 'de';
export type ActiveTab = 'home' | 'settings' | 'diagnostics';
export type Platform = 'windows' | 'macos' | 'linux';

export interface AppConfig {
  name: string;
  videoProfile: VideoProfile;
  enableH265: boolean;
  videoDecoder: string;
  audioEnabled: boolean;
  audioSink: string;
  avSyncMode: AvSyncMode;
  audioOffsetMs: number;
  pinEnabled: boolean;
  pin: string | null;
  bindIp: string | null;
  preferredMonitor: number | null;
  fullscreenOnConnect: boolean;
  borderless: boolean;
  alwaysOnTop: boolean;
  connectBehavior: ConnectBehavior;
  ecoTrayMode: boolean;
  minimizeToTray: boolean;
  autoStartReceiver: boolean;
  launchAtLogin: boolean;
  screenshotDir: string | null;
  theme: Theme;
  locale: Locale;
  firstLaunch: boolean;
  debugLogging: boolean;
}

export interface SettingsPayload extends AppConfig {
  /** True when a PIN is stored server-side. The cleartext PIN is never sent to the UI. */
  pinSet: boolean;
  capturesDirDisplay: string;
  platform: Platform;
}

export interface StatusSnapshot {
  status: ReceiverStatus;
  device: string | null;
  connectedAtMs: number | null;
  receiverName: string;
  message: string | null;
  recording: boolean;
  recordingStartedAtMs: number | null;
  mirrorFullscreen: boolean;
  alwaysOnTop: boolean;
  engineAvailable: boolean;
}

export interface StreamStats {
  resolution: { width: number; height: number } | null;
  fps: number | null;
  codec: string | null;
  audioEnabled: boolean;
  avSyncActive: boolean;
  audioOffsetMs: number;
  bytesPerSec: number | null;
  latencyMs: number | null;
  packetLoss: number | null;
}

export interface LogEntry {
  time: string;
  level: 'error' | 'warn' | 'info' | 'debug';
  text: string;
}

export interface MonitorInfo {
  index: number;
  name: string;
  primary: boolean;
  width: number;
  height: number;
}

export interface NetworkInterface {
  name: string;
  ip: string;
}

export interface RecordingResult {
  ok: boolean;
  recording: boolean;
  filePath: string | null;
  error: string | null;
}

export interface CaptureResult {
  ok: boolean;
  filePath: string | null;
  error: string | null;
}

export interface ShortcutResult {
  ok: boolean;
  desktop: boolean;
  startMenu: boolean;
  error: string | null;
}
