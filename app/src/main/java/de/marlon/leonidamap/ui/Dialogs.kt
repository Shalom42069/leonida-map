package de.marlon.leonidamap.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import de.marlon.leonidamap.data.Category
import de.marlon.leonidamap.data.Defaults
import de.marlon.leonidamap.data.MapMarker
import java.util.Locale
import java.util.UUID

@Composable
fun MarkerEditDialog(
    initial: MapMarker,
    isNew: Boolean,
    categories: List<Category>,
    regions: List<String>,
    onSave: (MapMarker) -> Unit,
    onDismiss: () -> Unit,
) {
    var title by remember { mutableStateOf(initial.title) }
    var description by remember { mutableStateOf(initial.description) }
    var categoryId by remember { mutableStateOf(initial.categoryId) }
    var region by remember { mutableStateOf(initial.region) }
    var found by remember { mutableStateOf(initial.found) }
    val category = categories.firstOrNull { it.id == categoryId }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (isNew) "Neuer Marker" else "Marker bearbeiten") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = title, onValueChange = { title = it },
                    label = { Text("Name") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                )
                Text("Kategorie", style = MaterialTheme.typography.labelMedium)
                var catOpen by remember { mutableStateOf(false) }
                Box {
                    OutlinedButton(onClick = { catOpen = true }, modifier = Modifier.fillMaxWidth()) {
                        CategoryIcon(category, 22.dp)
                        Spacer(Modifier.width(8.dp))
                        Text(category?.name ?: "Wählen", Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Icon(Icons.Filled.ArrowDropDown, null)
                    }
                    DropdownMenu(expanded = catOpen, onDismissRequest = { catOpen = false }) {
                        var lastGroup: String? = null
                        categories.forEach { c ->
                            if (c.group != lastGroup) {
                                if (lastGroup != null) HorizontalDivider()
                                Text(
                                    c.group, style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                )
                                lastGroup = c.group
                            }
                            DropdownMenuItem(
                                text = { Text(c.name) },
                                leadingIcon = { CategoryIcon(c, 24.dp) },
                                onClick = { categoryId = c.id; catOpen = false },
                            )
                        }
                    }
                }
                Text("Region", style = MaterialTheme.typography.labelMedium)
                var regionOpen by remember { mutableStateOf(false) }
                Box {
                    OutlinedButton(onClick = { regionOpen = true }, modifier = Modifier.fillMaxWidth()) {
                        Text(region.ifBlank { "Keine Region" }, Modifier.weight(1f))
                        Icon(Icons.Filled.ArrowDropDown, null)
                    }
                    DropdownMenu(expanded = regionOpen, onDismissRequest = { regionOpen = false }) {
                        DropdownMenuItem(text = { Text("Keine Region") }, onClick = { region = ""; regionOpen = false })
                        regions.forEach { r ->
                            DropdownMenuItem(text = { Text(r) }, onClick = { region = r; regionOpen = false })
                        }
                    }
                }
                OutlinedTextField(
                    value = description, onValueChange = { description = it },
                    label = { Text("Beschreibung / Notizen") }, minLines = 3, modifier = Modifier.fillMaxWidth(),
                )
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.clickable { found = !found }) {
                    Checkbox(checked = found, onCheckedChange = { found = it })
                    Text("Gefunden / erledigt")
                }
                Text(
                    String.format(Locale.ROOT, "Position: %.4f / %.4f", initial.x, initial.y),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = {
                onSave(
                    initial.copy(
                        title = title.trim().ifBlank { category?.name ?: "Marker" },
                        description = description.trim(),
                        categoryId = categoryId,
                        region = region,
                        found = found,
                    )
                )
            }) { Text("Speichern") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Abbrechen") } },
    )
}

@Composable
fun CategoryEditDialog(
    initial: Category?,
    groups: List<String>,
    markerCount: Int,
    onSave: (Category) -> Unit,
    onDelete: (() -> Unit)?,
    onDismiss: () -> Unit,
) {
    var name by remember { mutableStateOf(initial?.name ?: "") }
    var group by remember { mutableStateOf(initial?.group ?: "Eigene") }
    var icon by remember { mutableStateOf(initial?.icon ?: "📍") }
    var color by remember { mutableStateOf(initial?.color ?: Defaults.colorPresets.first()) }
    var confirmDelete by remember { mutableStateOf(false) }

    if (confirmDelete && onDelete != null) {
        ConfirmDialog(
            title = "Kategorie löschen?",
            text = if (markerCount > 0) "„$name“ und $markerCount Marker darin werden gelöscht." else "„$name“ wird gelöscht.",
            confirm = "Löschen",
            onConfirm = onDelete,
            onDismiss = { confirmDelete = false },
        )
        return
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (initial == null) "Neue Kategorie" else "Kategorie bearbeiten") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CategoryIcon(Category("preview", name, group, color, icon), 44.dp)
                    Spacer(Modifier.width(12.dp))
                    OutlinedTextField(
                        value = icon, onValueChange = { if (it.length <= 8) icon = it },
                        label = { Text("Symbol (Emoji)") }, singleLine = true, modifier = Modifier.weight(1f),
                    )
                }
                OutlinedTextField(
                    value = name, onValueChange = { name = it },
                    label = { Text("Name") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = group, onValueChange = { group = it },
                    label = { Text("Gruppe") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                )
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    groups.forEach { g -> FilterChip(selected = g == group, onClick = { group = g }, label = { Text(g) }) }
                }
                Text("Farbe", style = MaterialTheme.typography.labelMedium)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Defaults.colorPresets.chunked(8).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            row.forEach { c ->
                                Box(
                                    Modifier
                                        .size(26.dp)
                                        .clip(CircleShape)
                                        .background(Color(c))
                                        .border(if (c == color) 3.dp else 0.dp, Color.White, CircleShape)
                                        .clickable { color = c }
                                )
                            }
                        }
                    }
                }
                if (onDelete != null) {
                    Spacer(Modifier.height(4.dp))
                    TextButton(onClick = { confirmDelete = true }) {
                        Text("Kategorie löschen", color = MaterialTheme.colorScheme.error)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                enabled = name.isNotBlank(),
                onClick = {
                    onSave(
                        Category(
                            id = initial?.id ?: ("custom-" + UUID.randomUUID().toString().take(8)),
                            name = name.trim(),
                            group = group.trim().ifBlank { "Eigene" },
                            color = color,
                            icon = icon.trim().ifBlank { "📍" },
                        )
                    )
                },
            ) { Text("Speichern") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Abbrechen") } },
    )
}

@Composable
fun ConfirmDialog(
    title: String,
    text: String,
    confirm: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = {
            TextButton(onClick = { onConfirm(); onDismiss() }) {
                Text(confirm, color = MaterialTheme.colorScheme.error)
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Abbrechen") } },
    )
}
