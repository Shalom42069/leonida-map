# Leonida Map

Android-App für die GTA-6-Karte von Leonida. Die App ist eine native Hülle um
**[Leonida Atlas](https://github.com/navanem/gta6-leonida-atlas)** (v0.8.7), die komplett offline
aus der APK geladen wird:

- über 5.800 durchsuchbare Orte, Filter, Cluster, Regionen
- Favoriten, Sammlungen, Notizen und eigene Marker (lokal gespeichert)
- Backups exportieren/importieren (Android-Dateidialog)
- optionaler 3D-Explorer
- externe Links öffnen im Browser, Zurück-Taste navigiert in der Karte

### Filter, Sammeln, IGN
- **Typ-Filter** („Was anzeigen?“): Ammu-Nation, Tuning, Safehouses, Tankstellen, Essen, Bars, Kleidung,
  Friseur, Tattoo, Läden, Hotels, Polizei, Flughäfen, Häfen, ÖPNV, Rennstrecken, Sehenswürdigkeiten,
  Tresore – aus den GTADB-Schlagwörtern; mehrere gleichzeitig wählbar, mit eigenem Symbol auf der Karte
- **Sammeln**: eigene Marker mit Typ (Waffen, Fahrzeuge, Sammelobjekte, Tiere, Stuntsprünge, Easter Eggs,
  Missionen, Geld) und „Gefunden“-Haken; Fortschritt unter „Gespeichert“, „Gefundene ausblenden“
- **IGN-Karte**: Button oben öffnet die Online-Karte von IGN in der App (Login/Fortschritt bleiben erhalten)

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
1. Leonida Atlas aus dem in `atlas-commit.txt` gepinnten Commit, wendet `patches/*.patch` an und baut
   mit `VITE_ATLAS_TILES=1 pnpm build`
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
- Weitere Drittanbieter-Lizenzen: in der App unter Info → Lizenzen bzw. `third-party-licenses.txt`.

Inoffizielles Fanprojekt, nicht mit Rockstar Games oder Take-Two Interactive verbunden.
