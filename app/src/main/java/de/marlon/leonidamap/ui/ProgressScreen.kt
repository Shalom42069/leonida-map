package de.marlon.leonidamap.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import de.marlon.leonidamap.MapViewModel
import de.marlon.leonidamap.Progress
import de.marlon.leonidamap.data.Category

@Composable
fun ProgressScreen(vm: MapViewModel) {
    val total = vm.totalProgress
    val catProgress = vm.categoryProgress
    var confirmReset by remember { mutableStateOf(false) }

    val regionProgress = remember(vm.data) {
        vm.data.markers.groupBy { it.region.ifBlank { "Ohne Region" } }
            .mapValues { (_, list) -> Progress(list.count { it.found }, list.size) }
            .toList()
            .sortedByDescending { it.second.total }
    }

    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Card(
                shape = RoundedCornerShape(24.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer),
            ) {
                Column(Modifier.fillMaxWidth().padding(20.dp)) {
                    Text("Gesamtfortschritt", style = MaterialTheme.typography.titleMedium)
                    Text("${total.percent} %", style = MaterialTheme.typography.displayMedium, fontWeight = FontWeight.Bold)
                    LinearProgressIndicator(
                        progress = { total.fraction },
                        strokeCap = StrokeCap.Round,
                        modifier = Modifier.fillMaxWidth().height(10.dp),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text("${total.found} von ${total.total} Markern gefunden", style = MaterialTheme.typography.bodyMedium)
                }
            }
        }

        if (total.total == 0) {
            item {
                Text(
                    "Noch keine Marker. Setze auf der Karte Marker (lange drücken) oder importiere eine Marker-Datei unter „Daten“.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        if (regionProgress.isNotEmpty()) {
            item { SectionTitle("Regionen") }
            item {
                SectionCard {
                    regionProgress.forEach { (name, p) -> ProgressRow(name, null, p) }
                }
            }
        }

        vm.groups.forEach { (group, cats) ->
            val withMarkers = cats.filter { (catProgress[it.id]?.total ?: 0) > 0 }
            if (withMarkers.isNotEmpty()) {
                item { SectionTitle(group) }
                item {
                    SectionCard {
                        withMarkers.forEach { c -> ProgressRow(c.name, c, catProgress[c.id] ?: Progress(0, 0)) }
                    }
                }
            }
        }

        if (total.total > 0) {
            item {
                OutlinedButton(onClick = { confirmReset = true }, modifier = Modifier.fillMaxWidth()) {
                    Text("Fortschritt zurücksetzen")
                }
            }
        }
    }

    if (confirmReset) {
        ConfirmDialog(
            title = "Fortschritt zurücksetzen?",
            text = "Alle Marker werden wieder als „nicht gefunden“ markiert. Die Marker selbst bleiben erhalten.",
            confirm = "Zurücksetzen",
            onConfirm = { vm.resetProgress() },
            onDismiss = { confirmReset = false },
        )
    }
}

@Composable
private fun SectionTitle(text: String) {
    Text(
        text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary,
        fontWeight = FontWeight.Bold, modifier = Modifier.padding(top = 4.dp, start = 4.dp),
    )
}

@Composable
private fun SectionCard(content: @Composable () -> Unit) {
    Card(
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
    ) {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            content()
        }
    }
}

@Composable
private fun ProgressRow(name: String, category: Category?, p: Progress) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (category != null) {
            CategoryIcon(category, 30.dp)
            Spacer(Modifier.width(10.dp))
        }
        Column(Modifier.weight(1f)) {
            Row {
                Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                Text("${p.found}/${p.total}", style = MaterialTheme.typography.labelMedium)
            }
            Spacer(Modifier.height(4.dp))
            LinearProgressIndicator(
                progress = { p.fraction },
                strokeCap = StrokeCap.Round,
                modifier = Modifier.fillMaxWidth().height(6.dp),
            )
        }
    }
}
