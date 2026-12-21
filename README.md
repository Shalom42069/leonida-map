# Leonida A

Offline map of the GTA VI game world for Android, written in Rust only: no Java, no Kotlin,
no WebView, no Gradle. Android's built-in `NativeActivity` loads `libleonida.so`; the UI is
[egui](https://github.com/emilk/egui) on wgpu.

- 5,700 places and 114 safe codes, searchable, filterable by type, with favourites
- own markers (long press) with a found flag and progress per type, shareable as JSON
- German and English

## Layout

| Path | What |
| --- | --- |
| `src/data.rs` | place types, loading the two JSON files, search |
| `src/map.rs` | view transform, tile pyramid, clustering |
| `src/store.rs` | what the user owns: markers, favourites, settings |
| `src/app.rs` | the screen |
| `src/platform.rs` | the few Android calls (assets, intents, clipboard) via JNI |
| `prep/` | cuts the basemap into tiles: `cargo run --release -p prep -- <atlas checkout> assets` |
| `android/` | manifest, icon, `build.sh` (aapt2 + zipalign + apksigner), emulator smoke test |

`cargo test` runs the logic tests and drives the real UI headlessly (needs the assets and a
Vulkan adapter such as lavapipe); screenshots land in `target/shots/`.

## Known limits

- `NativeActivity` only delivers key events, so the on-screen keyboard types ASCII; umlauts
  and swipe typing need `GameActivity`, which would bring Java back in.
- Updates: the menu links to the latest APK; there is no in-app installer.
- No 3D view. The IGN map opens in the browser.

## Data

Map and places come from [Leonida Atlas](https://github.com/navanem/gta6-leonida-atlas)
(places: gtadb.org and GTA6SafeCode, CC BY 4.0). Not affiliated with Rockstar Games.
