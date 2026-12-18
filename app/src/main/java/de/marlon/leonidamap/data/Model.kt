package de.marlon.leonidamap.data

import java.util.UUID

/** Eine Marker-Kategorie (z. B. "Ammu-Nation"). [color] ist ARGB. */
data class Category(
    val id: String,
    val name: String,
    val group: String,
    val color: Int,
    val icon: String,
)

/**
 * Ein Marker auf der Karte. [x] und [y] sind relativ zur Kartengröße (0..1),
 * damit Marker auch nach einem Bildwechsel (gleiches Seitenverhältnis) passen.
 */
data class MapMarker(
    val id: String = UUID.randomUUID().toString(),
    val categoryId: String,
    val x: Float,
    val y: Float,
    val title: String,
    val description: String = "",
    val region: String = "",
    val found: Boolean = false,
    val createdAt: Long = System.currentTimeMillis(),
)

data class MapData(
    val categories: List<Category>,
    val markers: List<MapMarker>,
)

object Defaults {
    val regions = listOf(
        "Vice City",
        "Leonida Keys",
        "Grassrivers",
        "Port Gellhorn",
        "Ambrosia",
        "Mount Kalaga",
    )

    private fun c(id: String, name: String, group: String, color: Long, icon: String) =
        Category(id, name, group, color.toInt(), icon)

    val categories: List<Category> = listOf(
        // Orte
        c("safehouse", "Safehouse", "Orte", 0xFF4CAF50, "🏠"),
        c("mission", "Mission", "Orte", 0xFFFFC107, "🎯"),
        c("viewpoint", "Aussichtspunkt", "Orte", 0xFF26C6DA, "🔭"),
        c("landmark", "Sehenswürdigkeit", "Orte", 0xFF7E57C2, "🗿"),
        // Geschäfte
        c("ammunation", "Ammu-Nation", "Geschäfte", 0xFFE53935, "🔫"),
        c("clothing", "Kleidung", "Geschäfte", 0xFFEC407A, "👕"),
        c("barber", "Friseur", "Geschäfte", 0xFFAB47BC, "💈"),
        c("tattoo", "Tattoo-Studio", "Geschäfte", 0xFF5C6BC0, "🖋️"),
        c("modshop", "Tuning-Werkstatt", "Geschäfte", 0xFFFF7043, "🔧"),
        c("gas", "Tankstelle", "Geschäfte", 0xFF8D6E63, "⛽"),
        c("food", "Essen & Trinken", "Geschäfte", 0xFFFFA726, "🍔"),
        c("store", "Laden", "Geschäfte", 0xFF29B6F6, "🛒"),
        // Sammelobjekte
        c("collectible", "Sammelobjekt", "Sammelobjekte", 0xFFFFD54F, "⭐"),
        c("easteregg", "Easter Egg", "Sammelobjekte", 0xFF9CCC65, "🥚"),
        c("secret", "Geheimnis", "Sammelobjekte", 0xFF78909C, "❓"),
        c("money", "Geld / Beute", "Sammelobjekte", 0xFF66BB6A, "💰"),
        // Aktivitäten
        c("activity", "Nebenaktivität", "Aktivitäten", 0xFF42A5F5, "🎳"),
        c("race", "Rennen", "Aktivitäten", 0xFFEF5350, "🏁"),
        c("event", "Zufallsereignis", "Aktivitäten", 0xFFFFEE58, "❗"),
        c("hunting", "Jagen & Angeln", "Aktivitäten", 0xFF8BC34A, "🎣"),
        c("heist", "Überfall", "Aktivitäten", 0xFFD81B60, "💎"),
        // Fahrzeuge & Ausrüstung
        c("vehicle", "Fahrzeug", "Fahrzeuge & Ausrüstung", 0xFF26A69A, "🚗"),
        c("boat", "Boot", "Fahrzeuge & Ausrüstung", 0xFF1E88E5, "🚤"),
        c("aircraft", "Flugzeug / Heli", "Fahrzeuge & Ausrüstung", 0xFF90A4AE, "✈️"),
        c("weapon", "Waffe", "Fahrzeuge & Ausrüstung", 0xFFB71C1C, "🗡️"),
        c("armor", "Rüstung / Heilung", "Fahrzeuge & Ausrüstung", 0xFF00ACC1, "🛡️"),
        // Eigene
        c("note", "Notiz", "Eigene", 0xFFFF4FA3, "📌"),
    )

    val colorPresets: List<Int> = listOf(
        0xFFFF4FA3, 0xFFE53935, 0xFFFF7043, 0xFFFFA726, 0xFFFFD54F, 0xFF9CCC65,
        0xFF4CAF50, 0xFF26A69A, 0xFF26C6DA, 0xFF29B6F6, 0xFF1E88E5, 0xFF5C6BC0,
        0xFF7E57C2, 0xFFAB47BC, 0xFF8D6E63, 0xFF78909C,
    ).map { it.toInt() }
}
