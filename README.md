# Leonida Map

Android-App (Kotlin + Jetpack Compose) für die GTA-6-Karte von Leonida.

## Tabs
- **Karte** – eigene Karten-Engine: Pinch-Zoom, Doppeltipp-Zoom, Cluster, Namen beim Hineinzoomen,
  Suche, Filter nach Gruppe/Kategorie/Region, „Gefundene ausblenden“, „Nur diese Kategorie“,
  Marker setzen (lange drücken oder ➕), bearbeiten, teilen, löschen, als gefunden abhaken, Vollbild.
- **IGN-Karte** – die Original-Karte von ign.com in einer WebView mit allen IGN-Filtern;
  Login/Fortschritt bleiben gespeichert, Desktop-/Mobilansicht umschaltbar, Vollbild.
- **Fortschritt** – gesamt, pro Region und pro Kategorie.
- **Daten** – Kartenbild importieren, Marker als JSON exportieren/importieren (hinzufügen oder ersetzen),
  Darstellung, Kategorien zurücksetzen.

## Bauen
```
./gradlew assembleDebug        # app/build/outputs/apk/debug/
./gradlew assembleRelease      # signiert mit app/leonida.jks
```
Oder per GitHub Actions: jeder Push baut beide APKs und legt sie im Branch `apk` ab.

## Marker-Format (JSON)
```json
{ "format": "leonida-map", "version": 1,
  "categories": [{ "id": "safehouse", "name": "Safehouse", "group": "Orte", "color": "#4CAF50", "icon": "🏠" }],
  "markers": [{ "id": "…", "category": "safehouse", "x": 0.42, "y": 0.61, "title": "…",
                "description": "", "region": "Vice City", "found": false }] }
```
`x`/`y` sind relativ zur Bildgröße (0..1).
