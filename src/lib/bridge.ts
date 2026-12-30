/**
 * Typed bridge over Tauri v2 invoke/listen APIs with a deterministic browser/Playwright
 * fallback so UI tests and visual screenshot reviews run cleanly without a native shell.
 */
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import type {
  AppConfig,
  CaptureResult,
  LogEntry,
  MonitorInfo,
  NetworkInterface,
  RecordingResult,
  SettingsPayload,
  ShortcutResult,
  StatusSnapshot,
  StreamStats,
} from '../types';

interface TauriInternalsWindow extends Window {
  __TAURI_INTERNALS__?: unknown;
  __NOVX_MOCK__?: Partial<NovxBridge>;
}

export interface NovxBridge {
  isTauri: boolean;
  getStatus: () => Promise<StatusSnapshot>;
  getSettings: () => Promise<SettingsPayload>;
  saveSettings: (settings: AppConfig) => Promise<boolean>;
  getStreamStats: () => Promise<StreamStats>;
  getLogs: () => Promise<LogEntry[]>;
  clearLogs: () => Promise<void>;
  getVersion: () => Promise<string>;
  startReceiver: () => Promise<void>;
  stopReceiver: () => Promise<void>;
  restartReceiver: () => Promise<void>;
  setAudioOffsetMs: (offsetMs: number) => Promise<number>;
  toggleMirrorFullscreen: () => Promise<void>;
  setAlwaysOnTop: (enabled: boolean) => Promise<void>;
  resetMirrorWindow: () => Promise<void>;
  takeScreenshot: () => Promise<CaptureResult>;
  startRecording: () => Promise<RecordingResult>;
  stopRecording: () => Promise<RecordingResult>;
  listMonitors: () => Promise<MonitorInfo[]>;
  listNetworkInterfaces: () => Promise<NetworkInterface[]>;
  chooseCapturesFolder: (defaultPath?: string | null) => Promise<string | null>;
  openCapturesFolder: () => Promise<void>;
  createShortcuts: () => Promise<ShortcutResult>;
  minimizeWindow: () => Promise<void>;
  toggleMaximizeWindow: () => Promise<void>;
  closeOrHideWindow: () => Promise<void>;
  startDragging: () => Promise<void>;
  onStatus: (cb: (snap: StatusSnapshot) => void) => Promise<UnlistenFn>;
  onStats: (cb: (stats: StreamStats) => void) => Promise<UnlistenFn>;
  onLog: (cb: (entry: LogEntry) => void) => Promise<UnlistenFn>;
  onError: (cb: (message: string) => void) => Promise<UnlistenFn>;
  onScreenshotSaved: (cb: (path: string) => void) => Promise<UnlistenFn>;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in (window as TauriInternalsWindow);
}

const DEFAULT_MOCK_SETTINGS: SettingsPayload = {
  name: 'NOVX Mirror',
  videoProfile: '1080p60',
  enableH265: true,
  videoDecoder: 'd3d11',
  audioEnabled: true,
  audioSink: 'auto',
  avSyncMode: 'sync',
  audioOffsetMs: 0,
  pinEnabled: false,
  pin: null,
  pinSet: false,
  bindIp: null,
  preferredMonitor: null,
  fullscreenOnConnect: false,
  borderless: false,
  alwaysOnTop: false,
  connectBehavior: 'keep',
  ecoTrayMode: true,
  minimizeToTray: true,
  autoStartReceiver: true,
  launchAtLogin: false,
  screenshotDir: null,
  theme: 'dark',
  locale: 'fr',
  firstLaunch: false,
  debugLogging: false,
  capturesDirDisplay: 'C:\\Users\\Coridor\\Pictures\\NovX Mirror',
  platform: 'windows',
};

const DEFAULT_MOCK_STATUS: StatusSnapshot = {
  status: 'waiting',
  device: null,
  connectedAtMs: null,
  receiverName: 'NOVX Mirror',
  message: null,
  recording: false,
  recordingStartedAtMs: null,
  mirrorFullscreen: false,
  alwaysOnTop: false,
  engineAvailable: true,
};

const DEFAULT_MOCK_STATS: StreamStats = {
  resolution: null,
  fps: null,
  codec: null,
  audioEnabled: true,
  avSyncActive: true,
  audioOffsetMs: 0,
  bytesPerSec: null,
  latencyMs: null,
  packetLoss: null,
};

function createBrowserMockBridge(): NovxBridge {
  let settings: SettingsPayload = { ...DEFAULT_MOCK_SETTINGS };
  let status: StatusSnapshot = { ...DEFAULT_MOCK_STATUS };
  let stats: StreamStats = { ...DEFAULT_MOCK_STATS };
  const logs: LogEntry[] = [
    {
      time: '18:30:01',
      level: 'info',
      text: 'uxplay-core v3 prêt — annonce mDNS active (NOVX Mirror)',
    },
    {
      time: '18:30:02',
      level: 'info',
      text: 'Audio sync NTP actif (wasapi2sink low-latency=true, offset 0 ms)',
    },
  ];
  const statusListeners = new Set<(s: StatusSnapshot) => void>();
  const statsListeners = new Set<(s: StreamStats) => void>();

  const emitStatus = () => statusListeners.forEach((cb) => cb({ ...status }));
  const emitStats = () => statsListeners.forEach((cb) => cb({ ...stats }));

  const base: NovxBridge = {
    isTauri: false,
    getStatus: () => Promise.resolve({ ...status }),
    getSettings: () => Promise.resolve({ ...settings }),
    saveSettings: (next) => {
      settings = { ...settings, ...next };
      status = { ...status, receiverName: settings.name, alwaysOnTop: settings.alwaysOnTop };
      stats = {
        ...stats,
        audioEnabled: settings.audioEnabled,
        avSyncActive: settings.avSyncMode === 'sync',
        audioOffsetMs: settings.audioOffsetMs,
      };
      emitStatus();
      emitStats();
      return Promise.resolve(true);
    },
    getStreamStats: () => Promise.resolve({ ...stats }),
    getLogs: () => Promise.resolve([...logs]),
    clearLogs: () => {
      logs.length = 0;
      return Promise.resolve();
    },
    getVersion: () => Promise.resolve('3.0.0'),
    startReceiver: () => {
      status = { ...status, status: 'waiting', message: null };
      emitStatus();
      return Promise.resolve();
    },
    stopReceiver: () => {
      status = { ...status, status: 'stopped', device: null, connectedAtMs: null, recording: false };
      emitStatus();
      return Promise.resolve();
    },
    restartReceiver: () => {
      status = { ...status, status: 'waiting' };
      emitStatus();
      return Promise.resolve();
    },
    setAudioOffsetMs: (offsetMs) => {
      const clamped = Math.max(-250, Math.min(250, Math.round(offsetMs)));
      settings = { ...settings, audioOffsetMs: clamped };
      stats = { ...stats, audioOffsetMs: clamped };
      emitStats();
      return Promise.resolve(clamped);
    },
    toggleMirrorFullscreen: () => {
      status = { ...status, mirrorFullscreen: !status.mirrorFullscreen };
      emitStatus();
      return Promise.resolve();
    },
    setAlwaysOnTop: (enabled) => {
      settings = { ...settings, alwaysOnTop: enabled };
      status = { ...status, alwaysOnTop: enabled };
      emitStatus();
      return Promise.resolve();
    },
    resetMirrorWindow: () => Promise.resolve(),
    takeScreenshot: () =>
      Promise.resolve({
        ok: true,
        filePath: `${settings.capturesDirDisplay}\\NOVX-screenshot.png`,
        error: null,
      }),
    startRecording: () => {
      status = { ...status, recording: true, recordingStartedAtMs: Date.now() };
      emitStatus();
      return Promise.resolve({
        ok: true,
        recording: true,
        filePath: `${settings.capturesDirDisplay}\\NOVX-recording.mp4`,
        error: null,
      });
    },
    stopRecording: () => {
      status = { ...status, recording: false, recordingStartedAtMs: null };
      emitStatus();
      return Promise.resolve({
        ok: true,
        recording: false,
        filePath: `${settings.capturesDirDisplay}\\NOVX-recording.mp4`,
        error: null,
      });
    },
    listMonitors: () =>
      Promise.resolve([
        { index: 0, name: 'Display 1 (2560x1440)', primary: true, width: 2560, height: 1440 },
        { index: 1, name: 'Display 2 (1920x1080)', primary: false, width: 1920, height: 1080 },
      ]),
    listNetworkInterfaces: () =>
      Promise.resolve([
        { name: 'Wi-Fi', ip: '192.168.1.42' },
        { name: 'Ethernet', ip: '192.168.1.10' },
      ]),
    chooseCapturesFolder: () => Promise.resolve(null),
    openCapturesFolder: () => Promise.resolve(),
    createShortcuts: () => Promise.resolve({ ok: true, desktop: true, startMenu: true, error: null }),
    minimizeWindow: () => Promise.resolve(),
    toggleMaximizeWindow: () => Promise.resolve(),
    closeOrHideWindow: () => Promise.resolve(),
    startDragging: () => Promise.resolve(),
    onStatus: (cb) => {
      statusListeners.add(cb);
      return Promise.resolve(() => {
        statusListeners.delete(cb);
      });
    },
    onStats: (cb) => {
      statsListeners.add(cb);
      return Promise.resolve(() => {
        statsListeners.delete(cb);
      });
    },
    onLog: () => Promise.resolve(() => {}),
    onError: () => Promise.resolve(() => {}),
    onScreenshotSaved: () => Promise.resolve(() => {}),
  };

  const overrides = (window as TauriInternalsWindow).__NOVX_MOCK__;
  return overrides ? { ...base, ...overrides } : base;
}

function createTauriBridge(): NovxBridge {
  return {
    isTauri: true,
    getStatus: () => invoke<StatusSnapshot>('get_status'),
    getSettings: () => invoke<SettingsPayload>('get_settings'),
    saveSettings: (settings) => invoke<boolean>('save_settings', { settings }),
    getStreamStats: () => invoke<StreamStats>('get_stream_stats'),
    getLogs: () => invoke<LogEntry[]>('get_logs'),
    clearLogs: () => invoke<void>('clear_logs'),
    getVersion: () => invoke<string>('get_version'),
    startReceiver: () => invoke<void>('start_receiver'),
    stopReceiver: () => invoke<void>('stop_receiver'),
    restartReceiver: () => invoke<void>('restart_receiver'),
    setAudioOffsetMs: (offsetMs) => invoke<number>('set_audio_offset_ms', { offsetMs }),
    toggleMirrorFullscreen: () => invoke<void>('toggle_mirror_fullscreen'),
    setAlwaysOnTop: (enabled) => invoke<void>('set_always_on_top', { enabled }),
    resetMirrorWindow: () => invoke<void>('reset_mirror_window'),
    takeScreenshot: () => invoke<CaptureResult>('take_screenshot'),
    startRecording: () => invoke<RecordingResult>('start_recording'),
    stopRecording: () => invoke<RecordingResult>('stop_recording'),
    listMonitors: () => invoke<MonitorInfo[]>('list_monitors'),
    listNetworkInterfaces: () => invoke<NetworkInterface[]>('list_network_interfaces'),
    chooseCapturesFolder: async (defaultPath) => {
      const selected = await openDialog({
        directory: true,
        multiple: false,
        defaultPath: defaultPath ?? undefined,
      });
      return typeof selected === 'string' ? selected : null;
    },
    openCapturesFolder: () => invoke<void>('open_captures_folder'),
    createShortcuts: () => invoke<ShortcutResult>('create_shortcuts'),
    minimizeWindow: () => getCurrentWindow().minimize(),
    toggleMaximizeWindow: () => getCurrentWindow().toggleMaximize(),
    closeOrHideWindow: () => getCurrentWindow().close(),
    startDragging: () => getCurrentWindow().startDragging(),
    onStatus: (cb) => listen<StatusSnapshot>('novx:status', (e) => cb(e.payload)),
    onStats: (cb) => listen<StreamStats>('novx:stats', (e) => cb(e.payload)),
    onLog: (cb) => listen<LogEntry>('novx:log', (e) => cb(e.payload)),
    onError: (cb) => listen<string>('novx:error', (e) => cb(e.payload)),
    onScreenshotSaved: (cb) => listen<string>('novx:screenshot-saved', (e) => cb(e.payload)),
  };
}

let cachedBridge: NovxBridge | null = null;

export function getBridge(): NovxBridge {
  if (!cachedBridge) {
    cachedBridge = isTauriRuntime() ? createTauriBridge() : createBrowserMockBridge();
  }
  return cachedBridge;
}
