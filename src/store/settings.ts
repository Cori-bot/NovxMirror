import { create } from 'zustand';
import type { MonitorInfo, NetworkInterface, SettingsPayload } from '../types';

interface SettingsState {
  settings: SettingsPayload | null;
  monitors: MonitorInfo[];
  interfaces: NetworkInterface[];
  setSettings: (settings: SettingsPayload) => void;
  setMonitors: (monitors: MonitorInfo[]) => void;
  setInterfaces: (interfaces: NetworkInterface[]) => void;
}

export const useSettingsStore = create<SettingsState>((set) => ({
  settings: null,
  monitors: [],
  interfaces: [],
  setSettings: (settings) => set({ settings }),
  setMonitors: (monitors) => set({ monitors }),
  setInterfaces: (interfaces) => set({ interfaces }),
}));
