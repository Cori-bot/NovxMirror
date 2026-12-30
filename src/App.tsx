import { useEffect, useRef } from 'react';
import { Titlebar } from './components/Titlebar';
import { ToastBanner } from './components/ToastBanner';
import { OnboardingModal } from './components/OnboardingModal';
import { HomePage } from './pages/HomePage';
import { SettingsPage } from './pages/SettingsPage';
import { DiagnosticsPage } from './pages/DiagnosticsPage';
import { getBridge } from './lib/bridge';
import { messageWithPath } from './lib/notices';
import { applyThemeInstant } from './lib/theme';
import { useAppStore } from './store/app';
import { useSettingsStore } from './store/settings';
import { useT } from './i18n/useT';

export default function App() {
  const t = useT();
  const activeTab = useAppStore((s) => s.activeTab);
  const version = useAppStore((s) => s.version);
  const setStatus = useAppStore((s) => s.setStatus);
  const setStats = useAppStore((s) => s.setStats);
  const setLogs = useAppStore((s) => s.setLogs);
  const appendLog = useAppStore((s) => s.appendLog);
  const setVersion = useAppStore((s) => s.setVersion);
  const showToast = useAppStore((s) => s.showToast);
  const setErrorBanner = useAppStore((s) => s.setErrorBanner);
  const setOnboardingOpen = useAppStore((s) => s.setOnboardingOpen);

  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);
  const setMonitors = useSettingsStore((s) => s.setMonitors);
  const setInterfaces = useSettingsStore((s) => s.setInterfaces);
  const tRef = useRef(t);
  tRef.current = t;

  // Apply DOM theme & language cleanly in an effect (keeps Zustand store pure).
  useEffect(() => {
    if (!settings) return;
    applyThemeInstant(settings.theme);
    document.documentElement.lang = settings.locale;
  }, [settings]);

  useEffect(() => {
    let active = true;
    let statusReceivedFromEvent = false;
    let statsReceivedFromEvent = false;
    const unlisteners: Array<() => void> = [];
    const bridge = getBridge();

    // Register live listeners BEFORE fetching initial snapshots so events win any race.
    void Promise.all([
      bridge.onStatus((snap) => {
        statusReceivedFromEvent = true;
        setStatus(snap);
      }),
      bridge.onStats((stats) => {
        statsReceivedFromEvent = true;
        setStats(stats);
      }),
      bridge.onLog((entry) => appendLog(entry)),
      bridge.onError((msg) => setErrorBanner(msg)),
      bridge.onScreenshotSaved((path) => {
        showToast('success', messageWithPath(tRef.current.toasts.screenshotSaved, path), 'openCaptures');
      }),
    ]).then((fns) => {
      if (!active) {
        fns.forEach((fn) => fn());
        return;
      }
      unlisteners.push(...fns);
    });

    void Promise.all([
      bridge.getStatus(),
      bridge.getSettings(),
      bridge.getStreamStats(),
      bridge.getLogs(),
      bridge.getVersion(),
      bridge.listMonitors(),
      bridge.listNetworkInterfaces(),
    ]).then(([snap, cfg, stats, logs, ver, mons, nics]) => {
      if (!active) return;
      if (!statusReceivedFromEvent) setStatus(snap);
      setSettings(cfg);
      if (!statsReceivedFromEvent) setStats(stats);
      setLogs(logs);
      setVersion(ver);
      setMonitors(mons);
      setInterfaces(nics);
      if (cfg.firstLaunch) {
        setOnboardingOpen(true);
      }
    });

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
    // Bootstrap runs once on mount; latest translations accessed through tRef.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const renderPage = () => {
    switch (activeTab) {
      case 'home':
        return <HomePage />;
      case 'settings':
        return <SettingsPage />;
      case 'diagnostics':
        return <DiagnosticsPage />;
      default: {
        const _exhaustive: never = activeTab;
        return _exhaustive;
      }
    }
  };

  return (
    <div className="flex h-full min-h-0 w-full flex-col overflow-hidden bg-bg text-fg">
      <Titlebar />
      <ToastBanner />
      <div
        id="panel-main"
        role="tabpanel"
        aria-labelledby={`tab-${activeTab}`}
        tabIndex={0}
        className="novx-panel"
      >
        {renderPage()}
      </div>
      <footer className="novx-footer">
        <span className="truncate">
          NOVX Mirror v{version} · {settings?.platform === 'macos' ? 'macOS' : 'Windows'}
        </span>
        {settings?.ecoTrayMode ? <span>{t.common.ecoActive}</span> : null}
      </footer>
      <OnboardingModal />
    </div>
  );
}
