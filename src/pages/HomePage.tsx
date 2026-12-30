import { useCallback, useState } from 'react';
import { SheetAlert } from '../components/ToastBanner';
import { StatsPanel } from '../components/StatsPanel';
import { useTimer } from '../hooks/useTimer';
import { useT } from '../i18n/useT';
import { getBridge } from '../lib/bridge';
import { messageWithPath } from '../lib/notices';
import { useAppStore } from '../store/app';
import { useSettingsStore } from '../store/settings';

export function HomePage() {
  const t = useT();
  const status = useAppStore((s) => s.status);
  const showToast = useAppStore((s) => s.showToast);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const setErrorBanner = useAppStore((s) => s.setErrorBanner);
  const settings = useSettingsStore((s) => s.settings);

  const [busyAction, setBusyAction] = useState<'toggle' | 'record' | 'screenshot' | null>(null);
  const recElapsed = useTimer(status.recording ? status.recordingStartedAtMs : null);
  const bridge = getBridge();

  const isRunning = status.status !== 'stopped' && status.status !== 'error';
  const isConnected = status.status === 'connected';

  const handleToggleReceiver = useCallback(() => {
    setBusyAction('toggle');
    void (async () => {
      try {
        if (isRunning) {
          await bridge.stopReceiver();
        } else {
          setErrorBanner(null);
          await bridge.startReceiver();
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setErrorBanner(msg);
      } finally {
        setBusyAction(null);
      }
    })();
  }, [bridge, isRunning, setErrorBanner]);

  const handleScreenshot = useCallback(() => {
    setBusyAction('screenshot');
    void bridge
      .takeScreenshot()
      .then((res) => {
        if (res.ok) {
          showToast('success', messageWithPath(t.toasts.screenshotSaved, res.filePath), 'openCaptures');
        } else {
          showToast('error', res.error ?? t.toasts.screenshotFailed);
        }
      })
      .catch((err: unknown) => {
        showToast('error', err instanceof Error ? err.message : t.toasts.screenshotFailed);
      })
      .finally(() => setBusyAction(null));
  }, [bridge, showToast, t.toasts.screenshotFailed, t.toasts.screenshotSaved]);

  const handleToggleRecord = useCallback(() => {
    setBusyAction('record');
    void (status.recording ? bridge.stopRecording() : bridge.startRecording())
      .then((res) => {
        if (!res.ok) {
          showToast('error', res.error ?? t.toasts.recordingFailed);
        } else if (!res.recording) {
          showToast('success', messageWithPath(t.toasts.recordingSaved, res.filePath), 'openCaptures');
        }
      })
      .catch((err: unknown) => {
        showToast('error', err instanceof Error ? err.message : t.toasts.recordingFailed);
      })
      .finally(() => setBusyAction(null));
  }, [bridge, showToast, status.recording, t.toasts.recordingFailed, t.toasts.recordingSaved]);

  const statusMeta = (() => {
    switch (status.status) {
      case 'stopped':
        return t.status.stopped;
      case 'starting':
        return t.status.starting;
      case 'waiting':
        return t.status.waiting;
      case 'connected':
        return t.status.connected;
      case 'error':
        return t.status.error;
      default: {
        const _exhaustive: never = status.status;
        return _exhaustive;
      }
    }
  })();

  const profileLabel = settings ? t.settings.profiles[settings.videoProfile] : '1080p · 60 fps';
  const syncLabel = settings?.avSyncMode === 'lowLatency' ? t.home.syncLowLatency : t.home.syncNtp;
  const offsetMs = settings?.audioOffsetMs ?? 0;
  const offsetLabel = offsetMs > 0 ? `+${offsetMs}` : String(offsetMs);

  const reportMirrorError = (err: unknown) => {
    showToast('error', err instanceof Error ? err.message : t.toasts.actionFailed);
  };

  const openAudioOffset = () => {
    setActiveTab('settings');
    window.setTimeout(() => {
      document.getElementById('set-audio-offset')?.focus();
    }, 0);
  };

  return (
    <main className="novx-page novx-scroll">
      <div className="novx-sheet">
        <SheetAlert />
        {!status.engineAvailable ? (
          <div role="alert" className="novx-alert">
            <strong>{t.home.engineMissingTitle}</strong>
            <p>{t.home.engineMissingDesc}</p>
          </div>
        ) : null}

        <h1 className="novx-status-title">
          {isConnected && status.device ? status.device : statusMeta.label}
        </h1>
        <p className="novx-status-sub">{statusMeta.sub}</p>

        <div className="novx-actions">
          <button
            type="button"
            disabled={busyAction === 'toggle'}
            onClick={handleToggleReceiver}
            aria-pressed={isRunning}
            aria-busy={status.status === 'starting' || busyAction === 'toggle'}
            className={`novx-btn ${isRunning ? 'novx-quiet' : 'novx-primary'}`}
          >
            {isRunning ? t.home.stopAction : t.home.startAction}
          </button>

          {isConnected ? (
            <>
              <button
                type="button"
                disabled={busyAction === 'record'}
                onClick={handleToggleRecord}
                aria-pressed={status.recording}
                className={`novx-btn novx-quiet ${status.recording ? 'is-recording' : ''}`}
              >
                {status.recording
                  ? `${t.home.actions.recordStop} ${recElapsed}`
                  : t.home.actions.record}
              </button>
              <button
                type="button"
                disabled={busyAction === 'screenshot'}
                onClick={handleScreenshot}
                className="novx-btn novx-quiet"
              >
                {t.home.actions.screenshot}
              </button>
              <button
                type="button"
                onClick={() => void bridge.toggleMirrorFullscreen().catch(reportMirrorError)}
                className="novx-btn novx-quiet"
              >
                {status.mirrorFullscreen ? t.home.actions.exitFullscreen : t.home.actions.fullscreen}
              </button>
              <button
                type="button"
                onClick={() => void bridge.setAlwaysOnTop(!status.alwaysOnTop).catch(reportMirrorError)}
                aria-pressed={status.alwaysOnTop}
                className={`novx-btn novx-quiet ${status.alwaysOnTop ? 'is-on' : ''}`}
              >
                {status.alwaysOnTop ? t.home.actions.pinned : t.home.actions.pin}
              </button>
              <button
                type="button"
                onClick={() => void bridge.resetMirrorWindow().catch(reportMirrorError)}
                className="novx-btn novx-quiet"
              >
                {t.home.actions.resetFit}
              </button>
            </>
          ) : null}
        </div>

        {!isConnected ? (
          <section className="novx-section">
            <h2>{t.home.guideTitle}</h2>
            {status.status === 'waiting' ? (
              <p className="novx-status-sub">
                {t.home.guideStep} <strong>{status.receiverName}</strong>
              </p>
            ) : null}
            {status.status === 'stopped' || status.status === 'error' ? (
              <p className="novx-status-sub">{t.home.startFirst}</p>
            ) : null}
            <dl className="novx-metrics">
              <div>
                <dt>{t.home.receiverLabel}</dt>
                <dd>{status.receiverName}</dd>
              </div>
              <div>
                <dt>{t.home.profileLabel}</dt>
                <dd>{profileLabel}</dd>
              </div>
              <div>
                <dt>{t.home.syncLabel}</dt>
                <dd>
                  {syncLabel} · {offsetLabel} ms
                </dd>
              </div>
            </dl>
            <button type="button" onClick={openAudioOffset} className="novx-btn novx-quiet novx-mt-8">
              {t.home.adjustOffset}
            </button>
          </section>
        ) : (
          <StatsPanel />
        )}
      </div>
    </main>
  );
}
