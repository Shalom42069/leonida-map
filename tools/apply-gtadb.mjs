#!/usr/bin/env node
/**
 * Point a Leonida Atlas checkout at the GTADB revision pinned in data/gtadb.json.
 *
 *   node tools/apply-gtadb.mjs <atlas-dir>
 *
 * The atlas pins the landmark snapshot by commit, file name and SHA-256 in several source
 * files. This rewrites those pins and regenerates the snapshot with the atlas' own sync
 * script, so the 2D catalogue and the 3D explorer accept the newer data.
 */
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync, unlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const atlas = path.resolve(process.argv[2] ?? '.');
const meta = JSON.parse(readFileSync(path.join(root, 'data', 'gtadb.json'), 'utf8'));
const gtadbSource = readFileSync(path.join(atlas, 'src/features/street-leonida/gtadb.ts'), 'utf8');
const oldRevision = /GTADB_REVISION = '([0-9a-f]{40})'/.exec(gtadbSource)?.[1];
const oldSha = /GTADB_SNAPSHOT_SHA256 =\s*'([0-9a-f]{64})'/.exec(gtadbSource)?.[1];
if (!oldRevision || !oldSha) throw new Error('Could not find the pinned GTADB revision in the atlas sources.');
if (oldRevision === meta.revision && oldSha === meta.sha256) {
  console.log(`GTADB already at ${meta.revision.slice(0, 7)}`);
  process.exit(0);
}
const replacements = [
  [oldRevision, meta.revision],
  [oldSha, meta.sha256],
  [oldRevision.slice(0, 7), meta.revision.slice(0, 7)],
];
function walk(dir, visit) {
  for (const name of readdirSync(dir)) {
    const file = path.join(dir, name);
    if (statSync(file).isDirectory()) walk(file, visit);
    else if (/\.(?:ts|tsx|mjs|md)$/.test(name)) visit(file);
  }
}
let changed = 0;
for (const dir of ['src', 'scripts', 'docs', 'tests'])
  walk(path.join(atlas, dir), (file) => {
    const before = readFileSync(file, 'utf8');
    let after = before;
    for (const [from, to] of replacements) after = after.split(from).join(to);
    if (after !== before) {
      writeFileSync(file, after);
      changed++;
    }
  });
const maps = path.join(atlas, 'public/assets/street-leonida/maps');
for (const name of readdirSync(maps))
  if (/^gtadb-landmarks-[0-9a-f]{7}\.json$/.test(name) && !name.includes(meta.revision.slice(0, 7)))
    unlinkSync(path.join(maps, name));
execFileSync('node', ['scripts/sync-gtadb-landmarks.mjs'], { cwd: atlas, stdio: 'inherit' });
console.log(`GTADB ${oldRevision.slice(0, 7)} → ${meta.revision.slice(0, 7)} (${meta.records} places), ${changed} files updated`);
