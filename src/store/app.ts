import { create } from 'zustand';
import type { ActiveTab, LogEntry, StatusSnapshot, StreamStats } from '../types';

export interface ToastNotice {
  id: number;
  kind: 'success' | 'error' | 'info';
  message: string;
  action?: 'openCaptures';
}

export interface IndexedLogEntry extends LogEntry {
  id: number;
}

interface AppState {
  activeTab: ActiveTab;
  version: string;
  status: StatusSnapshot;
  stats: StreamStats;
  logs: IndexedLogEntry[];
  toast: ToastNotice | null;
  errorBanner: string | null;
  onboardingOpen: boolean;
  setActiveTab: (tab: ActiveTab) => void;
  setVersion: (v: string) => void;
  setStatus: (snap: StatusSnapshot) => void;
  setStats: (stats: StreamStats) => void;
  setLogs: (logs: LogEntry[]) => void;
  appendLog: (entry: LogEntry) => void;
  clearLogsState: () => void;
  showToast: (kind: ToastNotice['kind'], message: string, action?: ToastNotice['action']) => void;
  clearToast: () => void;
  setErrorBanner: (msg: string | null) => void;
  setOnboardingOpen: (open: boolean) => void;
}

const INITIAL_STATUS: StatusSnapshot = {
  status: 'stopped',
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

const INITIAL_STATS: StreamStats = {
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

let toastSeq = 0;
let logSeq = 0;

export const useAppStore = create<AppState>((set) => ({
  activeTab: 'home',
  version: '3.0.0',
  status: INITIAL_STATUS,
  stats: INITIAL_STATS,
  logs: [],
  toast: null,
  errorBanner: null,
  onboardingOpen: false,
  setActiveTab: (activeTab) => set({ activeTab }),
  setVersion: (version) => set({ version }),
  setStatus: (status) => set({ status }),
  setStats: (stats) => set({ stats }),
  setLogs: (logs) => set({ logs: logs.map((l) => ({ ...l, id: ++logSeq })) }),
  appendLog: (entry) =>
    set((s) => {
      const nextEntry: IndexedLogEntry = { ...entry, id: ++logSeq };
      const next = s.logs.length >= 500 ? [...s.logs.slice(-499), nextEntry] : [...s.logs, nextEntry];
      return { logs: next };
    }),
  clearLogsState: () => set({ logs: [] }),
  showToast: (kind, message, action) => set({ toast: { id: ++toastSeq, kind, message, action } }),
  clearToast: () => set({ toast: null }),
  setErrorBanner: (errorBanner) => set({ errorBanner }),
  setOnboardingOpen: (onboardingOpen) => set({ onboardingOpen }),
}));
