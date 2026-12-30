import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

const SHOT_DIR = join(process.cwd(), 'test-results', 'screenshots');
mkdirSync(SHOT_DIR, { recursive: true });

const VIEWPORTS = [
  { id: '520x480', label: 'Compact minimum', width: 520, height: 480 },
  { id: '720x560', label: 'Small desktop', width: 720, height: 560 },
  { id: '960x680', label: 'Default window', width: 960, height: 680 },
  { id: '1280x720', label: 'HD 720p', width: 1280, height: 720 },
  { id: '1920x1080', label: 'Full HD 1080p', width: 1920, height: 1080 },
  { id: '1080x1920', label: 'Vertical Portrait', width: 1080, height: 1920 },
] as const;

async function injectMock(
  page: Page,
  opts: {
    connected?: boolean;
    recording?: boolean;
    theme?: 'dark' | 'light' | 'midnight';
    firstLaunch?: boolean;
    platform?: 'windows' | 'macos';
  } = {},
) {
  await page.addInitScript((cfg) => {
    const connected = Boolean(cfg.connected);
    const recording = Boolean(cfg.recording);
    const theme = cfg.theme ?? 'dark';
    const firstLaunch = Boolean(cfg.firstLaunch);
    const platform = cfg.platform ?? 'windows';
    const now = Date.now();

    const settings = {
      name: 'NOVX Mirror',
      videoProfile: '1080p60',
      enableH265: true,
      videoDecoder: platform === 'macos' ? 'videotoolbox' : 'd3d11',
      audioEnabled: true,
      audioSink: 'auto',
      avSyncMode: 'sync',
      audioOffsetMs: -15,
      pinEnabled: false,
      pin: null,
      pinSet: false,
      bindIp: '192.168.1.42',
      preferredMonitor: 0,
      fullscreenOnConnect: false,
      borderless: false,
      alwaysOnTop: false,
      connectBehavior: 'keep',
      ecoTrayMode: true,
      minimizeToTray: true,
      autoStartReceiver: true,
      launchAtLogin: false,
      screenshotDir: null,
      theme,
      locale: 'fr',
      firstLaunch,
      debugLogging: false,
      capturesDirDisplay:
        platform === 'macos'
          ? '/Users/Coridor/Pictures/NovX Mirror'
          : 'C:\\Users\\Coridor\\Pictures\\NovX Mirror',
      platform,
    };

    const status = {
      status: connected ? 'connected' : 'waiting',
      device: connected ? 'iPhone 16 Pro' : null,
      connectedAtMs: connected ? now - 185_000 : null,
      receiverName: 'NOVX Mirror',
      message: null,
      recording,
      recordingStartedAtMs: recording ? now - 42_000 : null,
      mirrorFullscreen: false,
      alwaysOnTop: false,
      engineAvailable: true,
    };

    const stats = {
      resolution: connected ? { width: 1179, height: 2556 } : null,
      fps: connected ? 60 : null,
      codec: connected ? 'H.265' : null,
      audioEnabled: true,
      avSyncActive: true,
      audioOffsetMs: -15,
      bytesPerSec: connected ? 1_950_000 : null,
      latencyMs: connected ? 11 : null,
      packetLoss: connected ? 0.0 : null,
    };

    const logs = [
      {
        time: '18:30:01',
        level: 'info',
        text: 'uxplay-core v3.0.0 prêt — annonce mDNS active (NOVX Mirror, 192.168.1.42)',
      },
      {
        time: '18:30:04',
        level: 'info',
        text: 'Audio sync NTP activé (wasapi2sink low-latency=true, offset -15 ms, queue 120 ms)',
      },
      {
        time: '18:30:12',
        level: 'info',
        text: 'Connexion de iPhone 16 Pro — H.265 1179x2556 @ 60 fps (GPU D3D11)',
      },
      {
        time: '18:30:54',
        level: 'warn',
        text: 'Wi-Fi jitter spike (28 ms) — buffer audio borné compensé automatiquement',
      },
    ];

    (window as unknown as { __novxRestarts?: number }).__novxRestarts = 0;
    (window as unknown as { __novxSaved?: Array<Record<string, unknown>> }).__novxSaved = [];

    (window as unknown as Record<string, unknown>).__NOVX_MOCK__ = {
      getSettings: () => Promise.resolve({ ...settings }),
      saveSettings: (next: Record<string, unknown>) => {
        const host = window as unknown as { __novxSaved?: Array<Record<string, unknown>> };
        host.__novxSaved = [...(host.__novxSaved ?? []), { ...next }];
        Object.assign(settings, next);
        return Promise.resolve(true);
      },
      restartReceiver: () => {
        const host = window as unknown as { __novxRestarts?: number };
        host.__novxRestarts = (host.__novxRestarts ?? 0) + 1;
        return Promise.resolve();
      },
      getStatus: () => Promise.resolve({ ...status }),
      getStreamStats: () => Promise.resolve({ ...stats }),
      getLogs: () => Promise.resolve([...logs]),
      getVersion: () => Promise.resolve('3.0.0'),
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
    };
  }, opts);
}

async function assertNoOverflowAndCleanHeader(page: Page) {
  const metrics = await page.evaluate(() => {
    const docOverflow = document.documentElement.scrollWidth > document.documentElement.clientWidth;
    const header = document.querySelector('header');
    const headerRect = header?.getBoundingClientRect();
    const headerOverflow = header ? header.scrollWidth > header.clientWidth + 1 : false;
    const tabs = Array.from(document.querySelectorAll('[role="tab"]')).map((el) =>
      el.getBoundingClientRect(),
    );
    let tabOverlap = false;
    for (let i = 1; i < tabs.length; i++) {
      const prev = tabs[i - 1];
      const cur = tabs[i];
      if (prev && cur && prev.right > cur.left + 1) tabOverlap = true;
    }
    return {
      docOverflow,
      headerOverflow,
      tabOverlap,
      headerVisible: Boolean(headerRect && headerRect.height >= 36),
    };
  });

  expect(metrics.docOverflow).toBe(false);
  expect(metrics.headerOverflow).toBe(false);
  expect(metrics.tabOverlap).toBe(false);
  expect(metrics.headerVisible).toBe(true);
}

for (const vp of VIEWPORTS) {
  test.describe(`Viewport ${vp.id} (${vp.label})`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height } });

    test('Home idle + Connected live stats + Settings + Diagnostics', async ({ page }) => {
      // 1. Idle Waiting state (dark)
      await injectMock(page, { connected: false, theme: 'dark' });
      await page.goto('/');
      await page.waitForSelector('header');
      await assertNoOverflowAndCleanHeader(page);
      await page.screenshot({ path: join(SHOT_DIR, `${vp.id}-01-home-idle.png`) });

      // 2. Settings view
      await page.getByRole('tab', { name: 'Paramètres' }).click();
      await page.waitForSelector('#set-name');
      await assertNoOverflowAndCleanHeader(page);
      await page.screenshot({ path: join(SHOT_DIR, `${vp.id}-02-settings.png`) });

      // 3. Diagnostics view
      await page.getByRole('tab', { name: 'Diagnostic' }).click();
      await page.waitForSelector('input[type="search"]');
      await assertNoOverflowAndCleanHeader(page);
      await page.screenshot({ path: join(SHOT_DIR, `${vp.id}-03-diagnostics.png`) });

      // 4. Connected + Live Stats + Recording + A/V Sync Bar (dark)
      await injectMock(page, { connected: true, recording: true, theme: 'dark' });
      await page.goto('/');
      await page.waitForSelector('input[type="range"]');
      await assertNoOverflowAndCleanHeader(page);
      await page.screenshot({ path: join(SHOT_DIR, `${vp.id}-04-connected-rec-dark.png`) });
    });
  });
}

test.describe('Themes, macOS Chrome & Onboarding', () => {
  test.use({ viewport: { width: 960, height: 680 } });

  test('Light theme connected + macOS overlay chrome + Onboarding dialog', async ({ page }) => {
    await injectMock(page, { connected: true, theme: 'light', platform: 'macos' });
    await page.goto('/');
    await page.waitForSelector('input[type="range"]');
    await assertNoOverflowAndCleanHeader(page);
    await page.screenshot({ path: join(SHOT_DIR, '960x680-05-connected-light-macos.png') });

    await injectMock(page, { connected: false, theme: 'midnight', firstLaunch: true });
    await page.goto('/');
    await page.waitForSelector('[role="dialog"]');
    await page.screenshot({ path: join(SHOT_DIR, '960x680-06-onboarding-midnight.png') });
    await page.keyboard.press('Escape');
    await expect(page.locator('[role="dialog"]')).not.toBeVisible();
  });
});

test.describe('Menus qualité et selects', () => {
  test.use({ viewport: { width: 960, height: 680 } });

  test('ouverture, clavier, un seul menu, persistance, sans restart', async ({ page }) => {
    await injectMock(page, { connected: false, theme: 'dark' });
    await page.goto('/');
    await page.getByRole('tab', { name: 'Paramètres' }).click();

    const profile = page.locator('#set-profile');
    const language = page.locator('#set-lang');

    await profile.click();
    const list = page.getByRole('listbox');
    await expect(list).toBeVisible();
    await expect(list).toHaveClass(/is-open/);
    await page.screenshot({ path: join(SHOT_DIR, '960x680-07-menu-open.png') });
    const box = await list.boundingBox();
    expect(box).not.toBeNull();
    if (box) {
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(961);
      expect(box.y + box.height).toBeLessThanOrEqual(681);
    }

    await page.keyboard.press('Escape');
    await expect(page.getByRole('listbox')).toHaveCount(0);
    await expect(profile).toHaveAttribute('aria-expanded', 'false');

    await profile.click();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await page.getByRole('button', { name: 'Redémarrer' }).click();
    await expect(profile).toContainText('4K UHD · 30 fps');
    await expect.poll(async () =>
      page.evaluate(
        () =>
          (window as unknown as { __novxSaved?: Array<{ videoProfile?: string }> }).__novxSaved?.some(
            (item) => item.videoProfile === '4k30',
          ) ?? false,
      ),
    ).toBe(true);
    await expect(page.getByRole('listbox')).toHaveCount(0);

    const restarts = await page.evaluate(
      () => (window as unknown as { __novxRestarts?: number }).__novxRestarts ?? 0,
    );
    expect(restarts).toBe(0);

    await profile.click();
    await language.click();
    await expect(page.getByRole('listbox')).toHaveCount(1);
    await expect(language).toHaveAttribute('aria-expanded', 'true');
    await expect(profile).toHaveAttribute('aria-expanded', 'false');

    await page.locator('#set-name').click();
    await expect(page.getByRole('listbox')).toHaveCount(0);
  });

  test('menu onboarding : Échap ferme le menu puis le dialogue', async ({ page }) => {
    await injectMock(page, { firstLaunch: true, theme: 'dark' });
    await page.goto('/');
    await page.getByRole('button', { name: 'Français' }).click();
    await page.locator('#onb-profile').click();
    await expect(page.getByRole('listbox')).toBeVisible();
    await expect(page.getByRole('option', { name: '1080p · 60 fps', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toBeVisible();
    await expect(page.getByRole('listbox')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });
});

test.describe('Listbox dans 520×480', () => {
  test.use({ viewport: { width: 520, height: 480 } });

  test('le menu tient dans la fenêtre et enregistre le profil choisi', async ({ page }) => {
    await injectMock(page, { connected: false, theme: 'dark' });
    await page.goto('/');
    await page.getByRole('tab', { name: 'Paramètres' }).click();
    await page.locator('#set-profile').click();
    const list = page.getByRole('listbox');
    await expect(list).toBeVisible();
    const box = await list.boundingBox();
    expect(box).not.toBeNull();
    if (box) {
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(521);
      expect(box.y + box.height).toBeLessThanOrEqual(481);
    }
    await page.getByRole('option', { name: '4K UHD · 30 fps' }).click();
    await page.getByRole('button', { name: 'Redémarrer' }).click();
    await expect.poll(async () =>
      page.evaluate(
        () =>
          (window as unknown as { __novxSaved?: Array<{ videoProfile?: string }> }).__novxSaved?.some(
            (item) => item.videoProfile === '4k30',
          ) ?? false,
      ),
    ).toBe(true);
  });
});
