#!/usr/bin/env node
/**
 * Open-data aggregation for Leonida Map.
 *
 *   node tools/sync-open-data.mjs            fetch every source, rebuild data/open-markers.json
 *   node tools/sync-open-data.mjs --offline  rebuild from data/snapshots/ without network
 *
 * Fetches the freely licensed GTA 6 map datasets, stores each one as a snapshot, converts all
 * of them into one schema in game coordinates (the GTADB frame the app's map uses), merges the
 * categories into the app's filter types and de-duplicates across sources.
 *
 * Output:
 *   data/open-markers.json   the merged dataset the app bundles (see `record()` for the schema)
 *   data/gtadb.json          pinned GTADB revision + sha256 (applied by tools/apply-gtadb.mjs)
 *   data/open-data-report.md source matrix, marker counts per category, dedupe statistics
 *
 * Only sources whose licence or terms allow reuse are listed in SOURCES. Adding one means:
 * a fetch entry, a `read…()` function that yields records, and rows in the category tables.
 */
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SNAP = path.join(ROOT, 'data', 'snapshots');
const OFFLINE = process.argv.includes('--offline');

// ───────────────────────── sources ─────────────────────────

const SOURCES = {
  gtavimap: {
    name: 'GTAVIMap (jeanropke)',
    url: 'https://jeanropke.github.io/GTAVIMap/',
    license: 'Data reuse permitted by the site terms',
    licenseUrl: 'https://jeanropke.github.io/GTAVIMap/',
    attribution:
      'Location data: GTAVIMap by jeanropke (https://jeanropke.github.io/GTAVIMap/). Terms: "You may reuse the data collected by GTAVIMap, subject to the rights of the game\'s owners."',
    base: 'https://jeanropke.github.io/GTAVIMap/',
  },
  openmap: {
    name: 'Open GTA 6 Map (fbritoferreira)',
    url: 'https://github.com/fbritoferreira/gta6',
    license: 'CC BY 4.0',
    licenseUrl: 'https://creativecommons.org/licenses/by/4.0/',
    attribution:
      'Map data from Open GTA 6 Map (fbritoferreira), CC BY 4.0 – https://github.com/fbritoferreira/gta6. Converted to game coordinates, categories merged, duplicates removed.',
    base: 'https://raw.githubusercontent.com/fbritoferreira/gta6/main/public/data/',
  },
  gta6help: {
    name: 'GTA6Help',
    url: 'https://gta6help.com/map/data/',
    license: 'CC BY 4.0 (own rows)',
    licenseUrl: 'https://creativecommons.org/licenses/by/4.0/',
    attribution: 'Map data: GTA6Help (https://gta6help.com/map/data/), CC BY 4.0. Only rows placed by GTA6Help itself are used.',
    base: 'https://gta6help.com/map/data/',
  },
  gta6maps: {
    name: 'GTA6Maps open dataset (duanhesen mirror)',
    url: 'https://github.com/duanhesen/gta6-leonida-map-data',
    license: 'CC BY 4.0',
    licenseUrl: 'https://creativecommons.org/licenses/by/4.0/',
    attribution:
      'GTA6Maps (https://gta6maps.io), "GTA 6 Leonida Map Marker & 100% Completion Dataset", https://gta6maps.io/gta-6/map-data, CC BY 4.0.',
    base: 'https://raw.githubusercontent.com/duanhesen/gta6-leonida-map-data/main/data/',
  },
  gtadb: {
    name: 'GTADB / Map GTA landmarks',
    url: 'https://map.gtadb.org',
    license: 'CC BY 4.0',
    licenseUrl: 'https://creativecommons.org/licenses/by/4.0/',
    attribution: 'GTA VI Landmarks Data (CC BY 4.0), gtadb.org and all contributors – https://github.com/rolux/gtadb.org',
    repo: 'https://github.com/rolux/gtadb.org',
  },
};

// ───────────────────────── category tables ─────────────────────────
// Target ids are the app's filter types (src/domain/poi.ts in the atlas patch).

/** GTAVIMap category key → [type, subcategory | null]. First matching rule wins; null type = skip. */
const GTAVIMAP_RULES = [
  [/^native_cards_/, 'card', '@name'],
  [/^native_cocaine_flamingos$/, 'flamingo'],
  [/^native_stunt_jumps$/, 'stunt'],
  [/^native_under_bridges$/, 'bridge'],
  [/^native_knife_flights$/, 'knife'],
  [/^native_base_jumps$/, 'basejump'],
  [/^challenge_(helipads|skyscrapers)$/, 'flyover', '@name'],
  [/^native_unique_weapons$/, 'weapon', 'Unique weapon'],
  [/^native_waink_/, 'waink', '@name'],
  [/^native_unique_playlists$/, 'playlist'],
  [/^native_underwater_discoveries$/, 'underwater'],
  [/^native_ahol_street_art$/, 'streetart', 'Ahol street art'],
  [/^native_1010_murals$/, 'streetart', '1010 murals'],
  [/^native_(style_magazines|tattoo_magazines|reading_collectibles)$/, 'magazine', '@name'],
  [/^native_luxury_watches$/, 'watch'],
  [/^native_(kenton_relics|kentons_treasures|doubloons)$/, 'treasure', '@name'],
  [/^native_messages_in_bottles$/, 'bottle'],
  [/^native_yellow_loot_boxes$/, 'loot', 'Yellow loot box'],
  [/^native_yellow_phone_boxes$/, 'loot', 'Yellow payphone'],
  [/^native_scoop_/, 'scoop', '@name'],
  [/^native_meteorites$/, 'meteorite'],
  [/^native_meditations$/, 'meditation'],
  [/^native_book_swaps$/, 'bookswap'],
  [/^kitty_litter_labs$/, 'kittylab'],
  [/^kirk_effigy$/, 'mission', "Kirk's effigies"],
  [/^native_wyman_cars$/, 'vehicle', "Wyman's cars"],
  [/^(randy|moses)_vehicles$/, 'vehicle', '@name'],
  [/^standout_vehicles$/, 'vehicle', 'Standout vehicle'],
  [/^native_vehicle_spawns$/, 'vehicle', 'Unique vehicle spawn'],
  [/^rental_vehicles$/, 'vehicle', 'Vehicle rental'],
  [/^native_vehicle_model_/, 'vehicle-spawn', '@name'],
  [/^native_keypad_safes$/, 'safe', 'Safe'],
  [/^keypad_doors$/, 'safe', 'Keypad door'],
  [/^random_encounter/, 'event', null],
  [/^(native_.*|easter_eggs_.*|firewatch_logbooks|grayson_ghost_cat)$/, null], // placeholder, refined below
];

/** Exact GTAVIMap keys that the generic rules above cannot classify. */
const GTAVIMAP_EXACT = {
  native_gun_stores: ['ammunation'],
  native_shops: ['store'],
  native_hair_beauty: ['barber'],
  native_tattoos: ['tattoo'],
  native_classified_sportswear: ['clothing', 'Sportswear'],
  native_classified_casual_street: ['clothing', 'Casual & streetwear'],
  native_classified_footwear: ['clothing', 'Footwear'],
  native_classified_souvenir_swimwear: ['clothing', 'Souvenirs & swimwear'],
  native_region_souvenir_swimwear: ['clothing', 'Souvenirs & swimwear'],
  native_region_thrift: ['clothing', 'Thrift'],
  native_region_formal: ['clothing', 'Formal wear'],
  native_region_electronics: ['store', 'Electronics'],
  train_stations: ['transit', 'Train station'],
  ferry_terminals: ['marina', 'Ferry terminal'],
  native_world_bus_stops: ['transit', 'Bus stop'],
  purchasable_garages: ['garage', 'Purchasable garage'],
  garages: ['garage'],
  contacts: ['mission', 'Contact'],
  randy_dropoff: ['mission', 'Drop-off'],
  moses_dropoff: ['mission', 'Drop-off'],
  dunk_dropoff: ['mission', 'Drop-off'],
  yasmani_dropoff: ['mission', 'Drop-off'],
  tyrone_dropoff: ['mission', 'Drop-off'],
  brian_dropoff: ['mission', 'Drop-off'],
  donnie_dropoff: ['mission', 'Drop-off'],
  gas_stations: ['gas'],
  native_world_fuel_pumps: [null], // single pumps of the gas stations above: detail, not a place
  native_mod_shops: ['modshop'],
  native_pay_n_spray: ['paynspray'],
  native_region_gyms: ['leisure', 'Gym'],
  native_region_bars: ['bar'],
  native_region_clubs: ['bar', 'Club'],
  native_region_street_food: ['food', 'Food truck'],
  native_region_food_kiosks: ['food', 'Food kiosk'],
  native_region_fast_food: ['food', 'Fast food'],
  native_region_cafes_takeout: ['food', 'Cafe & takeout'],
  native_region_juice_bars: ['food', 'Juice bar'],
  native_region_banks: ['bank'],
  big_banks: ['bank', 'Big bank'],
  native_region_liquor_stores: ['liquor'],
  native_region_car_washes: ['carwash'],
  native_region_shooting_ranges: ['range'],
  native_region_pawn_shops: ['pawn'],
  native_region_payday_loans: ['loans'],
  native_region_convenience_stores: ['convenience'],
  native_region_electric_chargers: ['charger'],
  native_low_end_jewelry_stores: ['jewels', 'Low-end'],
  native_high_end_jewelry_stores: ['jewels', 'High-end'],
  native_jewelry_stores_unclassified: ['jewels'],
  native_world_atms: ['atm', 'ATM'],
  atm_towables: ['atm', 'Towable ATM'],
  native_world_basketball_hoops: ['hoop'],
  native_world_pool_tables: ['arcade', 'Pool table'],
  native_world_arcade_machines: ['arcade', 'Arcade machine'],
  native_minigolf_venues: ['arcade', 'Mini golf'],
  native_golf_courses: ['leisure', 'Golf'],
  native_fishing_hotspots: ['fishing'],
  criminals: ['gang', 'Criminals'],
  additional_illegal_operations: ['gang', 'Illegal operation'],
  racing_challenges: ['race', 'Racing challenge'],
  racing_introductions: ['race', 'Racing introduction'],
  animal_crackers: ['race', 'Animal Crackers'],
  hit_n_run_vc: ['race', "Hit 'n' Run VC"],
  top_fun_drones: ['race', 'Drone race'],
};
const GTAVIMAP_PREFIX = [
  [/^native_operation_/, 'gang', '@name'],
  [/^native_racing_venue_/, 'race', '@name'],
  [/^(native_vice_city_portal|native_ufo_abduction|easter_eggs_|native_presidential_bunkers|native_crab_research_station|native_skunk_ape_mystery|native_moreau_mysteries|firewatch_logbooks|grayson_ghost_cat)/, 'easter-egg', '@name'],
];

/** Open GTA 6 Map: `kind` → type, with `type` label overrides. */
const OPENMAP_KIND = {
  event: 'event', loot: 'loot', card: 'card', scoop: 'scoop', package: 'package', weapon: 'weapon',
  safe: 'safe', meteorite: 'meteorite', easteregg: 'easter-egg', bridge: 'bridge', magazine: 'magazine',
  flamingo: 'flamingo', stunt: 'stunt', waink: 'waink', towatm: 'atm', streetart: 'streetart',
  hoop: 'hoop', hunting: 'animal', doubloon: 'treasure', building: 'sight', clothing: 'clothing-pickup',
  basejump: 'basejump', race: 'race', arcade: 'arcade', treasure: 'treasure', watch: 'watch',
  gang: 'gang', drone: 'race', knife: 'knife', fishing: 'fishing', smash: 'jewels', underwater: 'underwater',
  bank: 'bank', kittylab: 'kittylab', range: 'range', bret: 'animal', meditation: 'meditation',
  bookswap: 'bookswap', payday: 'loans', playlist: 'playlist', bottle: 'bottle', mural: 'streetart',
  vehicle: 'vehicle',
};
const OPENMAP_TYPE = {
  'Clothes shop': 'clothing', 'Shoe shop': 'clothing', 'Hair salon': 'barber', 'Tattoo parlour': 'tattoo',
  Electronics: 'store', 'Phone Store': 'store', 'Ammu-Nation': 'ammunation', 'Mod shop': 'modshop',
  "Pay 'n' Spray": 'paynspray', 'Car wash': 'carwash', 'Gas station': 'gas', 'Liquor store': 'liquor',
  'Convenience store': 'convenience', ATM: 'atm', 'EV charger': 'charger', 'Vehicle rental': 'vehicle',
  Bar: 'bar', Nightclub: 'bar', 'Cafe Takeout': 'food', 'Café and takeout': 'food', 'Food and drink': 'food',
  'Street food': 'food', 'Bus stop': 'transit', Station: 'transit', Ferry: 'marina', Helipad: 'helipad',
  Airport: 'airport', Marina: 'marina', 'Parking Garage': 'garage', Garage: 'garage', Safehouse: 'safehouse',
  'Police station': 'police', 'Fire station': 'police', Hospital: 'hospital', Fence: 'pawn', Gym: 'leisure',
  Golf: 'leisure', Cinema: 'leisure', 'Animal Spawn': 'animal', 'Armor Spawn': 'weapon',
  'Car Dealership': 'vehicle', 'Car Meet': 'race', 'Clothing Souvenir': 'clothing', 'Clothing Sportswear': 'clothing',
  Shipwreck: 'underwater', 'Side Mission': 'mission', 'Vice City Portal': 'easter-egg', 'Waink Noflusher': 'waink',
  'Wyman Car': 'vehicle',
};
/** Types whose label is the same for every marker add nothing as a subcategory. */
const OPENMAP_NO_SUB = new Set([
  'Random event', 'Scoop Container', 'Hidden package', 'Safe', 'Meteorite', 'Easter Egg', 'Under the bridge',
  'Cocaine Flamingo', 'Stunt jump', 'Basketball hoop', 'Meditation spot', 'Underwater discovery', 'Bank',
  'Kitty Litter Lab', 'Knife flight', 'Payday loan', 'Unique playlist', 'Message in a bottle', 'Book swap',
  'Luxury Watch', 'Fishing spot', 'Shooting range', 'Ammu-Nation', 'Gas station', 'Mod shop', "Pay 'n' Spray",
  'Car wash', 'Liquor store', 'Convenience store', 'Bar', 'Marina', 'Airport', 'Helipad', 'EV charger', 'Safehouse',
]);

const GTA6HELP_CATEGORY = {
  'casual-street': ['clothing', 'Casual & streetwear'], sportswear: ['clothing', 'Sportswear'],
  formal: ['clothing', 'Formal wear'], 'souvenir-swimwear': ['clothing', 'Souvenirs & swimwear'],
  thrift: ['clothing', 'Thrift'], footwear: ['clothing', 'Footwear'], 'car-meets': ['race', 'Car meet'],
  'unique-weapons': ['weapon', 'Unique weapon'], 'rare-animals': ['animal', 'Rare animal'],
  'standout-vehicles': ['vehicle', 'Standout vehicle'],
};

/** GTADB tag → type, mirrored from the app (only used to find duplicates of catalogue places). */
const GTADB_TAGS = {
  '#bank': 'bank', '#loans': 'loans', '#jewels': 'jewels', '#pawn': 'pawn', '#convenience': 'convenience',
  '#guns': 'ammunation', '#gunrange': 'ammunation', '#modshop': 'modshop', '#paynspray': 'paynspray',
  "#pay'n'spray": 'paynspray', '#garage': 'garage', '#carwash': 'carwash', '#safehouse': 'safehouse',
  '#gas': 'gas', '#police': 'police', '#hospital': 'hospital', hotel: 'hotel', '#food': 'food', food: 'food',
  restaurant: 'food', '#fastfood': 'food', '#streetfood': 'food', '#deli': 'food', '#bar': 'bar',
  '#nightclub': 'bar', '#liquor': 'liquor', '#clothes': 'clothing', clothes: 'clothing', '#shoes': 'clothing',
  '#casual': 'clothing', '#formal': 'clothing', '#sportswear': 'clothing', '#thrift': 'clothing',
  '#hair': 'barber', '#tattoos': 'tattoo', '#electronics': 'store', '#supermarket': 'store',
  '#airport': 'airport', '#marina': 'marina', '#bus': 'transit', '#train': 'transit', '#metro': 'transit',
  '#gym': 'leisure', '#golf': 'leisure',
};

/** Places that also exist in the GTADB catalogue: an open marker this close to one is a duplicate. */
const CATALOGUE_TYPES = new Set([...Object.values(GTADB_TAGS), 'safe']);
/** Max distance in game metres for "same thing" per type (default 25 m). */
const MATCH_RADIUS = {
  // Complete sets from the game files: a community pin up to this far away is the same item
  // (jump ramp vs. landing, either end of a bridge, the building vs. the spot inside it).
  stunt: 90, bridge: 90, knife: 80, kittylab: 80, meteorite: 60, underwater: 60, meditation: 150,
  flamingo: 45, treasure: 45, watch: 40, hoop: 35, fishing: 120,
  event: 40, vehicle: 30, animal: 60, 'easter-egg': 60, safe: 40,
  // Dense objects: only near-identical positions are the same thing.
  'vehicle-spawn': 4, loot: 12, scoop: 15, atm: 12, card: 15,
};
const CATALOGUE_RADIUS = 45;
/** Below this a catalogue place of the same type is the same place whatever it is called. */
const CATALOGUE_NEAR = 15;
/** Complete sets taken from the game files: GTAVIMap is authoritative, community pins attach to it. */
const COMPLETE_SETS = new Set(['stunt', 'bridge', 'knife', 'kittylab', 'meteorite', 'underwater', 'meditation', 'flamingo', 'treasure', 'watch', 'hoop']);
/** Categories whose markers are individually named things; there the names must agree too. */
const NAMED = new Set(['event', 'weapon', 'vehicle', 'magazine', 'card', 'arcade', 'race', 'easter-egg', 'animal']);
/** Two differently named things this close are still treated as one spot. */
const SAME_SPOT = 3;
const BOUNDS = { west: -16000, east: 4000, south: -8000, north: 12000 };

// ───────────────────────── helpers ─────────────────────────

async function fetchText(url, snapshotName) {
  const file = path.join(SNAP, snapshotName);
  if (OFFLINE) {
    if (!existsSync(file)) throw new Error(`Snapshot missing for offline run: ${snapshotName}`);
    return readFile(file, 'utf8');
  }
  let lastError;
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const response = await fetch(url, { headers: { 'user-agent': 'leonida-map-open-data-sync' } });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const text = await response.text();
      await mkdir(path.dirname(file), { recursive: true });
      await writeFile(file, text);
      return text;
    } catch (error) {
      lastError = error;
      await new Promise((resolve) => setTimeout(resolve, 800 * (attempt + 1)));
    }
  }
  if (existsSync(file)) {
    console.warn(`! ${url}: ${lastError?.message}; using the stored snapshot`);
    return readFile(file, 'utf8');
  }
  throw new Error(`Could not fetch ${url}: ${lastError?.message}`);
}
const fetchJson = async (url, name) => JSON.parse(await fetchText(url, name));

const norm = (text) =>
  String(text ?? '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/['’`]/g, '')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
const round = (value) => Math.round(value * 10) / 10;
const clean = (text, max) => String(text ?? '').replace(/\s+/g, ' ').trim().slice(0, max);
const inBounds = (x, y) => x >= BOUNDS.west && x <= BOUNDS.east && y >= BOUNDS.south && y <= BOUNDS.north;

/**
 * One marker in the unified schema.
 *   stableKey   `${source}:${id}` of the record it was first seen in; the app keys "found" on it
 *   aliases     stable keys of merged duplicates from other sources
 *   sources     every source that lists this marker (verifiedCount = sources.length)
 *   category    app filter type; subcategory free text (card set, vehicle model, shop kind …)
 *   x / y       game metres, GTADB frame (x east, y north)
 */
function record(source, id, category, subcategory, title, description, x, y, extra = {}) {
  return {
    stableKey: `${source}:${id}`,
    // Keys of the same marker in other sources; a tick stored under any of them still counts.
    aliases: [],
    sources: [source],
    category,
    subcategory: subcategory ? clean(subcategory, 80) : '',
    subcategoryDe: extra.subcategoryDe ? clean(extra.subcategoryDe, 80) : '',
    title: clean(title, 160),
    titleDe: extra.titleDe ? clean(extra.titleDe, 160) : '',
    description: clean(description, 900),
    descriptionDe: extra.descriptionDe ? clean(extra.descriptionDe, 900) : '',
    x: round(x),
    y: round(y),
  };
}

// ───────────────────────── readers ─────────────────────────

function gtavimapTarget(key, name) {
  const resolve = (type, sub) => [type, sub === '@name' ? name : (sub ?? null)];
  if (key in GTAVIMAP_EXACT) return resolve(GTAVIMAP_EXACT[key][0], GTAVIMAP_EXACT[key][1]);
  for (const [pattern, type, sub] of GTAVIMAP_PREFIX) if (pattern.test(key)) return resolve(type, sub);
  for (const [pattern, type, sub] of GTAVIMAP_RULES) if (pattern.test(key)) return type ? resolve(type, sub) : undefined;
  return undefined;
}

async function readGtavimap(unmapped) {
  const src = SOURCES.gtavimap;
  const manifest = await fetchJson(`${src.base}data/datasets.json`, 'gtavimap/datasets.json');
  const [en, de] = await Promise.all([
    fetchJson(`${src.base}locales/en.json`, 'gtavimap/locale-en.json'),
    fetchJson(`${src.base}locales/de.json`, 'gtavimap/locale-de.json'),
  ]);
  const name = (locale, key) => locale[`base.${key}.name`] ?? '';
  const desc = (locale, key) => locale[`base.${key}.desc`] ?? '';
  const out = [];
  let raw = 0;
  for (const dataset of manifest.datasets) {
    let categories;
    try {
      categories = await fetchJson(`${src.base}${dataset.path}`, `gtavimap/${dataset.id}.json`);
    } catch (error) {
      if (dataset.optional) continue;
      throw error;
    }
    if (!Array.isArray(categories)) continue;
    for (const category of categories) {
      const markers = Array.isArray(category.markers) ? category.markers : [];
      raw += markers.length;
      const categoryEn = name(en, category.key);
      const categoryDe = name(de, category.key);
      const target = gtavimapTarget(category.key, categoryEn || category.key);
      if (target === undefined) {
        unmapped.set(`gtavimap:${category.key}`, (unmapped.get(`gtavimap:${category.key}`) ?? 0) + markers.length);
        continue;
      }
      const [type, sub] = target;
      if (!type) continue;
      const subDe = sub && sub === categoryEn ? categoryDe : '';
      for (const marker of markers) {
        if (!Number.isFinite(marker.x) || !Number.isFinite(marker.y) || !inBounds(marker.x, marker.y)) continue;
        const ownEn = name(en, marker.key);
        const ownDe = name(de, marker.key);
        const challenge = (marker.checklist ?? [])
          .flatMap((list) => list.items ?? [])
          .map((item) => ({ en: item.label ?? '', de: de[item.labelI18nKey] ?? '' }));
        out.push(
          record(
            'gtavimap',
            marker.key,
            type,
            sub,
            ownEn || categoryEn || category.key,
            [desc(en, marker.key) || desc(en, category.key), ...challenge.map((c) => c.en)].filter(Boolean).join(' · '),
            marker.x,
            marker.y,
            {
              subcategoryDe: subDe,
              titleDe: ownDe || categoryDe,
              descriptionDe: [desc(de, marker.key) || desc(de, category.key), ...challenge.map((c) => c.de)]
                .filter(Boolean)
                .join(' · '),
            },
          ),
        );
      }
    }
  }
  return { records: out, raw, updated: manifest.version ?? '' };
}

async function readOpenmap(unmapped) {
  const src = SOURCES.openmap;
  const [locations, de] = await Promise.all([
    fetchJson(`${src.base}locations.json`, 'openmap/locations.json'),
    fetchJson(`${src.base}l10n-de.json`, 'openmap/l10n-de.json').catch(() => ({})),
  ]);
  const out = [];
  for (const item of locations) {
    const type = OPENMAP_TYPE[item.type] ?? OPENMAP_KIND[item.kind];
    if (!type) {
      const key = `openmap:${item.kind}/${item.type}`;
      unmapped.set(key, (unmapped.get(key) ?? 0) + 1);
      continue;
    }
    // Map units (1024 square, y down) → game metres; formula from the project's README.
    const x = item.x * 32 - 16384;
    const y = 16384 - item.y * 32;
    if (!inBounds(x, y)) continue;
    const sub = OPENMAP_NO_SUB.has(item.type) ? '' : String(item.type).replace(/ card$/i, '');
    out.push(
      record('openmap', item.id, type, sub, item.name, item.description, x, y, {
        subcategoryDe: sub ? (de.types?.[item.type] ?? '').replace(/-Karte$/i, '') : '',
        titleDe: de.names?.[item.name] ?? '',
        descriptionDe: de.items?.[item.id]?.d ?? '',
      }),
    );
  }
  return { records: out, raw: locations.length };
}

async function readGta6help(unmapped) {
  const src = SOURCES.gta6help;
  const index = await fetchJson(`${src.base}categories.json`, 'gta6help/categories.json');
  const out = [];
  let raw = 0;
  for (const category of index.items) {
    // Only rows GTA6Help placed itself are CC BY; the rest is re-published from the sources above.
    if (category.source !== 'gta6help') continue;
    const target = GTA6HELP_CATEGORY[category.slug];
    const data = await fetchJson(`${src.base}${category.slug}.json`, `gta6help/${category.slug}.json`);
    for (const item of data.items ?? []) {
      if (item.source !== 'gta6help') continue;
      raw++;
      if (!target) {
        unmapped.set(`gta6help:${category.slug}`, (unmapped.get(`gta6help:${category.slug}`) ?? 0) + 1);
        continue;
      }
      if (!Number.isFinite(item.x) || !Number.isFinite(item.y) || !inBounds(item.x, item.y)) continue;
      out.push(
        record('gta6help', String(item.key).replace(/[^a-zA-Z0-9]+/g, '-').replace(/^-|-$/g, ''), target[0], target[1],
          item.name, [item.note, item.near].filter(Boolean).join(' · '), item.x, item.y),
      );
    }
  }
  return { records: out, raw, updated: index.updated };
}

async function readGtadb() {
  const src = SOURCES.gtadb;
  let revision = 'main';
  if (!OFFLINE) {
    try {
      revision = execFileSync('git', ['ls-remote', src.repo, 'HEAD'], { encoding: 'utf8' }).split(/\s+/)[0] || 'main';
    } catch {
      console.warn('! could not resolve the GTADB HEAD revision; using the stored one');
    }
  }
  const metaFile = path.join(ROOT, 'data', 'gtadb.json');
  const previous = existsSync(metaFile) ? JSON.parse(await readFile(metaFile, 'utf8')) : null;
  if (revision === 'main' && previous) revision = previous.revision;
  const text = await fetchText(
    `https://raw.githubusercontent.com/rolux/gtadb.org/${revision}/map/data/6/landmarks.json`,
    'gtadb/landmarks.json',
  );
  const landmarks = JSON.parse(text);
  const places = [];
  for (const [id, tuple] of Object.entries(landmarks)) {
    const position = tuple[1];
    if (!Array.isArray(position) || position.length !== 2) continue;
    const types = new Set((tuple[6] ?? []).map((tag) => GTADB_TAGS[tag]).filter(Boolean));
    places.push({ id, title: String(tuple[0] ?? ''), x: position[0], y: position[1], types });
  }
  const meta = {
    revision,
    sha256: createHash('sha256').update(text).digest('hex'),
    records: Object.keys(landmarks).length,
    positioned: places.length,
  };
  return { places, meta };
}

/** GTA6SafeCode ships with the atlas (codes included); open safes next to one are duplicates. */
async function readSafeCodes() {
  const commit = (await readFile(path.join(ROOT, 'atlas-commit.txt'), 'utf8')).trim();
  const data = await fetchJson(
    `https://raw.githubusercontent.com/navanem/gta6-leonida-atlas/${commit}/public/assets/street-leonida/maps/safes-bd1ba66.json`,
    'gta6safecode/safes.json',
  );
  return (data.safes ?? [])
    .filter((safe) => safe.inGameCoordinates && Number.isFinite(safe.inGameCoordinates.x))
    .map((safe) => ({ id: `safe:${safe.slug}`, title: safe.name, x: safe.inGameCoordinates.x, y: safe.inGameCoordinates.y, types: new Set(['safe']) }));
}

/**
 * One spelling per subcategory inside a category: "Unique weapon" / "Unique Weapon", and card
 * sets named slightly differently by each source ("Legends Of Ratface" / "The Legends of Ratface").
 */
function unifySubcategories(markers) {
  const byCategory = new Map();
  for (const item of markers) {
    if (!item.subcategory) continue;
    const names = byCategory.get(item.category) ?? new Map();
    const key = norm(item.subcategory);
    const entry = names.get(key) ?? { key, spellings: new Map(), de: '', count: 0, primary: 0 };
    entry.spellings.set(item.subcategory, (entry.spellings.get(item.subcategory) ?? 0) + 1);
    entry.de ||= item.subcategoryDe;
    entry.count++;
    if (item.sources[0] === 'gtavimap') entry.primary++;
    names.set(key, entry);
    byCategory.set(item.category, names);
  }
  const rename = new Map();
  for (const [category, names] of byCategory) {
    const entries = [...names.values()];
    for (const entry of entries) {
      let target = entry;
      if (category === 'card' && !entry.primary) {
        // Token containment against the names used by the game-file source.
        const tokens = new Set(entry.key.replace(/\b(the|card|cards)\b/g, ' ').split(' ').filter(Boolean));
        const candidate = entries
          .filter((other) => other.primary)
          .map((other) => {
            const otherTokens = other.key.replace(/\b(the|card|cards)\b/g, ' ').split(' ').filter(Boolean);
            const shared = otherTokens.filter((token) => tokens.has(token)).length;
            return { other, score: shared / Math.min(otherTokens.length, tokens.size) };
          })
          .sort((a, b) => b.score - a.score)[0];
        if (candidate && candidate.score >= 0.99) target = candidate.other;
      }
      const spelling = [...target.spellings.entries()].sort((a, b) => b[1] - a[1])[0][0];
      rename.set(`${category}|${entry.key}`, { name: spelling, de: target.de });
    }
  }
  for (const item of markers) {
    if (!item.subcategory) continue;
    const next = rename.get(`${item.category}|${norm(item.subcategory)}`);
    if (!next) continue;
    item.subcategory = next.name;
    item.subcategoryDe = next.de || item.subcategoryDe;
  }
}

async function readGta6maps() {
  const src = SOURCES.gta6maps;
  const [markers, thresholds] = await Promise.all([
    fetchJson(`${src.base}gta-6-markers.json`, 'gta6maps/gta-6-markers.json'),
    fetchJson(`${src.base}completion-100-thresholds.json`, 'gta6maps/completion-100-thresholds.json'),
  ]);
  await fetchText(`${src.base}leonida-counties-summary.csv`, 'gta6maps/leonida-counties-summary.csv');
  return { markers: markers.markers ?? [], thresholds, updated: markers.updated };
}

// ───────────────────────── merge ─────────────────────────

class Grid {
  constructor(cell) {
    this.cell = cell;
    this.map = new Map();
  }
  key(x, y) {
    return `${Math.floor(x / this.cell)}:${Math.floor(y / this.cell)}`;
  }
  add(item) {
    const key = this.key(item.x, item.y);
    const bucket = this.map.get(key);
    if (bucket) bucket.push(item);
    else this.map.set(key, [item]);
  }
  /** Nearest item within `radius` that passes `accept`. */
  nearest(x, y, radius, accept) {
    const span = Math.ceil(radius / this.cell);
    const cx = Math.floor(x / this.cell);
    const cy = Math.floor(y / this.cell);
    let best = null;
    let bestDistance = radius;
    for (let dx = -span; dx <= span; dx++)
      for (let dy = -span; dy <= span; dy++)
        for (const item of this.map.get(`${cx + dx}:${cy + dy}`) ?? []) {
          const distance = Math.hypot(item.x - x, item.y - y);
          if (distance <= bestDistance && accept(item)) {
            best = item;
            bestDistance = distance;
          }
        }
    return best;
  }
}

/** Keep the richer text of two records for the same marker and remember both sources. */
const TITLE_STOP = new Set(['the', 'and', 'of', 'for', 'with', 'from', 'request', 'location', 'spot', 'point']);
const titleTokens = (text) => new Set(norm(text).split(' ').filter((word) => word.length >= 3 && !/^\d+$/.test(word) && !TITLE_STOP.has(word)));
const isGeneric = (record) => !record.title || norm(record.title) === norm(record.subcategory) || norm(record.title) === norm(record.category) || /^(stunt jump|safe|random event|atm|bus stop)s?$/i.test(record.title);
/**
 * Proximity alone merged different things ("Skunk Ape Traces" into "Tree man", two different
 * cars parked side by side). When both records carry a real name, the names must overlap.
 */
function namesAgree(a, b) {
  if (isGeneric(a) || isGeneric(b)) return true;
  const left = titleTokens(a.title);
  const right = titleTokens(b.title);
  if (!left.size || !right.size) return true;
  for (const word of left) if (right.has(word)) return true;
  return false;
}

function mergeInto(target, other) {
  for (const source of other.sources) if (!target.sources.includes(source)) target.sources.push(source);
  if (other.stableKey !== target.stableKey && !target.aliases.includes(other.stableKey) && target.aliases.length < 4)
    target.aliases.push(other.stableKey);
  const generic = (record) => !record.title || norm(record.title) === norm(record.subcategory) || /^(stunt jump|safe|random event)s?$/i.test(record.title);
  if (generic(target) && !generic(other)) {
    target.title = other.title;
    target.titleDe = other.titleDe;
  } else if (!target.titleDe && norm(target.title) === norm(other.title)) target.titleDe = other.titleDe;
  if (other.description.length > target.description.length) {
    target.description = other.description;
    target.descriptionDe = other.descriptionDe;
  } else if (!target.descriptionDe && other.descriptionDe && target.description === other.description)
    target.descriptionDe = other.descriptionDe;
  if (!target.subcategory && other.subcategory) {
    target.subcategory = other.subcategory;
    target.subcategoryDe = other.subcategoryDe;
  }
}

function merge(batches, gtadb, stats) {
  const merged = [];
  const grid = new Grid(64);
  const catalogue = new Grid(64);
  for (const place of gtadb.places) catalogue.add(place);
  for (const { source, records } of batches) {
    const seenKeys = new Set();
    let added = 0;
    let duplicates = 0;
    let catalogueDuplicates = 0;
    for (const item of records) {
      if (seenKeys.has(item.stableKey)) continue;
      seenKeys.add(item.stableKey);
      const radius = MATCH_RADIUS[item.category] ?? 25;
      // 1. Same type close by in an earlier source (or the same source listing a spot twice).
      const twin = grid.nearest(item.x, item.y, radius, (other) => {
        if (other.category !== item.category) return false;
        const distance = Math.hypot(other.x - item.x, other.y - item.y);
        if (other.sources.includes(source)) {
          // A complete set from the game files already lists every item: a further community
          // pin beside one of them is a second pin for it, not a new item.
          if (COMPLETE_SETS.has(item.category) && other.sources[0] === 'gtavimap' && source !== 'gtavimap') return true;
          // Otherwise only exact repeats are duplicates (two cards can share a table).
          return distance < 1.5 && norm(other.title) === norm(item.title);
        }
        if (NAMED.has(item.category) && distance > SAME_SPOT && !namesAgree(other, item)) return false;
        // Card sets and vehicle models must agree when both sides name them.
        if (item.category === 'vehicle-spawn') return norm(other.subcategory) === norm(item.subcategory);
        return true;
      });
      if (twin) {
        mergeInto(twin, item);
        duplicates++;
        continue;
      }
      // 2. Shops and services the GTADB catalogue already shows under the same filter.
      if (
        CATALOGUE_TYPES.has(item.category) &&
        catalogue.nearest(
          item.x,
          item.y,
          CATALOGUE_RADIUS,
          (place) =>
            place.types.has(item.category) &&
            (Math.hypot(place.x - item.x, place.y - item.y) <= CATALOGUE_NEAR || namesAgree(place, item)),
        )
      ) {
        catalogueDuplicates++;
        continue;
      }
      merged.push(item);
      grid.add(item);
      added++;
    }
    stats.push({ source, records: records.length, added, duplicates, catalogueDuplicates });
  }
  return merged;
}

/** Sanity check of a source's coordinate conversion against GTADB reference points. */
function referenceCheck(label, points, gtadb) {
  const byId = new Map(gtadb.places.map((place) => [place.id, place]));
  const errors = [];
  for (const point of points) {
    const reference = byId.get(point.id);
    if (reference) errors.push(Math.hypot(reference.x - point.x, reference.y - point.y));
  }
  errors.sort((a, b) => a - b);
  const median = errors.length ? errors[Math.floor(errors.length / 2)] : NaN;
  const p90 = errors.length ? errors[Math.floor(errors.length * 0.9)] : NaN;
  return { label, matched: errors.length, median, p90 };
}

// ───────────────────────── main ─────────────────────────

const unmapped = new Map();
console.log(OFFLINE ? 'Rebuilding from snapshots…' : 'Fetching open-data sources…');
const gtadb = await readGtadb();
const gtavimap = await readGtavimap(unmapped);
const openmap = await readOpenmap(unmapped);
const gta6help = await readGta6help(unmapped);
const gta6maps = await readGta6maps();
const safeCodes = await readSafeCodes();
// Treated like catalogue places: an open safe marker beside a coded safe is the same safe.
gtadb.places.push(...safeCodes);

// Coordinate verification: Open GTA 6 Map's places.json carries GTADB ids.
const openmapPlaces = await fetchJson(`${SOURCES.openmap.base}places.json`, 'openmap/places.json');
const checks = [
  referenceCheck(
    'Open GTA 6 Map (map units → game metres)',
    openmapPlaces.filter((place) => /^L\d+$/.test(place.id)).map((place) => ({ id: place.id, x: place.x * 32 - 16384, y: 16384 - place.y * 32 })),
    gtadb,
  ),
];

const stats = [];
const merged = merge(
  [
    { source: 'gtavimap', records: gtavimap.records },
    { source: 'openmap', records: openmap.records },
    { source: 'gta6help', records: gta6help.records },
  ],
  gtadb,
  stats,
);

// GTA6Maps: schematic 0–1 positions whose ids are GTADB ids ("lm-l2872" → L2872).
const gtadbIds = new Set(gtadb.places.filter((place) => /^L\d+$/.test(place.id)).map((place) => place.id));
const gta6mapsKnown = gta6maps.markers.filter((marker) => gtadbIds.has(String(marker.id).replace(/^lm-l/i, 'L'))).length;
stats.push({
  source: 'gta6maps',
  records: gta6maps.markers.length,
  added: 0,
  duplicates: gta6mapsKnown,
  catalogueDuplicates: 0,
  note: `${gta6maps.markers.length - gta6mapsKnown} ids are not GTADB landmarks; positions are schematic (0–1), so none are placed`,
});

unifySubcategories(merged);
merged.sort((a, b) => (a.category < b.category ? -1 : a.category > b.category ? 1 : a.stableKey < b.stableKey ? -1 : 1));
const sourceIds = Object.keys(SOURCES);
const counts = {};
for (const item of merged) counts[item.category] = (counts[item.category] ?? 0) + 1;

const goals = {};
for (const row of gta6maps.thresholds.thresholds ?? []) goals[row.category] = { required: row.required_for_100, total: row.total_in_game };

const today = new Date().toISOString().slice(0, 10);
const output = {
  format: 'leonida-open-markers',
  version: 1,
  generatedAt: today,
  coordinates: 'Game metres in the GTADB frame: x east, y north.',
  sources: sourceIds.map((id) => ({
    id,
    name: SOURCES[id].name,
    url: SOURCES[id].url,
    license: SOURCES[id].license,
    licenseUrl: SOURCES[id].licenseUrl,
    attribution: SOURCES[id].attribution,
    markers: id === 'gtadb' ? gtadb.meta.records : merged.filter((item) => item.sources.includes(id)).length,
  })),
  goals,
  // Compact rows keep the bundled file small: see `fields`.
  fields: ['stableKey', 'sources', 'category', 'subcategory', 'subcategoryDe', 'title', 'titleDe', 'description', 'descriptionDe', 'x', 'y', 'aliases'],
  markers: merged.map((item) => [
    item.stableKey,
    item.sources.map((id) => sourceIds.indexOf(id)),
    item.category,
    item.subcategory,
    item.subcategoryDe === item.subcategory ? '' : item.subcategoryDe,
    item.title,
    item.titleDe === item.title ? '' : item.titleDe,
    item.description,
    item.descriptionDe === item.description ? '' : item.descriptionDe,
    item.x,
    item.y,
    item.aliases,
  ]),
};
await mkdir(path.join(ROOT, 'data'), { recursive: true });
// Keep the previous date when nothing changed, so a re-run without new data is a no-op for git.
const outputFile = path.join(ROOT, 'data', 'open-markers.json');
if (existsSync(outputFile)) {
  const previous = JSON.parse(await readFile(outputFile, 'utf8'));
  if (JSON.stringify(previous.markers) === JSON.stringify(output.markers) && JSON.stringify(previous.sources) === JSON.stringify(output.sources))
    output.generatedAt = previous.generatedAt;
}
await writeFile(outputFile, JSON.stringify(output));
await writeFile(path.join(ROOT, 'data', 'gtadb.json'), `${JSON.stringify(gtadb.meta, null, 2)}\n`);

const report = [
  `# Open-data sync report (${output.generatedAt})`,
  '',
  `Merged markers: **${merged.length}** (plus ${gtadb.meta.records} GTADB catalogue places, revision \`${gtadb.meta.revision.slice(0, 7)}\`).`,
  '',
  '## Sources',
  '',
  '| Source | Licence | Records read | New markers | Merged as duplicates | Already in GTADB |',
  '|---|---|---:|---:|---:|---:|',
  ...stats.map(
    (row) =>
      `| ${SOURCES[row.source].name} | ${SOURCES[row.source].license} | ${row.records} | ${row.added} | ${row.duplicates} | ${row.catalogueDuplicates} |${row.note ? ` ${row.note}` : ''}`,
  ),
  '',
  '## Coordinate checks against GTADB reference points',
  '',
  ...checks.map((check) => `- ${check.label}: ${check.matched} shared ids, median error ${check.median.toFixed(1)} m, 90 % within ${check.p90.toFixed(1)} m`),
  '',
  '## Markers per category',
  '',
  '| Category | Markers |',
  '|---|---:|',
  ...Object.entries(counts).sort((a, b) => b[1] - a[1]).map(([category, count]) => `| ${category} | ${count} |`),
  '',
  unmapped.size ? '## Source categories without a mapping (skipped)\n' : '',
  ...[...unmapped.entries()].map(([key, count]) => `- ${key}: ${count}`),
  '',
].join('\n');
await writeFile(path.join(ROOT, 'data', 'open-data-report.md'), report);

console.log(`GTADB ${gtadb.meta.records} places @ ${gtadb.meta.revision.slice(0, 7)}`);
for (const row of stats)
  console.log(`${row.source.padEnd(9)} read ${String(row.records).padStart(6)}  new ${String(row.added).padStart(6)}  merged ${String(row.duplicates).padStart(5)}  in GTADB ${String(row.catalogueDuplicates).padStart(4)}`);
for (const check of checks) console.log(`check: ${check.label}: n=${check.matched} median ${check.median.toFixed(1)} m, p90 ${check.p90.toFixed(1)} m`);
console.log(`→ data/open-markers.json: ${merged.length} markers in ${Object.keys(counts).length} categories`);
if (unmapped.size) console.log(`unmapped source categories: ${[...unmapped.entries()].map(([k, n]) => `${k} (${n})`).join(', ')}`);
