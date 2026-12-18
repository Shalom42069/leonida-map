# Leonida Map

Android-App für die GTA-6-Karte von Leonida. Die App ist eine native Hülle um
**[Leonida Atlas](https://github.com/navanem/gta6-leonida-atlas)** (v0.8.7), die komplett offline
aus der APK geladen wird:

- über 5.800 durchsuchbare Orte, Filter, Cluster, Regionen
- Favoriten, Sammlungen, Notizen und eigene Marker (lokal gespeichert)
- Backups exportieren/importieren (Android-Dateidialog)
- optionaler 3D-Explorer
- externe Links öffnen im Browser, Zurück-Taste navigiert in der Karte

## Build

GitHub Actions baut bei jedem Push:
1. Leonida Atlas aus dem in `atlas-commit.txt` gepinnten Commit (`pnpm build`)
2. kopiert `dist/` nach `app/src/main/assets/atlas/`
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
