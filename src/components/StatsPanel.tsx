import { useAppStore } from '../store/app';
import { useSettingsStore } from '../store/settings';
import { useTimer } from '../hooks/useTimer';
import { useT } from '../i18n/useT';
import { getBridge } from '../lib/bridge';

function formatBitrate(bytesPerSec: number | null): string {
  if (bytesPerSec === null) return '—';
  if (bytesPerSec <= 0) return '0 kbps';
  const mbps = (bytesPerSec * 8) / 1_000_000;
  if (mbps >= 10) return `${mbps.toFixed(0)} Mbps`;
  if (mbps >= 1) return `${mbps.toFixed(1)} Mbps`;
  return `${((bytesPerSec * 8) / 1000).toFixed(0)} kbps`;
}

function formatLoss(ratio: number | null): string {
  if (ratio === null || ratio < 0) return '—';
  const pct = ratio * 100;
  if (pct < 0.001) return '0%';
  if (pct < 1) return `${pct.toFixed(2)}%`;
  return `${pct.toFixed(1)}%`;
}

export function StatsPanel() {
  const t = useT();
  const status = useAppStore((s) => s.status);
  const stats = useAppStore((s) => s.stats);
  const showToast = useAppStore((s) => s.showToast);
  const settings = useSettingsStore((s) => s.settings);
  const setSettings = useSettingsStore((s) => s.setSettings);
  const setStats = useAppStore((s) => s.setStats);

  const elapsed = useTimer(status.status === 'connected' ? status.connectedAtMs : null);
  const bridge = getBridge();

  if (status.status !== 'connected') return null;

  const offsetMs = stats.audioOffsetMs;

  const applyOffset = (nextMs: number) => {
    const previous = offsetMs;
    const clamped = Math.max(-250, Math.min(250, Math.round(nextMs)));
    setStats({ ...stats, audioOffsetMs: clamped });
    if (settings) {
      setSettings({ ...settings, audioOffsetMs: clamped });
    }
    void bridge.setAudioOffsetMs(clamped).catch((err: unknown) => {
      const freshStats = useAppStore.getState().stats;
      const freshSettings = useSettingsStore.getState().settings;
      if (freshStats.audioOffsetMs === clamped) {
        setStats({ ...freshStats, audioOffsetMs: previous });
      }
      if (freshSettings && freshSettings.audioOffsetMs === clamped) {
        setSettings({ ...freshSettings, audioOffsetMs: previous });
      }
      showToast('error', err instanceof Error ? err.message : String(err));
    });
  };

  const resolutionText = stats.resolution
    ? `${stats.resolution.width} × ${stats.resolution.height}`
    : t.stats.unknown;
  const fpsText = stats.fps !== null ? `${stats.fps} fps` : t.stats.unknown;
  const latencyText = stats.latencyMs !== null ? `${stats.latencyMs} ms` : t.stats.unknown;
  const syncText = !stats.audioEnabled
    ? t.stats.audioOff
    : stats.avSyncActive
      ? `NTP (${offsetMs >= 0 ? `+${offsetMs}` : offsetMs} ms)`
      : t.home.syncLowLatency;
  const offsetLabel = offsetMs > 0 ? `+${offsetMs}` : String(offsetMs);

  return (
    <section aria-label={t.stats.live}>
      <dl className="novx-metrics">
        <div>
          <dt>{t.stats.duration}</dt>
          <dd className="tabular-nums">{elapsed}</dd>
        </div>
        <div>
          <dt>{t.stats.resolution}</dt>
          <dd>{resolutionText}</dd>
        </div>
        <div>
          <dt>{t.stats.fps}</dt>
          <dd>{fpsText}</dd>
        </div>
        <div>
          <dt>{t.stats.bandwidth}</dt>
          <dd>{formatBitrate(stats.bytesPerSec)}</dd>
        </div>
        <div>
          <dt>{t.stats.latency}</dt>
          <dd>{latencyText}</dd>
        </div>
        <div>
          <dt>{t.stats.loss}</dt>
          <dd>{formatLoss(stats.packetLoss)}</dd>
        </div>
        <div>
          <dt>{t.stats.codec}</dt>
          <dd>{stats.codec ?? t.stats.unknown}</dd>
        </div>
        <div>
          <dt>{t.stats.audioSync}</dt>
          <dd>{syncText}</dd>
        </div>
      </dl>

      {stats.audioEnabled ? (
        <div className="novx-section">
          <div className="novx-toolbar-group novx-spread">
            <h2>{t.home.avSyncBar.title}</h2>
            <div className="novx-toolbar-group">
              <button type="button" onClick={() => applyOffset(offsetMs - 10)} className="novx-btn novx-quiet" aria-label="-10 ms">
                −10
              </button>
              <span className="tabular-nums">{offsetLabel} ms</span>
              <button type="button" onClick={() => applyOffset(offsetMs + 10)} className="novx-btn novx-quiet" aria-label="+10 ms">
                +10
              </button>
              {offsetMs !== 0 ? (
                <button type="button" onClick={() => applyOffset(0)} className="novx-btn novx-quiet">
                  {t.home.avSyncBar.reset}
                </button>
              ) : null}
            </div>
          </div>
          <p id="live-offset-hint" className="novx-row-hint">
            {t.settings.audioOffsetHint}
          </p>
          <input
            type="range"
            min={-250}
            max={250}
            step={5}
            value={offsetMs}
            aria-label={t.home.avSyncBar.title}
            aria-describedby="live-offset-hint"
            onChange={(e) => applyOffset(Number(e.target.value))}
            className="novx-range"
          />
          <div className="novx-toolbar-group novx-spread novx-mt-6">
            <span className="novx-row-hint">{t.home.avSyncBar.early}</span>
            <span className="novx-row-hint">{t.home.avSyncBar.late}</span>
          </div>
        </div>
      ) : null}
    </section>
  );
}
