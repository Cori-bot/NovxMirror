import { FolderOpen, Minus, Moon, Square, Sun, X } from 'lucide-react';
import logo from '../assets/novx-logo.svg';
import { getBridge } from '../lib/bridge';
import { useAppStore } from '../store/app';
import { useSettingsStore } from '../store/settings';
import { useT } from '../i18n/useT';
import type { ActiveTab, Theme } from '../types';

const THEME_CYCLE: Theme[] = ['dark', 'midnight', 'light'];

const PANEL_FOCUSABLE =
  'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), a[href]';

export function Titlebar() {
  const t = useT();
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const status = useAppStore((s) => s.status);
  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);

  const isMac = settings?.platform === 'macos';
  const bridge = getBridge();

  const cycleTheme = () => {
    if (!settings) return;
    const idx = THEME_CYCLE.indexOf(settings.theme);
    const nextTheme = THEME_CYCLE[(idx + 1) % THEME_CYCLE.length] ?? 'dark';
    const next = { ...settings, theme: nextTheme };
    setSettings(next);
    void bridge.saveSettings(next);
  };

  const dotClass = status.recording
    ? 'is-rec'
    : status.status === 'connected'
      ? 'is-live'
      : status.status === 'waiting' || status.status === 'starting'
        ? 'is-wait'
        : '';

  const tabs: Array<{ id: ActiveTab; label: string }> = [
    { id: 'home', label: t.nav.home },
    { id: 'settings', label: t.nav.settings },
    { id: 'diagnostics', label: t.nav.diagnostics },
  ];

  const closeLabel = settings?.minimizeToTray === false ? t.titlebar.quit : t.titlebar.close;

  const renderThemeIcon = () => {
    const currentTheme: Theme = settings?.theme ?? 'dark';
    switch (currentTheme) {
      case 'light':
        return <Sun size={14} strokeWidth={1.75} aria-hidden="true" />;
      case 'midnight':
        return <Moon size={14} strokeWidth={1.75} aria-hidden="true" />;
      case 'dark':
        return <Moon size={14} strokeWidth={1.75} aria-hidden="true" />;
      default: {
        const _exhaustive: never = currentTheme;
        return _exhaustive;
      }
    }
  };

  return (
    <header className="novx-titlebar" data-tauri-drag-region>
      <div className={`novx-brand ${isMac ? 'pl-16' : ''}`} data-tauri-drag-region>
        <img src={logo} alt="" aria-hidden="true" width={18} height={18} />
        <span className="novx-brand-name">{t.appName}</span>
        <span className={`novx-dot ${dotClass}`} aria-hidden="true" />
      </div>

      <nav
        role="tablist"
        aria-label="Navigation"
        onKeyDown={(e) => {
          const idx = tabs.findIndex((tb) => tb.id === activeTab);
          if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
            e.preventDefault();
            const next =
              e.key === 'ArrowRight'
                ? tabs[(idx + 1) % tabs.length]
                : tabs[(idx - 1 + tabs.length) % tabs.length];
            if (!next) return;
            setActiveTab(next.id);
            document.getElementById(`tab-${next.id}`)?.focus();
            return;
          }
          if (
            e.key === 'Tab' &&
            !e.shiftKey &&
            e.target instanceof HTMLElement &&
            e.target.getAttribute('role') === 'tab'
          ) {
            const panel = document.getElementById('panel-main');
            if (!panel) return;
            e.preventDefault();
            const first = panel.querySelector<HTMLElement>(PANEL_FOCUSABLE);
            if (first) first.focus();
            else panel.focus();
          }
        }}
        className="novx-tabs"
      >
        {tabs.map((tab) => {
          const isActive = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              id={`tab-${tab.id}`}
              type="button"
              role="tab"
              aria-selected={isActive}
              aria-controls="panel-main"
              tabIndex={isActive ? 0 : -1}
              onClick={() => setActiveTab(tab.id)}
              className="novx-btn"
            >
              {tab.label}
            </button>
          );
        })}
      </nav>

      <div className="novx-title-actions">
        <button
          type="button"
          onClick={() => void bridge.openCapturesFolder()}
          aria-label={t.titlebar.openCaptures}
          title={t.titlebar.openCaptures}
          className="novx-btn novx-icon-btn novx-captures"
        >
          <FolderOpen size={14} strokeWidth={1.75} aria-hidden="true" />
        </button>
        <button
          type="button"
          onClick={cycleTheme}
          aria-label={t.titlebar.toggleTheme}
          title={t.titlebar.toggleTheme}
          className="novx-btn novx-icon-btn"
        >
          {renderThemeIcon()}
        </button>
        {!isMac ? (
          <div className="novx-window-controls">
            <button
              type="button"
              onClick={() => void bridge.minimizeWindow()}
              aria-label={t.titlebar.minimize}
              title={t.titlebar.minimize}
              className="novx-btn novx-icon-btn"
            >
              <Minus size={13} strokeWidth={1.75} aria-hidden="true" />
            </button>
            <button
              type="button"
              onClick={() => void bridge.toggleMaximizeWindow()}
              aria-label={t.titlebar.maximize}
              title={t.titlebar.maximize}
              className="novx-btn novx-icon-btn"
            >
              <Square size={11} strokeWidth={1.75} aria-hidden="true" />
            </button>
            <button
              type="button"
              onClick={() => void bridge.closeOrHideWindow()}
              aria-label={closeLabel}
              title={closeLabel}
              className="novx-btn novx-icon-btn is-close"
            >
              <X size={14} strokeWidth={1.75} aria-hidden="true" />
            </button>
          </div>
        ) : null}
      </div>
    </header>
  );
}
