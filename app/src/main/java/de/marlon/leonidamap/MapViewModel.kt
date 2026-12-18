package de.marlon.leonidamap

import android.app.Application
import android.content.Context
import android.net.Uri
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import de.marlon.leonidamap.data.Category
import de.marlon.leonidamap.data.Defaults
import de.marlon.leonidamap.data.MapData
import de.marlon.leonidamap.data.MapJson
import de.marlon.leonidamap.data.MapMarker
import de.marlon.leonidamap.data.MapRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

data class Progress(val found: Int, val total: Int) {
    val fraction: Float get() = if (total == 0) 0f else found.toFloat() / total
    val percent: Int get() = (fraction * 100f).toInt()
}

class MapViewModel(app: Application) : AndroidViewModel(app) {
    private val repo = MapRepository(app)
    private val prefs = app.getSharedPreferences("settings", Context.MODE_PRIVATE)

    var data by mutableStateOf(repo.load())
        private set

    var mapImage by mutableStateOf<ImageBitmap?>(null)
        private set
    var imageInfo by mutableStateOf<String?>(null)
        private set
    var imageLoading by mutableStateOf(false)
        private set

    var hiddenCategories by mutableStateOf(prefs.getStringSet("hidden", emptySet())?.toSet() ?: emptySet())
        private set
    var hideFound by mutableStateOf(prefs.getBoolean("hideFound", false))
        private set
    var regionFilter by mutableStateOf(prefs.getString("region", null))
        private set
    var markerSize by mutableFloatStateOf(prefs.getFloat("markerSize", 15f))
        private set
    var showLabels by mutableStateOf(prefs.getBoolean("labels", true))
        private set
    var cluster by mutableStateOf(prefs.getBoolean("cluster", true))
        private set
    var ignDesktop by mutableStateOf(prefs.getBoolean("ignDesktop", false))
        private set
    var lastCategoryId by mutableStateOf(prefs.getString("lastCategory", "note") ?: "note")
        private set

    var selectedId by mutableStateOf<String?>(null)
    var message by mutableStateOf<String?>(null)

    val categoryMap by derivedStateOf { data.categories.associateBy { it.id } }

    val visibleMarkers by derivedStateOf {
        val hidden = hiddenCategories
        val known = categoryMap
        val region = regionFilter
        data.markers.filter { m ->
            m.categoryId !in hidden && m.categoryId in known &&
                (!hideFound || !m.found || m.id == selectedId) &&
                (region == null || m.region == region)
        }
    }

    /** Fortschritt je Kategorie-ID. */
    val categoryProgress by derivedStateOf {
        val total = HashMap<String, Int>()
        val found = HashMap<String, Int>()
        data.markers.forEach {
            total[it.categoryId] = (total[it.categoryId] ?: 0) + 1
            if (it.found) found[it.categoryId] = (found[it.categoryId] ?: 0) + 1
        }
        total.mapValues { (k, v) -> Progress(found[k] ?: 0, v) }
    }

    val totalProgress by derivedStateOf {
        Progress(data.markers.count { it.found }, data.markers.size)
    }

    val groups by derivedStateOf { data.categories.groupBy { it.group } }

    val regions by derivedStateOf {
        (Defaults.regions + data.markers.map { it.region }.filter { it.isNotBlank() }).distinct()
    }

    private val saveRequests = MutableStateFlow<MapData?>(null)

    init {
        viewModelScope.launch(Dispatchers.IO) {
            saveRequests.filterNotNull().collectLatest { d ->
                delay(300)
                withContext(NonCancellable) { repo.save(d) }
            }
        }
        reloadImage()
    }

    override fun onCleared() {
        runCatching { repo.save(data) }
        super.onCleared()
    }

    private fun update(transform: (MapData) -> MapData) {
        data = transform(data)
        saveRequests.value = data
    }

    // ---------- Filter ----------

    fun isVisible(categoryId: String) = categoryId !in hiddenCategories

    fun toggleCategory(id: String) =
        setHidden(if (id in hiddenCategories) hiddenCategories - id else hiddenCategories + id)

    fun setGroupVisible(group: String, visible: Boolean) {
        val ids = data.categories.filter { it.group == group }.map { it.id }.toSet()
        setHidden(if (visible) hiddenCategories - ids else hiddenCategories + ids)
    }

    fun showAll() = setHidden(emptySet())
    fun hideAll() = setHidden(data.categories.map { it.id }.toSet())
    fun showOnly(id: String) = setHidden(data.categories.map { it.id }.filter { it != id }.toSet())

    private fun setHidden(s: Set<String>) {
        hiddenCategories = s
        prefs.edit().putStringSet("hidden", HashSet(s)).apply()
    }

    fun updateHideFound(v: Boolean) {
        hideFound = v; prefs.edit().putBoolean("hideFound", v).apply()
    }

    fun updateRegionFilter(r: String?) {
        regionFilter = r; prefs.edit().putString("region", r).apply()
    }

    fun updateMarkerSize(v: Float) {
        markerSize = v; prefs.edit().putFloat("markerSize", v).apply()
    }

    fun updateShowLabels(v: Boolean) {
        showLabels = v; prefs.edit().putBoolean("labels", v).apply()
    }

    fun updateCluster(v: Boolean) {
        cluster = v; prefs.edit().putBoolean("cluster", v).apply()
    }

    fun updateIgnDesktop(v: Boolean) {
        ignDesktop = v; prefs.edit().putBoolean("ignDesktop", v).apply()
    }

    // ---------- Suche ----------

    fun search(query: String): List<MapMarker> {
        val q = query.trim()
        if (q.isEmpty()) return emptyList()
        val cats = categoryMap
        return data.markers.filter { m ->
            m.title.contains(q, true) || m.description.contains(q, true) ||
                m.region.contains(q, true) || (cats[m.categoryId]?.name?.contains(q, true) == true)
        }.sortedWith(compareBy({ !it.title.startsWith(q, true) }, { it.title.lowercase() })).take(60)
    }

    // ---------- Marker ----------

    fun toggleFound(id: String) = update { d ->
        d.copy(markers = d.markers.map { if (it.id == id) it.copy(found = !it.found) else it })
    }

    fun upsertMarker(m: MapMarker) {
        update { d ->
            if (d.markers.any { it.id == m.id }) d.copy(markers = d.markers.map { if (it.id == m.id) m else it })
            else d.copy(markers = d.markers + m)
        }
        lastCategoryId = m.categoryId
        prefs.edit().putString("lastCategory", m.categoryId).apply()
        if (m.categoryId in hiddenCategories) setHidden(hiddenCategories - m.categoryId)
    }

    fun deleteMarker(id: String) {
        update { d -> d.copy(markers = d.markers.filterNot { it.id == id }) }
        if (selectedId == id) selectedId = null
    }

    fun resetProgress() {
        update { d -> d.copy(markers = d.markers.map { it.copy(found = false) }) }
        message = "Fortschritt zurückgesetzt"
    }

    fun deleteAllMarkers() {
        update { d -> d.copy(markers = emptyList()) }
        selectedId = null
        message = "Alle Marker gelöscht"
    }

    // ---------- Kategorien ----------

    fun upsertCategory(c: Category) = update { d ->
        if (d.categories.any { it.id == c.id }) d.copy(categories = d.categories.map { if (it.id == c.id) c else it })
        else d.copy(categories = d.categories + c)
    }

    fun deleteCategory(id: String) {
        update { d ->
            d.copy(
                categories = d.categories.filterNot { it.id == id },
                markers = d.markers.filterNot { it.categoryId == id },
            )
        }
        if (data.markers.none { it.id == selectedId }) selectedId = null
    }

    fun resetCategories() {
        update { d ->
            val used = d.markers.map { it.categoryId }.toSet()
            val defaultsIds = Defaults.categories.map { it.id }.toSet()
            val keep = d.categories.filter { it.id !in defaultsIds && it.id in used }
            d.copy(categories = Defaults.categories + keep)
        }
        message = "Standard-Kategorien wiederhergestellt"
    }

    // ---------- Kartenbild ----------

    fun importImage(uri: Uri) {
        viewModelScope.launch {
            imageLoading = true
            val ok = withContext(Dispatchers.IO) { runCatching { repo.importImage(uri) }.getOrDefault(false) }
            if (ok) reloadImage() else {
                imageLoading = false
                message = "Bild konnte nicht gelesen werden"
            }
        }
    }

    fun removeImage() {
        repo.deleteImage()
        mapImage = null
        imageInfo = null
    }

    private fun reloadImage() {
        viewModelScope.launch {
            imageLoading = true
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val size = repo.imageSize()
                    val bmp = repo.loadImage()
                    Triple(bmp?.asImageBitmap(), size, bmp?.let { it.width to it.height })
                }.getOrNull()
            }
            mapImage = result?.first
            val orig = result?.second
            val shown = result?.third
            imageInfo = when {
                orig == null -> null
                shown != null && shown != orig -> "${orig.first} × ${orig.second} px (angezeigt: ${shown.first} × ${shown.second})"
                else -> "${orig.first} × ${orig.second} px"
            }
            if (orig != null && result?.first == null) message = "Bild zu groß oder beschädigt"
            imageLoading = false
        }
    }

    // ---------- Import / Export ----------

    fun exportTo(uri: Uri) {
        val snapshot = data
        viewModelScope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching { repo.writeText(uri, MapJson.encode(snapshot)) }.getOrDefault(false)
            }
            message = if (ok) "${snapshot.markers.size} Marker exportiert" else "Export fehlgeschlagen"
        }
    }

    fun importFrom(uri: Uri, replace: Boolean) {
        viewModelScope.launch {
            val imported = withContext(Dispatchers.IO) {
                runCatching { repo.readText(uri)?.let { MapJson.decode(it) } }.getOrNull()
            }
            if (imported == null) {
                message = "Datei ist keine gültige Leonida-Map-Datei"
                return@launch
            }
            if (replace) {
                update { imported }
                selectedId = null
            } else {
                update { d ->
                    val catIds = d.categories.map { it.id }.toSet()
                    val newCats = d.categories + imported.categories.filter { it.id !in catIds }
                    val byId = LinkedHashMap<String, MapMarker>()
                    d.markers.forEach { byId[it.id] = it }
                    imported.markers.forEach { m ->
                        // Fortschritt bleibt erhalten, wenn der Marker schon existiert
                        val old = byId[m.id]
                        byId[m.id] = if (old != null) m.copy(found = old.found || m.found) else m
                    }
                    d.copy(categories = newCats, markers = byId.values.toList())
                }
            }
            message = "${imported.markers.size} Marker importiert"
        }
    }
}
