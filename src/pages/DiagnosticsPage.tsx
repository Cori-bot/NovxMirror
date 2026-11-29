import { useMemo, useState } from 'react';
import { Switch } from '../components/Switch';
import { SheetAlert } from '../components/ToastBanner';
import { useT } from '../i18n/useT';
import { getBridge } from '../lib/bridge';
import { useAppStore } from '../store/app';
import { useSettingsStore } from '../store/settings';
import type { LogEntry, Platform } from '../types';

type LevelFilter = 'all' | 'info' | 'warn' | 'error';

function platformLabel(platform: Platform | undefined): string {
  switch (platform) {
    case 'macos':
      return 'macOS';
    case 'windows':
      return 'Windows';
    case 'linux':
      return 'Linux';
    case undefined:
      return 'desktop';
    default: {
      const _exhaustive: never = platform;
      return _exhaustive;
    }
  }
}

export function DiagnosticsPage() {
  const t = useT();
  const logs = useAppStore((s) => s.logs);
  const clearLogsState = useAppStore((s) => s.clearLogsState);
  const status = useAppStore((s) => s.status);
  const showToast = useAppStore((s) => s.showToast);
  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);

  const [filter, setFilter] = useState<LevelFilter>('all');
  const [query, setQuery] = useState('');
  const [copied, setCopied] = useState(false);
  const bridge = getBridge();

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return logs.filter((entry) => {
      if (filter !== 'all' && entry.level !== filter) return false;
      if (q && !entry.text.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [logs, filter, query]);

  const handleCopy = () => {
    const text = filtered.map((l) => `[${l.time}] [${l.level.toUpperCase()}] ${l.text}`).join('\n');
    void navigator.clipboard.writeText(text).then(
      () => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 1800);
      },
      () => {
        showToast('error', t.diagnostics.copyFailed);
      },
    );
  };

  const handleClear = () => {
    clearLogsState();
    void bridge.clearLogs();
  };

  const handleToggleDebug = (checked: boolean) => {
    if (!settings) return;
    const running =
      status.status === 'starting' || status.status === 'waiting' || status.status === 'connected';
    if (checked && running) {
      showToast('info', t.diagnostics.debugRestart);
    }
    const previous = settings;
    const next = { ...settings, debugLogging: checked };
    setSettings(next);
    void bridge.saveSettings(next).catch((err: unknown) => {
      setSettings(previous);
      showToast('error', err instanceof Error ? err.message : String(err));
    });
  };

  const levelLabel = (level: LogEntry['level']): string => {
    switch (level) {
      case 'error':
        return t.diagnostics.filters.error;
      case 'warn':
        return t.diagnostics.filters.warn;
      case 'info':
        return t.diagnostics.filters.info;
      case 'debug':
        return t.diagnostics.debugLevel;
      default: {
        const _exhaustive: never = level;
        return _exhaustive;
      }
    }
  };

  const levelClass = (level: LogEntry['level']): string => {
    switch (level) {
      case 'error':
        return 'text-danger';
      case 'warn':
        return 'text-warning';
      case 'info':
        return '';
      case 'debug':
        return 'text-muted';
      default: {
        const _exhaustive: never = level;
        return _exhaustive;
      }
    }
  };

  const filters: Array<{ id: LevelFilter; label: string }> = [
    { id: 'all', label: t.diagnostics.filters.all },
    { id: 'info', label: t.diagnostics.filters.info },
    { id: 'warn', label: t.diagnostics.filters.warn },
    { id: 'error', label: t.diagnostics.filters.error },
  ];

  const syncValue =
    settings?.avSyncMode === 'lowLatency'
      ? t.home.syncLowLatency
      : `NTP (${settings?.audioOffsetMs ?? 0} ms)`;

  return (
    <main className="novx-page novx-scroll novx-page-col">
      <div className="novx-sheet is-wide novx-col">
        <SheetAlert />
        <h1>{t.diagnostics.title}</h1>
        <dl className="novx-summary">
          <div>
            <dt>{t.diagnostics.summary.engine}</dt>
            <dd className={status.engineAvailable ? 'text-success' : 'text-danger'}>
              {status.engineAvailable ? t.diagnostics.summary.ready : t.diagnostics.summary.missing}
            </dd>
          </div>
          <div>
            <dt>{t.diagnostics.summary.platform}</dt>
            <dd>{platformLabel(settings?.platform)}</dd>
          </div>
          <div>
            <dt>{t.diagnostics.summary.sync}</dt>
            <dd className="tabular-nums">{syncValue}</dd>
          </div>
          <div>
            <dt>{t.diagnostics.summary.network}</dt>
            <dd>{settings?.bindIp ?? 'Auto'}</dd>
          </div>
        </dl>

        <div className="novx-toolbar">
          <div className="novx-segment" role="group" aria-label={t.diagnostics.title}>
            {filters.map((item) => (
              <button
                key={item.id}
                type="button"
                aria-pressed={filter === item.id}
                onClick={() => setFilter(item.id)}
                className="novx-btn"
              >
                {item.label}
              </button>
            ))}
          </div>
          <div className="novx-toolbar-group">
            {settings ? (
              <label htmlFor="diag-debug" className="novx-toolbar-group">
                <span>{t.diagnostics.debugToggle}</span>
                <Switch
                  id="diag-debug"
                  checked={settings.debugLogging}
                  onChange={handleToggleDebug}
                  ariaLabel={t.diagnostics.debugToggle}
                />
              </label>
            ) : null}
            <button type="button" onClick={handleCopy} className="novx-btn novx-quiet">
              {copied ? t.diagnostics.copied : t.diagnostics.copy}
            </button>
            <button type="button" onClick={handleClear} className="novx-btn novx-quiet">
              {t.diagnostics.clear}
            </button>
          </div>
        </div>
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t.diagnostics.searchPlaceholder}
          aria-label={t.diagnostics.searchPlaceholder}
          className="novx-field novx-search"
        />

        {filtered.length === 0 ? (
          <p className="novx-empty">
            {logs.length > 0 || filter !== 'all' || query.trim().length > 0
              ? t.diagnostics.emptyFilter
              : t.diagnostics.empty}
          </p>
        ) : (
          <ul tabIndex={0} aria-label={t.diagnostics.logList} className="novx-log novx-scroll">
            {filtered.map((entry) => (
              <li key={entry.id}>
                <time className="tabular-nums">{entry.time}</time>
                <span className={levelClass(entry.level)}>{levelLabel(entry.level)}</span>
                <span className="novx-wrap">{entry.text}</span>
              </li>
            ))}
          </ul>
        )}
      </div>
    </main>
  );
}
