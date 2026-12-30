import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Select } from '../components/Select';
import { Switch } from '../components/Switch';
import { SheetAlert } from '../components/ToastBanner';
import { useT } from '../i18n/useT';
import { getBridge } from '../lib/bridge';
import { useAppStore } from '../store/app';
import { useSettingsStore } from '../store/settings';
import type { AppConfig, AvSyncMode, ConnectBehavior, Locale, Theme, VideoProfile } from '../types';

interface SettingRowProps {
  id?: string;
  hintId?: string;
  label: string;
  hint?: string;
  align?: 'end';
  children: ReactNode;
}

function SettingRow({ id, hintId, label, hint, align, children }: SettingRowProps) {
  return (
    <div className="novx-row">
      <div className="min-w-0">
        {id ? (
          <label id={`${id}-label`} htmlFor={id} className="novx-row-label">
            {label}
          </label>
        ) : (
          <div className="novx-row-label">{label}</div>
        )}
        {hint ? (
          <p id={hintId} className="novx-row-hint">
            {hint}
          </p>
        ) : null}
      </div>
      <div className={align === 'end' ? 'novx-row-control is-end' : 'novx-row-control'}>{children}</div>
    </div>
  );
}

const VIDEO_PROFILES: VideoProfile[] = ['1080p30', '1080p60', '4k30', '4k60', '1080p120'];
const PIN_FOUR_DIGITS = /^\d{4}$/;

export function SettingsPage() {
  const t = useT();
  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);
  const monitors = useSettingsStore((s) => s.monitors);
  const interfaces = useSettingsStore((s) => s.interfaces);
  const showToast = useAppStore((s) => s.showToast);
  const receiverStatus = useAppStore((s) => s.status.status);

  const [nameDraft, setNameDraft] = useState(settings?.name ?? 'NOVX Mirror');
  const [pinDraft, setPinDraft] = useState('');
  const [pinFieldOpen, setPinFieldOpen] = useState(Boolean(settings?.pinEnabled));
  const [pendingProfile, setPendingProfile] = useState<VideoProfile | null>(null);
  const mountedRef = useRef(true);
  const writeChainRef = useRef<Promise<void>>(Promise.resolve());
  const bridge = getBridge();

  useEffect(() => {
    if (document.activeElement?.id !== 'set-name') {
      setNameDraft(settings?.name ?? 'NOVX Mirror');
    }
    if (settings?.pinEnabled) setPinFieldOpen(true);
  }, [settings?.name, settings?.pinEnabled]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  if (!settings) return null;

  const isMac = settings.platform === 'macos';
  const isWindows = settings.platform === 'windows';

  const commit = (patch: Partial<AppConfig>, notifyRestart = false) => {
    const current = useSettingsStore.getState().settings;
    if (!current) return;
    const optimistic = { ...current, ...patch };
    setSettings(optimistic);

    writeChainRef.current = writeChainRef.current.then(async () => {
      const statusNow = useAppStore.getState().status.status;
      const wasLive = statusNow === 'starting' || statusNow === 'waiting' || statusNow === 'connected';
      try {
        const applied = await bridge.saveSettings(optimistic);
        if (!mountedRef.current) return;
        if (!applied) {
          showToast('error', t.settings.stopRecordingFirst);
          const fresh = await bridge.getSettings();
          if (mountedRef.current) setSettings(fresh);
          return;
        }
        const fresh = await bridge.getSettings();
        if (!mountedRef.current) return;
        setSettings(fresh);
        showToast('success', notifyRestart && wasLive ? t.settings.restarted : t.settings.saved);
      } catch (err) {
        if (!mountedRef.current) return;
        showToast('error', err instanceof Error ? err.message : String(err));
      }
    });
  };

  const handleLiveAudioOffset = (ms: number) => {
    const current = useSettingsStore.getState().settings;
    if (!current) return;
    const previous = current.audioOffsetMs;
    const clamped = Math.max(-250, Math.min(250, Math.round(ms)));
    setSettings({ ...current, audioOffsetMs: clamped });
    void bridge.setAudioOffsetMs(clamped).catch((err: unknown) => {
      if (!mountedRef.current) return;
      const fresh = useSettingsStore.getState().settings;
      if (fresh && fresh.audioOffsetMs === clamped) {
        setSettings({ ...fresh, audioOffsetMs: previous });
      }
      showToast('error', err instanceof Error ? err.message : String(err));
    });
  };

  const requestVideoProfile = (videoProfile: VideoProfile) => {
    if (videoProfile === settings.videoProfile) return;
    if (receiverStatus === 'waiting' || receiverStatus === 'connected') {
      setPendingProfile(videoProfile);
      return;
    }
    commit({ videoProfile }, true);
  };

  const handleChooseFolder = () => {
    void bridge
      .chooseCapturesFolder(settings.screenshotDir ?? settings.capturesDirDisplay)
      .then((dir) => {
        if (dir && mountedRef.current) commit({ screenshotDir: dir });
      })
      .catch((err: unknown) => {
        if (mountedRef.current) {
          showToast('error', err instanceof Error ? err.message : String(err));
        }
      });
  };

  const handleCreateShortcuts = () => {
    void bridge
      .createShortcuts()
      .then((res) => {
        showToast(res.ok ? 'success' : 'error', res.ok ? t.settings.shortcutsOk : t.settings.shortcutsFail);
      })
      .catch((err: unknown) => {
        if (mountedRef.current) {
          showToast('error', err instanceof Error ? err.message : t.settings.shortcutsFail);
        }
      });
  };

  const decoderOptions = isMac
    ? [
        { value: 'videotoolbox', label: t.settings.decoders.videotoolbox },
        { value: 'software', label: t.settings.decoders.software },
      ]
    : [
        { value: 'd3d11', label: t.settings.decoders.d3d11 },
        { value: 'd3d12', label: t.settings.decoders.d3d12 },
        { value: 'nvidia', label: t.settings.decoders.nvidia },
        { value: 'software', label: t.settings.decoders.software },
      ];

  const audioSinkOptions = isMac
    ? [
        { value: 'auto', label: t.settings.audioSinks.coreAudio },
        { value: 'autoaudiosink', label: t.settings.audioSinks.system },
      ]
    : [
        { value: 'auto', label: t.settings.audioSinks.wasapi2 },
        { value: 'wasapisink', label: t.settings.audioSinks.wasapi },
        { value: 'directsoundsink', label: t.settings.audioSinks.directSound },
        { value: 'autoaudiosink', label: t.settings.audioSinks.system },
      ];

  const pinShort = pinDraft.length > 0 && pinDraft.length < 4;

  const themes: Array<{ value: Theme; label: string }> = [
    { value: 'light', label: t.settings.themeLight },
    { value: 'dark', label: t.settings.themeDark },
    { value: 'midnight', label: t.settings.themeMidnight },
  ];

  const offsetLabel =
    settings.audioOffsetMs > 0 ? `+${settings.audioOffsetMs}` : String(settings.audioOffsetMs);

  return (
    <main className="novx-page novx-scroll">
      <div className="novx-sheet">
        <SheetAlert />
        <section className="novx-section">
          <h2>{t.settings.receiverSection}</h2>
          <div className="novx-rows">
            <SettingRow id="set-name" label={t.settings.receiverName} hint={t.settings.receiverNameHint}>
              <input
                id="set-name"
                type="text"
                maxLength={32}
                value={nameDraft}
                onChange={(e) => setNameDraft(e.target.value)}
                onBlur={() => {
                  const next = nameDraft.trim() || 'NOVX Mirror';
                  setNameDraft(next);
                  if (next !== settings.name) commit({ name: next }, true);
                }}
                className="novx-field"
              />
            </SettingRow>
            <SettingRow id="set-profile" label={t.settings.videoProfile} hint={t.settings.videoProfileHint}>
              <Select<VideoProfile>
                id="set-profile"
                ariaLabelledBy="set-profile-label"
                value={settings.videoProfile}
                options={VIDEO_PROFILES.map((profile) => ({
                  value: profile,
                  label: t.settings.profiles[profile],
                }))}
                onChange={requestVideoProfile}
              />
            </SettingRow>
            <SettingRow id="set-h265" label={t.settings.h265} hint={t.settings.h265Hint} align="end">
              <Switch
                id="set-h265"
                checked={settings.enableH265}
                onChange={(checked) => commit({ enableH265: checked }, true)}
                ariaLabel={t.settings.h265}
              />
            </SettingRow>
            <SettingRow id="set-decoder" label={t.settings.decoder} hint={t.settings.decoderHint}>
              <Select
                id="set-decoder"
                ariaLabelledBy="set-decoder-label"
                value={settings.videoDecoder}
                options={decoderOptions}
                onChange={(videoDecoder) => commit({ videoDecoder }, true)}
              />
            </SettingRow>
          </div>
        </section>

        <section className="novx-section">
          <h2>{t.settings.audioSection}</h2>
          <div className="novx-rows">
            <SettingRow id="set-audio" label={t.settings.audioEnabled} hint={t.settings.audioEnabledHint} align="end">
              <Switch
                id="set-audio"
                checked={settings.audioEnabled}
                onChange={(checked) => commit({ audioEnabled: checked }, true)}
                ariaLabel={t.settings.audioEnabled}
              />
            </SettingRow>
            <SettingRow id="set-sync-mode" label={t.settings.avSyncMode} hint={t.settings.avSyncModeHint}>
              <Select<AvSyncMode>
                id="set-sync-mode"
                ariaLabelledBy="set-sync-mode-label"
                value={settings.avSyncMode}
                disabled={!settings.audioEnabled}
                options={[
                  { value: 'sync', label: t.settings.avSyncModes.sync },
                  { value: 'lowLatency', label: t.settings.avSyncModes.lowLatency },
                ]}
                onChange={(avSyncMode) => commit({ avSyncMode }, true)}
              />
            </SettingRow>
            <SettingRow
              id="set-audio-offset"
              hintId="set-audio-offset-hint"
              label={t.settings.audioOffset}
              hint={t.settings.audioOffsetHint}
            >
              <div>
                <div className="novx-toolbar-group novx-spread">
                  <span className="tabular-nums">{offsetLabel} ms</span>
                  {settings.audioOffsetMs !== 0 ? (
                    <button
                      type="button"
                      onClick={() => handleLiveAudioOffset(0)}
                      className="novx-btn novx-quiet"
                    >
                      {t.home.avSyncBar.reset}
                    </button>
                  ) : null}
                </div>
                <input
                  id="set-audio-offset"
                  type="range"
                  min={-250}
                  max={250}
                  step={5}
                  disabled={!settings.audioEnabled}
                  value={settings.audioOffsetMs}
                  aria-describedby="set-audio-offset-hint"
                  onChange={(e) => handleLiveAudioOffset(Number(e.target.value))}
                  className="novx-range"
                />
              </div>
            </SettingRow>
            <SettingRow id="set-audio-sink" label={t.settings.audioSink} hint={t.settings.audioSinkHint}>
              <Select
                id="set-audio-sink"
                ariaLabelledBy="set-audio-sink-label"
                value={settings.audioSink}
                disabled={!settings.audioEnabled}
                options={audioSinkOptions}
                onChange={(audioSink) => commit({ audioSink }, true)}
              />
            </SettingRow>
          </div>
        </section>

        <section className="novx-section">
          <h2>{t.settings.displaySection}</h2>
          <div className="novx-rows">
            {monitors.length > 0 ? (
              <SettingRow id="set-monitor" label={t.settings.monitor} hint={t.settings.monitorHint}>
                <Select
                  id="set-monitor"
                  ariaLabelledBy="set-monitor-label"
                  value={settings.preferredMonitor === null ? '' : String(settings.preferredMonitor)}
                  options={[
                    { value: '', label: t.settings.monitorPrimary },
                    ...monitors.map((monitor) => ({
                      value: String(monitor.index),
                      label: `${monitor.name}${monitor.primary ? ' ★' : ''}`,
                    })),
                  ]}
                  onChange={(next) =>
                    commit({ preferredMonitor: next === '' ? null : Number(next) }, true)
                  }
                />
              </SettingRow>
            ) : null}
            <SettingRow
              id="set-fs"
              label={t.settings.fullscreenOnConnect}
              hint={t.settings.fullscreenOnConnectHint}
              align="end"
            >
              <Switch
                id="set-fs"
                checked={settings.fullscreenOnConnect}
                onChange={(checked) => commit({ fullscreenOnConnect: checked }, true)}
                ariaLabel={t.settings.fullscreenOnConnect}
              />
            </SettingRow>
            <SettingRow id="set-borderless" label={t.settings.borderless} hint={t.settings.borderlessHint} align="end">
              <Switch
                id="set-borderless"
                checked={settings.borderless}
                onChange={(checked) => commit({ borderless: checked }, true)}
                ariaLabel={t.settings.borderless}
              />
            </SettingRow>
            <SettingRow id="set-topmost" label={t.settings.alwaysOnTop} hint={t.settings.alwaysOnTopHint} align="end">
              <Switch
                id="set-topmost"
                checked={settings.alwaysOnTop}
                onChange={(checked) => commit({ alwaysOnTop: checked }, false)}
                ariaLabel={t.settings.alwaysOnTop}
              />
            </SettingRow>
            <SettingRow
              id="set-connect-behavior"
              label={t.settings.connectBehavior}
              hint={t.settings.connectBehaviorHint}
            >
              <Select<ConnectBehavior>
                id="set-connect-behavior"
                ariaLabelledBy="set-connect-behavior-label"
                value={settings.connectBehavior}
                options={[
                  { value: 'keep', label: t.settings.connectKeep },
                  { value: 'hide', label: t.settings.connectHide },
                ]}
                onChange={(connectBehavior) => commit({ connectBehavior })}
              />
            </SettingRow>
          </div>
        </section>

        <section className="novx-section">
          <h2>{t.settings.networkSection}</h2>
          <div className="novx-rows">
            <SettingRow id="set-nic" label={t.settings.networkAdapter} hint={t.settings.networkAdapterHint}>
              <Select
                id="set-nic"
                ariaLabelledBy="set-nic-label"
                value={settings.bindIp ?? ''}
                options={[
                  { value: '', label: t.settings.networkAuto },
                  ...interfaces.map((nic) => ({
                    value: nic.ip,
                    label: `${nic.name} (${nic.ip})`,
                  })),
                ]}
                onChange={(next) => commit({ bindIp: next === '' ? null : next }, true)}
              />
            </SettingRow>
            <SettingRow id="set-pin-toggle" label={t.settings.pinEnabled} hint={t.settings.pinEnabledHint} align="end">
              <Switch
                id="set-pin-toggle"
                checked={settings.pinEnabled}
                onChange={(checked) => {
                  if (!checked) {
                    setPinFieldOpen(false);
                    setPinDraft('');
                    commit({ pinEnabled: false, pin: null }, true);
                    return;
                  }
                  setPinFieldOpen(true);
                  if (PIN_FOUR_DIGITS.test(pinDraft)) {
                    commit({ pinEnabled: true, pin: pinDraft }, true);
                  } else if (settings.pinSet) {
                    commit({ pinEnabled: true }, true);
                  }
                }}
                ariaLabel={t.settings.pinEnabled}
              />
            </SettingRow>
            {pinFieldOpen || settings.pinEnabled ? (
              <SettingRow id="set-pin" label={t.settings.pinCode} hint={t.settings.pinCodeHint}>
                <input
                  id="set-pin"
                  type="password"
                  inputMode="numeric"
                  autoComplete="off"
                  maxLength={4}
                  placeholder={settings.pinSet ? '••••' : '1234'}
                  value={pinDraft}
                  aria-invalid={pinShort || undefined}
                  aria-describedby={pinShort ? 'set-pin-status' : undefined}
                  onChange={(e) => {
                    const digits = e.target.value.replace(/\D/g, '').slice(0, 4);
                    setPinDraft(digits);
                    if (digits.length === 4) {
                      commit({ pinEnabled: true, pin: digits }, true);
                    }
                  }}
                  className="novx-field novx-field-pin"
                />
                {pinShort ? (
                  <p id="set-pin-status" className="novx-row-hint">
                    {t.settings.pinInactive}
                  </p>
                ) : null}
              </SettingRow>
            ) : null}
          </div>
        </section>

        <section className="novx-section">
          <h2>{t.settings.appSection}</h2>
          <div className="novx-rows">
            <SettingRow label={t.settings.theme}>
              <div className="novx-segment" role="group" aria-label={t.settings.theme}>
                {themes.map((theme) => (
                  <button
                    key={theme.value}
                    type="button"
                    aria-pressed={settings.theme === theme.value}
                    onClick={() => commit({ theme: theme.value })}
                    className="novx-btn"
                  >
                    {theme.label}
                  </button>
                ))}
              </div>
            </SettingRow>
            <SettingRow id="set-lang" label={t.settings.language}>
              <Select<Locale>
                id="set-lang"
                ariaLabelledBy="set-lang-label"
                value={settings.locale}
                options={[
                  { value: 'fr', label: 'Français' },
                  { value: 'en', label: 'English' },
                  { value: 'de', label: 'Deutsch' },
                ]}
                onChange={(locale) => commit({ locale })}
              />
            </SettingRow>
            <SettingRow id="set-folder" label={t.settings.capturesFolder}>
              <div>
                <input
                  id="set-folder"
                  type="text"
                  readOnly
                  value={settings.capturesDirDisplay}
                  className="novx-field"
                />
                <div className="novx-toolbar-group novx-mt-8">
                  <button type="button" onClick={handleChooseFolder} className="novx-btn novx-quiet">
                    {t.settings.capturesChoose}
                  </button>
                  <button
                    type="button"
                    onClick={() => commit({ screenshotDir: null })}
                    className="novx-btn novx-quiet"
                  >
                    {t.settings.capturesDefault}
                  </button>
                  <button
                    type="button"
                    onClick={() => void bridge.openCapturesFolder()}
                    className="novx-btn novx-quiet"
                  >
                    {t.settings.capturesOpen}
                  </button>
                </div>
              </div>
            </SettingRow>
            <SettingRow id="set-eco-tray" label={t.settings.ecoTray} hint={t.settings.ecoTrayHint} align="end">
              <Switch
                id="set-eco-tray"
                checked={settings.ecoTrayMode}
                onChange={(checked) => commit({ ecoTrayMode: checked })}
                ariaLabel={t.settings.ecoTray}
              />
            </SettingRow>
            <SettingRow
              id="set-min-tray"
              label={t.settings.minimizeToTray}
              hint={t.settings.minimizeToTrayHint}
              align="end"
            >
              <Switch
                id="set-min-tray"
                checked={settings.minimizeToTray}
                onChange={(checked) => commit({ minimizeToTray: checked })}
                ariaLabel={t.settings.minimizeToTray}
              />
            </SettingRow>
            <SettingRow
              id="set-autostart-rx"
              label={t.settings.autoStartReceiver}
              hint={t.settings.autoStartReceiverHint}
              align="end"
            >
              <Switch
                id="set-autostart-rx"
                checked={settings.autoStartReceiver}
                onChange={(checked) => commit({ autoStartReceiver: checked })}
                ariaLabel={t.settings.autoStartReceiver}
              />
            </SettingRow>
            <SettingRow id="set-login" label={t.settings.launchAtLogin} hint={t.settings.launchAtLoginHint} align="end">
              <Switch
                id="set-login"
                checked={settings.launchAtLogin}
                onChange={(checked) => commit({ launchAtLogin: checked })}
                ariaLabel={t.settings.launchAtLogin}
              />
            </SettingRow>
            {isWindows ? (
              <SettingRow label={t.settings.shortcuts} hint={t.settings.shortcutsHint} align="end">
                <button type="button" onClick={handleCreateShortcuts} className="novx-btn novx-quiet">
                  {t.settings.shortcutsCreate}
                </button>
              </SettingRow>
            ) : null}
          </div>
        </section>
      </div>
      {pendingProfile ? (
        <div
          className="novx-backdrop"
          role="dialog"
          aria-modal="true"
          aria-labelledby="restart-confirm-title"
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              e.stopPropagation();
              setPendingProfile(null);
            }
          }}
        >
          <div className="novx-dialog">
            <p id="restart-confirm-title" className="novx-status-title">
              {t.settings.restartConfirm}
            </p>
            <div className="novx-toolbar-group novx-end novx-mt-16">
              <button type="button" onClick={() => setPendingProfile(null)} className="novx-btn novx-quiet">
                {t.common.cancel}
              </button>
              <button
                type="button"
                autoFocus
                onClick={() => {
                  const next = pendingProfile;
                  setPendingProfile(null);
                  commit({ videoProfile: next }, true);
                }}
                className="novx-btn novx-primary"
              >
                {t.settings.restartNow}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </main>
  );
}
