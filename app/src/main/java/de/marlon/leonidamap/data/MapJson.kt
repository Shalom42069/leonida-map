package de.marlon.leonidamap.data

import org.json.JSONArray
import org.json.JSONObject

/**
 * Offenes Austauschformat für Kategorien und Marker:
 * {
 *   "format": "leonida-map", "version": 1,
 *   "categories": [{"id","name","group","color":"#RRGGBB","icon"}],
 *   "markers": [{"id","category","x":0..1,"y":0..1,"title","description","region","found"}]
 * }
 */
object MapJson {
    const val FORMAT = "leonida-map"

    fun encode(d: MapData): String {
        val cats = JSONArray()
        d.categories.forEach { c ->
            cats.put(
                JSONObject()
                    .put("id", c.id)
                    .put("name", c.name)
                    .put("group", c.group)
                    .put("color", colorToHex(c.color))
                    .put("icon", c.icon)
            )
        }
        val markers = JSONArray()
        d.markers.forEach { m ->
            markers.put(
                JSONObject()
                    .put("id", m.id)
                    .put("category", m.categoryId)
                    .put("x", m.x.toDouble())
                    .put("y", m.y.toDouble())
                    .put("title", m.title)
                    .put("description", m.description)
                    .put("region", m.region)
                    .put("found", m.found)
                    .put("created", m.createdAt)
            )
        }
        return JSONObject()
            .put("format", FORMAT)
            .put("version", 1)
            .put("categories", cats)
            .put("markers", markers)
            .toString(2)
    }

    fun decode(text: String): MapData {
        val root = JSONObject(text)
        val categories = ArrayList<Category>()
        val catArr = root.optJSONArray("categories") ?: JSONArray()
        for (i in 0 until catArr.length()) {
            val o = catArr.optJSONObject(i) ?: continue
            val id = o.optString("id")
            if (id.isBlank()) continue
            categories.add(
                Category(
                    id = id,
                    name = o.optString("name", id).ifBlank { id },
                    group = o.optString("group", "Importiert").ifBlank { "Importiert" },
                    color = parseColor(o.optString("color"), 0xFF78909C.toInt()),
                    icon = o.optString("icon", "📍").ifBlank { "📍" },
                )
            )
        }
        val markers = ArrayList<MapMarker>()
        val mArr = root.optJSONArray("markers") ?: JSONArray()
        for (i in 0 until mArr.length()) {
            val o = mArr.optJSONObject(i) ?: continue
            val x = o.optDouble("x", Double.NaN)
            val y = o.optDouble("y", Double.NaN)
            if (x.isNaN() || y.isNaN()) continue
            val catId = o.optString("category").ifBlank { "note" }
            markers.add(
                MapMarker(
                    id = o.optString("id").ifBlank { java.util.UUID.randomUUID().toString() },
                    categoryId = catId,
                    x = x.toFloat().coerceIn(0f, 1f),
                    y = y.toFloat().coerceIn(0f, 1f),
                    title = o.optString("title"),
                    description = o.optString("description"),
                    region = o.optString("region"),
                    found = o.optBoolean("found", false),
                    createdAt = o.optLong("created", System.currentTimeMillis()),
                )
            )
        }
        val finalCats = if (categories.isEmpty()) Defaults.categories.toMutableList() else categories
        // Kategorien ergänzen, auf die Marker verweisen, die aber fehlen
        val known = finalCats.map { it.id }.toMutableSet()
        markers.map { it.categoryId }.distinct().filter { it !in known }.forEach { id ->
            val def = Defaults.categories.firstOrNull { it.id == id }
            finalCats.add(def ?: Category(id, id, "Importiert", 0xFF78909C.toInt(), "📍"))
            known.add(id)
        }
        return MapData(finalCats, markers)
    }

    fun colorToHex(c: Int): String = String.format("#%06X", 0xFFFFFF and c)

    fun parseColor(s: String?, fallback: Int): Int =
        try {
            if (s.isNullOrBlank()) fallback else android.graphics.Color.parseColor(s)
        } catch (e: Exception) {
            fallback
        }
}
