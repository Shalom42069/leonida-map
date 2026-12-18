// Builds a Leaflet tile pyramid (CRS.Simple) from Leonida Atlas' full-detail basemap.webp.
// Usage: node tools/make-tiles.mjs <atlas-checkout> <output-dir>
// Map units: x = west..east, y = south..north (Leaflet lat = y). Pixel at zoom z: (x·2^z, −y·2^z).
import { createRequire } from 'node:module';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';

const [atlasDir, outDir] = process.argv.slice(2).map((p) => resolve(p));
if (!atlasDir || !outDir) throw new Error('usage: make-tiles.mjs <atlas-dir> <out-dir>');
const sharp = createRequire(join(atlasDir, 'package.json'))('sharp');

const BOUNDS = { west: -16000, east: 4000, south: -8000, north: 12000 }; // CANONICAL_BOUNDS
const MAX_ZOOM = -1; // basemap.webp: 10000 px over 20000 units → 0.5 px/unit = 2^-1
const MIN_ZOOM = -7;
const TILE = 256;
const source = join(atlasDir, 'public/assets/gta6-leonida-atlas/basemap.webp');

const meta = await sharp(source, { limitInputPixels: false }).metadata();
// Sea colour from the bottom-right corner, used to pad tiles that extend past the image.
const corner = await sharp(source, { limitInputPixels: false })
  .extract({ left: meta.width - 4, top: meta.height - 4, width: 1, height: 1 })
  .removeAlpha()
  .raw()
  .toBuffer();
const background = { r: corner[0], g: corner[1], b: corner[2] };

let total = 0;
for (let z = MAX_ZOOM; z >= MIN_ZOOM; z--) {
  const s = 2 ** z;
  const width = Math.round((BOUNDS.east - BOUNDS.west) * s);
  const height = Math.round((BOUNDS.north - BOUNDS.south) * s);
  const x0 = Math.round(BOUNDS.west * s);
  const y0 = Math.round(-BOUNDS.north * s);
  const txMin = Math.floor(x0 / TILE);
  const txMax = Math.floor((x0 + width - 1) / TILE);
  const tyMin = Math.floor(y0 / TILE);
  const tyMax = Math.floor((y0 + height - 1) / TILE);
  const canvasW = (txMax - txMin + 1) * TILE;
  const canvasH = (tyMax - tyMin + 1) * TILE;
  const left = x0 - txMin * TILE;
  const top = y0 - tyMin * TILE;
  const { data } = await sharp(source, { limitInputPixels: false })
    .removeAlpha()
    .resize(width, height, { kernel: 'lanczos3', fit: 'fill' })
    .extend({ left, top, right: canvasW - width - left, bottom: canvasH - height - top, background })
    .raw()
    .toBuffer({ resolveWithObject: true });
  const rowBytes = canvasW * 3;
  const tileRow = TILE * 3;
  const jobs = [];
  for (let ty = tyMin; ty <= tyMax; ty++) {
    for (let tx = txMin; tx <= txMax; tx++) {
      const tile = Buffer.allocUnsafe(TILE * tileRow);
      const ox = (tx - txMin) * tileRow;
      const oy = (ty - tyMin) * TILE;
      for (let row = 0; row < TILE; row++)
        data.copy(tile, row * tileRow, (oy + row) * rowBytes + ox, (oy + row) * rowBytes + ox + tileRow);
      const dir = join(outDir, String(z), String(tx));
      jobs.push(
        mkdir(dir, { recursive: true }).then(async () =>
          writeFile(
            join(dir, `${ty}.webp`),
            await sharp(tile, { raw: { width: TILE, height: TILE, channels: 3 } })
              .webp({ quality: 80, effort: 4 })
              .toBuffer(),
          ),
        ),
      );
      if (jobs.length >= 32) await Promise.all(jobs.splice(0));
    }
  }
  await Promise.all(jobs);
  const count = (txMax - txMin + 1) * (tyMax - tyMin + 1);
  total += count;
  console.log(`z=${z}: ${count} tiles (${width}×${height} px)`);
}
console.log(`total ${total} tiles → ${outDir}`);
