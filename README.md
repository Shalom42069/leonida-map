# Leonida Map

Android-App für die GTA-6-Karte von Leonida. Die App ist eine native Hülle um
**[Leonida Atlas](https://github.com/navanem/gta6-leonida-atlas)** (v0.8.7), die komplett offline
aus der APK geladen wird:

- über 7.200 GTADB-Orte plus rund 21.800 Open-Data-Marker, Filter, Cluster, Regionen
- Favoriten, Sammlungen, Notizen und eigene Marker (lokal gespeichert)
- Backups exportieren/importieren (Android-Dateidialog)
- optionaler 3D-Explorer
- externe Links öffnen im Browser, Zurück-Taste navigiert in der Karte

### Offene Daten, Filter, Sammeln
- **Gebündelte Open-Data-Marker** (`data/open-markers.json`, rund 21.800 Marker): Waffen, Fahrzeuge und
  Fahrzeug-Spawnpunkte, Sammelkarten, versteckte Pakete, Flamingos, Stunt Jumps, Zufallsereignisse, Easter Eggs,
  Tiere, Rennen u. v. m. – zusammengeführt aus GTAVIMap, Open GTA 6 Map (CC BY 4.0) und GTA6Help (CC BY 4.0),
  dedupliziert gegeneinander und gegen den GTADB-Katalog. Namen und Beschreibungen auf Deutsch, wo die Quellen sie liefern.
- **Typ-Filter** („Was anzeigen?“) in Gruppen, mit Unterkategorie (Kartenset, Fahrzeugmodell …) und Quellenfilter.
  Leere Kategorien sind ausgeblendet (Schalter „Leere Kategorien anzeigen“). Fahrzeug-Spawnpunkte (über 11.000)
  erscheinen erst, wenn ihr Filter aktiv ist.
- **Gefunden-Haken** für jeden Ort, getrennt von den Daten gespeichert (Schlüssel `Quelle:ID`, inklusive der
  Schlüssel zusammengeführter Duplikate) – Daten-Updates und Re-Importe löschen keinen Fortschritt.
- **Import/Export** (JSON, GeoJSON, CSV): beliebige Dateien mit Kategorie- und Koordinaten-Zuordnung
  (Strecken, Skalierung/Versatz, Achsentausch, Kalibrierung an bekannten Orten), Vorschau, Quellenverwaltung
  (filtern, aktualisieren, löschen), eigene Kategorien; Export als offenes JSON (`leonida-markers`) oder GeoJSON.
- **Eigene Marker** mit Typ, Notiz und Gefunden-Haken, exportierbar.
- **Quellen & Lizenzen**: Einstellungen → „Datenquellen & Lizenzen“.

### Daten aktualisieren
```sh
node tools/sync-open-data.mjs      # alle Quellen frisch holen, zusammenführen, Bericht schreiben
git add data && git commit -m "Open-Data-Sync" && git push   # CI baut die App, Auto-Update verteilt sie
```
Oder ohne Rechner: GitHub → Actions → **Sync open data** → „Run workflow“ (läuft zusätzlich jeden Montag).
Das Skript speichert jede Quelle als Snapshot unter `data/snapshots/`, schreibt `data/open-markers.json`,
`data/gtadb.json` (gepinnte GTADB-Revision) und `data/open-data-report.md` (Quellen, Zahlen je Kategorie,
Dedupe-Statistik, Koordinaten-Check). `--offline` baut nur aus den Snapshots neu.
Neue Quelle anbinden: Eintrag in `SOURCES`, eine `read…()`-Funktion und Zeilen in den Kategorie-Tabellen
in `tools/sync-open-data.mjs`.

### Android-Anpassungen (`patches/atlas-android-de.patch`)
- **Deutsch**: komplette Oberfläche der Karte (Sprache folgt dem Gerät, umschaltbar in den Einstellungen);
  Ortsnamen/-beschreibungen aus den Quelldaten und die Projektseiten bleiben englisch
- **Performance**: Grundkarte als WebP-Kachelpyramide (`tools/make-tiles.mjs`, 10.000 px Quelle statt
  4.096-px-SVG) – schärfer beim Zoomen und GPU-freundlich; Marker werden beim Verschieben nur noch
  inkrementell aktualisiert statt komplett neu erzeugt; kein Service Worker in der App
- **Touch**: größere Tap-Ziele (Marker, Cluster, Buttons), Tipp auf die Karte schließt Details/Seitenleiste,
  Zurück-Taste schließt Popup → Dialog → Details → Seitenleiste, Teilen über das Android-Teilen-Menü

## Build

GitHub Actions baut bei jedem Push:
1. Leonida Atlas aus dem in `atlas-commit.txt` gepinnten Commit, wendet `patches/*.patch` an, stellt mit
   `tools/apply-gtadb.mjs` die GTADB-Revision aus `data/gtadb.json` ein, legt `data/open-markers.json` nach
   `public/assets/open-data/markers.json` und baut mit `VITE_ATLAS_TILES=1 pnpm build`
2. erzeugt die Kartenkacheln (`node tools/make-tiles.mjs . dist/assets/atlas-tiles`) und kopiert `dist/`
   nach `app/src/main/assets/atlas/`
3. baut die APKs und legt sie im Branch `apk` ab.

Lokal: Schritte 1–2 von Hand, dann `./gradlew assembleRelease`.
Update von Atlas: neuen Commit-Hash in `atlas-commit.txt` eintragen und pushen.

## Lizenzen

- Leonida Atlas: © Emanuel de Almeida, **AGPL-3.0-only**. Diese App ist ein darauf aufbauendes
  Werk und steht daher ebenfalls unter AGPL-3.0 (siehe `LICENSE`); der vollständige Quellcode liegt
  in diesem Repository bzw. im gepinnten Atlas-Commit.
- Karten- und Ortsdaten: **gtadb.org / Map GTA und Mitwirkende, CC BY 4.0**
  (https://creativecommons.org/licenses/by/4.0/). Positionen sind eine ungefähre Community-Rekonstruktion.
- Marker: **Open GTA 6 Map (fbritoferreira), CC BY 4.0** – https://github.com/fbritoferreira/gta6;
  **GTAVIMap by jeanropke** – https://jeanropke.github.io/GTAVIMap/ (Datennutzung laut Seite erlaubt:
  „You may reuse the data collected by GTAVIMap, subject to the rights of the game's owners“);
  **GTA6Help, CC BY 4.0** (nur eigene Zeilen) – https://gta6help.com/map/data/;
  **GTA6SafeCode, CC BY 4.0**; 100-%-Schwellen: **GTA6Maps, CC BY 4.0** – https://gta6maps.io/gta-6/map-data.
  Alle Quellen wurden in Spielkoordinaten umgerechnet, Kategorien zusammengeführt und Duplikate entfernt.
- Weitere Drittanbieter-Lizenzen: in der App unter Info → Lizenzen bzw. `third-party-licenses.txt`.

Inoffizielles Fanprojekt, nicht mit Rockstar Games oder Take-Two Interactive verbunden.
