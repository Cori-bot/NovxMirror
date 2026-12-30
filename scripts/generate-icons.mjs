/**
 * Génère l'ensemble des icônes Windows, macOS, Tauri et Tray depuis assets/novx-logo-512.png :
 * - assets/icon.ico + src-tauri/icons/icon.ico (16/24/32/48/64/128/256)
 * - src-tauri/icons/icon.icns (macOS 16..1024px)
 * - src-tauri/icons/32x32.png, 128x128.png, 128x128@2x.png, icon.png (512px)
 * - src-tauri/icons/tray-{off,ready,connected,recording}.png (64px avec pastille d'état)
 * - public/favicon.png
 *
 * Usage : pnpm icons
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';
import pngToIco from 'png-to-ico';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const srcPng = join(root, 'assets', 'novx-logo-512.png');
const tauriIconsDir = join(root, 'src-tauri', 'icons');
const publicDir = join(root, 'public');

async function removeBlackBg(input) {
  const { data, info } = await sharp(input)
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });

  const threshold = 28;
  for (let i = 0; i < data.length; i += 4) {
    const r = data[i] ?? 0;
    const g = data[i + 1] ?? 0;
    const b = data[i + 2] ?? 0;
    if (r <= threshold && g <= threshold && b <= threshold) {
      data[i + 3] = 0;
    }
  }

  return sharp(data, {
    raw: { width: info.width, height: info.height, channels: 4 },
  })
    .png()
    .toBuffer();
}

async function resizeTransparent(transparent, size) {
  return sharp(transparent)
    .resize(size, size, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } })
    .png()
    .toBuffer();
}

/**
 * Construit un fichier Apple .icns valide à partir de PNGs PNG-encoded (icp4..ic10).
 */
function buildIcns(entries) {
  const chunks = [];
  let totalSize = 8;
  for (const { type, data } of entries) {
    const chunkLen = 8 + data.length;
    const header = Buffer.alloc(8);
    header.write(type, 0, 4, 'ascii');
    header.writeUInt32BE(chunkLen, 4);
    chunks.push(header, data);
    totalSize += chunkLen;
  }
  const fileHeader = Buffer.alloc(8);
  fileHeader.write('icns', 0, 4, 'ascii');
  fileHeader.writeUInt32BE(totalSize, 4);
  return Buffer.concat([fileHeader, ...chunks]);
}

async function buildTrayIcon(base64Png, dotColor, dim = false) {
  let base = sharp(base64Png);
  if (dim) {
    base = base.modulate({ saturation: 0.2, brightness: 0.72 });
  }
  const baseBuf = await base.png().toBuffer();

  const svgDot = Buffer.from(`
    <svg width="64" height="64" xmlns="http://www.w3.org/2000/svg">
      <circle cx="50" cy="50" r="12.5" fill="#0B0F19" />
      <circle cx="50" cy="50" r="9.5" fill="${dotColor}" />
    </svg>
  `);

  return sharp(baseBuf)
    .composite([{ input: svgDot, top: 0, left: 0 }])
    .png()
    .toBuffer();
}

async function main() {
  mkdirSync(tauriIconsDir, { recursive: true });
  mkdirSync(publicDir, { recursive: true });

  const source = readFileSync(srcPng);
  const transparent = await removeBlackBg(source);

  const [p16, p24, p32, p48, p64, p128, p256, p512, p1024] = await Promise.all([
    resizeTransparent(transparent, 16),
    resizeTransparent(transparent, 24),
    resizeTransparent(transparent, 32),
    resizeTransparent(transparent, 48),
    resizeTransparent(transparent, 64),
    resizeTransparent(transparent, 128),
    resizeTransparent(transparent, 256),
    resizeTransparent(transparent, 512),
    resizeTransparent(transparent, 1024),
  ]);

  // Windows .ico (multi-size haute netteté taskbar + titlebar + explorer)
  const ico = await pngToIco([p16, p24, p32, p48, p64, p128, p256]);
  writeFileSync(join(root, 'assets', 'icon.ico'), ico);
  writeFileSync(join(root, 'assets', 'tray-icon.ico'), ico);
  writeFileSync(join(tauriIconsDir, 'icon.ico'), ico);

  // macOS .icns
  const icns = buildIcns([
    { type: 'icp4', data: p16 },
    { type: 'icp5', data: p32 },
    { type: 'icp6', data: p64 },
    { type: 'ic07', data: p128 },
    { type: 'ic08', data: p256 },
    { type: 'ic09', data: p512 },
    { type: 'ic10', data: p1024 },
  ]);
  writeFileSync(join(tauriIconsDir, 'icon.icns'), icns);

  // Tauri standard PNGs + favicon
  writeFileSync(join(tauriIconsDir, '32x32.png'), p32);
  writeFileSync(join(tauriIconsDir, '128x128.png'), p128);
  writeFileSync(join(tauriIconsDir, '128x128@2x.png'), p256);
  writeFileSync(join(tauriIconsDir, 'icon.png'), p512);
  writeFileSync(join(publicDir, 'favicon.png'), p256);

  // Tray state icons (64x64 RGBA PNG)
  const [trayOff, trayReady, trayConnected, trayRecording] = await Promise.all([
    buildTrayIcon(p64, '#71717A', true),
    buildTrayIcon(p64, '#3B82F6', false),
    buildTrayIcon(p64, '#22C55E', false),
    buildTrayIcon(p64, '#EF4444', false),
  ]);
  writeFileSync(join(tauriIconsDir, 'tray-off.png'), trayOff);
  writeFileSync(join(tauriIconsDir, 'tray-ready.png'), trayReady);
  writeFileSync(join(tauriIconsDir, 'tray-connected.png'), trayConnected);
  writeFileSync(join(tauriIconsDir, 'tray-recording.png'), trayRecording);

  console.log('Generated all Novx v3 icons (.ico, .icns, Tauri PNGs, tray state PNGs, favicon).');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
