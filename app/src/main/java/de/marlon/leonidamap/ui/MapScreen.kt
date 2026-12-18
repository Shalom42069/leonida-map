package de.marlon.leonidamap.ui

import android.content.Intent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AddLocationAlt
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.FilterList
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.RadioButtonUnchecked
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.ZoomOutMap
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import de.marlon.leonidamap.MapViewModel
import de.marlon.leonidamap.data.Category
import de.marlon.leonidamap.data.MapMarker
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.max

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MapScreen(
    vm: MapViewModel,
    camera: MapCamera,
    fullscreen: Boolean,
    onFullscreen: (Boolean) -> Unit,
    onOpenData: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current
    val context = LocalContext.current
    val image = vm.mapImage

    LaunchedEffect(image) {
        camera.setWorld(image?.width?.toFloat() ?: MapCamera.DEFAULT_WORLD, image?.height?.toFloat() ?: MapCamera.DEFAULT_WORLD)
    }

    var showFilters by remember { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var editing by remember { mutableStateOf<MapMarker?>(null) }
    var editingIsNew by remember { mutableStateOf(false) }
    var editingCategory by remember { mutableStateOf<Category?>(null) }
    var creatingCategory by remember { mutableStateOf(false) }
    var deleteMarker by remember { mutableStateOf<MapMarker?>(null) }

    val selected = vm.data.markers.firstOrNull { it.id == vm.selectedId }
    // letzte Auswahl behalten, damit die Ausblend-Animation Inhalt hat
    var lastSelected by remember { mutableStateOf<MapMarker?>(null) }
    LaunchedEffect(selected) { if (selected != null) lastSelected = selected }
    val cats = vm.categoryMap

    fun focusMarker(m: MapMarker) {
        if (!vm.isVisible(m.categoryId)) vm.toggleCategory(m.categoryId)
        if (vm.regionFilter != null && vm.regionFilter != m.region) vm.updateRegionFilter(null)
        vm.selectedId = m.id
        scope.launch { camera.flyToNorm(m.x, m.y, max(camera.scale, camera.fitScale * 6f)) }
    }

    fun newMarkerAt(nx: Float, ny: Float) {
        val catId = vm.lastCategoryId.takeIf { it in cats } ?: vm.data.categories.firstOrNull()?.id ?: "note"
        editing = MapMarker(categoryId = catId, x = nx, y = ny, title = "")
        editingIsNew = true
    }

    Box(Modifier.fillMaxSize()) {
        MapCanvas(
            image = image,
            markers = vm.visibleMarkers,
            categories = cats,
            selectedId = vm.selectedId,
            markerSizeDp = vm.markerSize,
            showLabels = vm.showLabels,
            cluster = vm.cluster,
            camera = camera,
            onTapMarker = { vm.selectedId = it.id; focus.clearFocus() },
            onTapEmpty = { vm.selectedId = null; focus.clearFocus() },
            onLongPress = { nx, ny -> newMarkerAt(nx, ny) },
        )

        // ---------- Suche + Filter ----------
        Column(
            Modifier
                .fillMaxWidth()
                .then(if (fullscreen) Modifier.statusBarsPadding() else Modifier)
                .padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("Marker suchen …") },
                    leadingIcon = { Icon(Icons.Filled.Search, null) },
                    trailingIcon = {
                        if (query.isNotEmpty()) IconButton(onClick = { query = ""; focus.clearFocus() }) {
                            Icon(Icons.Filled.Close, "Leeren")
                        }
                    },
                    singleLine = true,
                    shape = RoundedCornerShape(28.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.96f),
                        unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.92f),
                        unfocusedBorderColor = Color.Transparent,
                    ),
                    modifier = Modifier.weight(1f),
                )
                Spacer(Modifier.width(8.dp))
                val hiddenCount = vm.hiddenCategories.count { it in cats }
                BadgedBox(badge = {
                    if (hiddenCount > 0 || vm.hideFound || vm.regionFilter != null) Badge { Text(if (hiddenCount > 0) "$hiddenCount" else "•") }
                }) {
                    FilledIconButton(
                        onClick = { showFilters = true },
                        modifier = Modifier.size(52.dp),
                        colors = IconButtonDefaults.filledIconButtonColors(containerColor = MaterialTheme.colorScheme.primary),
                    ) { Icon(Icons.Filled.FilterList, "Filter") }
                }
            }

            // Aktive Filter
            if (query.isBlank() && (vm.hideFound || vm.regionFilter != null || vm.hiddenCategories.any { it in cats })) {
                Row(
                    Modifier
                        .horizontalScroll(rememberScrollState())
                        .padding(top = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    val hidden = vm.hiddenCategories.count { it in cats }
                    if (hidden > 0) AssistChip(
                        onClick = { vm.showAll() },
                        label = { Text("$hidden Kategorien aus") },
                        trailingIcon = { Icon(Icons.Filled.Close, null, Modifier.size(16.dp)) },
                        colors = chipColors(),
                    )
                    if (vm.hideFound) AssistChip(
                        onClick = { vm.updateHideFound(false) },
                        label = { Text("Gefundene ausgeblendet") },
                        trailingIcon = { Icon(Icons.Filled.Close, null, Modifier.size(16.dp)) },
                        colors = chipColors(),
                    )
                    vm.regionFilter?.let { r ->
                        AssistChip(
                            onClick = { vm.updateRegionFilter(null) },
                            label = { Text(r) },
                            trailingIcon = { Icon(Icons.Filled.Close, null, Modifier.size(16.dp)) },
                            colors = chipColors(),
                        )
                    }
                }
            }

            // Suchergebnisse
            if (query.isNotBlank()) {
                val results = vm.search(query)
                Card(
                    Modifier
                        .fillMaxWidth()
                        .padding(top = 6.dp),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                ) {
                    if (results.isEmpty()) {
                        Text("Keine Treffer", Modifier.padding(16.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    } else {
                        LazyColumn(Modifier.heightIn(max = 340.dp)) {
                            items(results) { m ->
                                val c = cats[m.categoryId]
                                ListItem(
                                    headlineContent = { Text(m.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                                    supportingContent = {
                                        Text(listOfNotNull(c?.name, m.region.ifBlank { null }).joinToString(" · "), maxLines = 1)
                                    },
                                    leadingContent = { CategoryIcon(c, 34.dp) },
                                    trailingContent = {
                                        if (m.found) Icon(Icons.Filled.CheckCircle, "Gefunden", tint = Color(0xFF2ECC71))
                                    },
                                    colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                                    modifier = Modifier.clickable {
                                        query = ""
                                        focus.clearFocus()
                                        focusMarker(m)
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }

        // ---------- Leerer Zustand ----------
        if (image == null && !vm.imageLoading && query.isBlank()) {
            Surface(
                onClick = onOpenData,
                shape = RoundedCornerShape(16.dp),
                color = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.92f),
                modifier = Modifier
                    .align(Alignment.Center)
                    .padding(32.dp),
            ) {
                Column(Modifier.padding(20.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text("Noch kein Kartenbild", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "Tippe hier, um ein Bild der Leonida-Karte zu importieren. Lange auf die Karte drücken setzt einen Marker.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
            }
        }

        // ---------- Kartensteuerung ----------
        Column(
            Modifier
                .align(Alignment.CenterEnd)
                .padding(end = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SmallFloatingActionButton(onClick = { scope.launch { camera.zoomBy(1.8f) } }, containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
                Icon(Icons.Filled.Add, "Hineinzoomen")
            }
            SmallFloatingActionButton(onClick = { scope.launch { camera.zoomBy(1f / 1.8f) } }, containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
                Icon(Icons.Filled.Remove, "Herauszoomen")
            }
            SmallFloatingActionButton(onClick = { scope.launch { camera.animateFit() } }, containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
                Icon(Icons.Filled.ZoomOutMap, "Ganze Karte")
            }
            SmallFloatingActionButton(onClick = { onFullscreen(!fullscreen) }, containerColor = MaterialTheme.colorScheme.surfaceContainerHigh) {
                Icon(if (fullscreen) Icons.Filled.FullscreenExit else Icons.Filled.Fullscreen, "Vollbild")
            }
        }

        // ---------- Marker-Karte / FAB ----------
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .padding(12.dp),
        ) {
            AnimatedVisibility(
                visible = selected != null,
                enter = slideInVertically { it },
                exit = slideOutVertically { it },
            ) {
                (selected ?: lastSelected)?.let { m ->
                    MarkerCard(
                        marker = m,
                        category = cats[m.categoryId],
                        onToggleFound = { vm.toggleFound(m.id) },
                        onEdit = { editing = m; editingIsNew = false },
                        onDelete = { deleteMarker = m },
                        onShare = {
                            val c = cats[m.categoryId]
                            val text = buildString {
                                append("📍 ").append(m.title)
                                if (c != null) append(" (").append(c.name).append(")")
                                if (m.region.isNotBlank()) append(" – ").append(m.region)
                                if (m.description.isNotBlank()) append("\n").append(m.description)
                                append(String.format(Locale.ROOT, "\nLeonida-Karte: %.4f / %.4f", m.x, m.y))
                            }
                            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
                            context.startActivity(Intent.createChooser(send, "Marker teilen"))
                        },
                        onCenter = { focusMarker(m) },
                        onClose = { vm.selectedId = null },
                    )
                }
            }
            if (selected == null) {
                FloatingActionButton(
                    onClick = {
                        val c = camera.screenToWorld(camera.viewCenter)
                        newMarkerAt((c.x / camera.worldW).coerceIn(0f, 1f), (c.y / camera.worldH).coerceIn(0f, 1f))
                    },
                    containerColor = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.align(Alignment.BottomEnd),
                ) { Icon(Icons.Filled.AddLocationAlt, "Marker in der Mitte setzen") }
            }
        }
    }

    // ---------- Sheets & Dialoge ----------
    if (showFilters) {
        ModalBottomSheet(
            onDismissRequest = { showFilters = false },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = false),
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        ) {
            FilterContent(vm, onEditCategory = { c ->
                if (c == null) creatingCategory = true else editingCategory = c
            })
        }
    }

    editing?.let { m ->
        MarkerEditDialog(
            initial = m,
            isNew = editingIsNew,
            categories = vm.data.categories,
            regions = vm.regions,
            onSave = { vm.upsertMarker(it); vm.selectedId = it.id; editing = null },
            onDismiss = { editing = null },
        )
    }

    val catToEdit = editingCategory
    if (catToEdit != null || creatingCategory) {
        CategoryEditDialog(
            initial = catToEdit,
            groups = vm.groups.keys.toList(),
            markerCount = vm.data.markers.count { it.categoryId == catToEdit?.id },
            onSave = { vm.upsertCategory(it); editingCategory = null; creatingCategory = false },
            onDelete = catToEdit?.let { c -> { vm.deleteCategory(c.id); editingCategory = null } },
            onDismiss = { editingCategory = null; creatingCategory = false },
        )
    }

    deleteMarker?.let { m ->
        ConfirmDialog(
            title = "Marker löschen?",
            text = "„${m.title}“ wird dauerhaft entfernt.",
            confirm = "Löschen",
            onConfirm = { vm.deleteMarker(m.id) },
            onDismiss = { deleteMarker = null },
        )
    }
}

@Composable
private fun chipColors() = androidx.compose.material3.AssistChipDefaults.assistChipColors(
    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.92f),
)

@Composable
private fun MarkerCard(
    marker: MapMarker,
    category: Category?,
    onToggleFound: () -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
    onShare: () -> Unit,
    onCenter: () -> Unit,
    onClose: () -> Unit,
) {
    Card(
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        elevation = CardDefaults.cardElevation(defaultElevation = 6.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(Modifier.padding(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.clickable(onClick = onCenter)) { CategoryIcon(category, 42.dp) }
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(marker.title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Text(
                        listOfNotNull(category?.name, category?.group, marker.region.ifBlank { null }).joinToString(" · "),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                IconButton(onClick = onClose) { Icon(Icons.Filled.Close, "Schließen") }
            }
            if (marker.description.isNotBlank()) {
                Text(
                    marker.description,
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 5,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 10.dp),
                )
            }
            Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                FilledTonalButton(onClick = onToggleFound) {
                    Icon(
                        if (marker.found) Icons.Filled.CheckCircle else Icons.Filled.RadioButtonUnchecked,
                        null,
                        tint = if (marker.found) Color(0xFF2ECC71) else MaterialTheme.colorScheme.onSecondaryContainer,
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(if (marker.found) "Gefunden" else "Als gefunden markieren")
                }
                Spacer(Modifier.weight(1f))
                IconButton(onClick = onShare) { Icon(Icons.Filled.Share, "Teilen") }
                IconButton(onClick = onEdit) { Icon(Icons.Filled.Edit, "Bearbeiten") }
                IconButton(onClick = onDelete) { Icon(Icons.Filled.Delete, "Löschen") }
            }
        }
    }
}
