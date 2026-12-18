package de.marlon.leonidamap.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.CenterFocusStrong
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import de.marlon.leonidamap.MapViewModel
import de.marlon.leonidamap.Progress
import de.marlon.leonidamap.data.Category

@Composable
fun FilterContent(
    vm: MapViewModel,
    onEditCategory: (Category?) -> Unit,
) {
    val progress = vm.categoryProgress
    LazyColumn(
        Modifier
            .fillMaxWidth()
            .navigationBarsPadding(),
    ) {
        item {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 20.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Filter", style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                TextButton(onClick = { vm.showAll() }) { Text("Alle zeigen") }
                TextButton(onClick = { vm.hideAll() }) { Text("Keine") }
            }
        }
        item {
            Row(
                Modifier
                    .fillMaxWidth()
                    .clickable { vm.updateHideFound(!vm.hideFound) }
                    .padding(horizontal = 20.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Gefundene ausblenden", Modifier.weight(1f))
                Switch(checked = vm.hideFound, onCheckedChange = { vm.updateHideFound(it) })
            }
        }
        item {
            Text(
                "Region", style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.padding(start = 20.dp, top = 8.dp, bottom = 4.dp),
            )
            Row(
                Modifier
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                FilterChip(selected = vm.regionFilter == null, onClick = { vm.updateRegionFilter(null) }, label = { Text("Alle") })
                vm.regions.forEach { r ->
                    FilterChip(
                        selected = vm.regionFilter == r,
                        onClick = { vm.updateRegionFilter(if (vm.regionFilter == r) null else r) },
                        label = { Text(r) },
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            HorizontalDivider()
        }
        vm.groups.forEach { (group, cats) ->
            item {
                val visibleCount = cats.count { vm.isVisible(it.id) }
                val state = when (visibleCount) {
                    0 -> ToggleableState.Off
                    cats.size -> ToggleableState.On
                    else -> ToggleableState.Indeterminate
                }
                val gp = cats.fold(Progress(0, 0)) { acc, c ->
                    val p = progress[c.id] ?: Progress(0, 0)
                    Progress(acc.found + p.found, acc.total + p.total)
                }
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable { vm.setGroupVisible(group, state != ToggleableState.On) }
                        .padding(start = 8.dp, end = 20.dp, top = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TriStateCheckbox(state = state, onClick = { vm.setGroupVisible(group, state != ToggleableState.On) })
                    Text(
                        group, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.primary, modifier = Modifier.weight(1f),
                    )
                    Text("${gp.found}/${gp.total}", style = MaterialTheme.typography.labelMedium)
                }
            }
            items(cats) { c ->
                val p = progress[c.id] ?: Progress(0, 0)
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable { vm.toggleCategory(c.id) }
                        .padding(start = 24.dp, end = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(checked = vm.isVisible(c.id), onCheckedChange = { vm.toggleCategory(c.id) })
                    CategoryIcon(c, 28.dp)
                    Spacer(Modifier.width(10.dp))
                    Text(c.name, Modifier.weight(1f))
                    Text(
                        "${p.found}/${p.total}", style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    IconButton(onClick = { vm.showOnly(c.id) }) {
                        Icon(Icons.Filled.CenterFocusStrong, "Nur diese", Modifier.size(20.dp))
                    }
                    IconButton(onClick = { onEditCategory(c) }) {
                        Icon(Icons.Filled.Edit, "Bearbeiten", Modifier.size(20.dp))
                    }
                }
            }
        }
        item {
            FilledTonalButton(
                onClick = { onEditCategory(null) },
                modifier = Modifier.fillMaxWidth().padding(20.dp),
            ) {
                Icon(Icons.Filled.Add, null)
                Spacer(Modifier.width(8.dp))
                Text("Neue Kategorie")
            }
        }
    }
}
