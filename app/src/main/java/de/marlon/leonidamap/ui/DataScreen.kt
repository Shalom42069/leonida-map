package de.marlon.leonidamap.ui

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.Image
import androidx.compose.material.icons.filled.Upload
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import de.marlon.leonidamap.MapViewModel

@Composable
fun DataScreen(vm: MapViewModel) {
    var pendingImport by remember { mutableStateOf<Uri?>(null) }
    var confirm by remember { mutableStateOf<String?>(null) }

    val imagePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.importImage(uri)
    }
    val exporter = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) vm.exportTo(uri)
    }
    val importer = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) pendingImport = uri
    }

    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Section("Kartenbild") {
                Text(
                    vm.imageInfo ?: "Kein Bild importiert – die Karte zeigt ein Raster.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    "Nimm ein Bild der Leonida-Karte, z. B. einen Screenshot der Ingame-Karte. Marker werden relativ zur Bildgröße gespeichert – ein neues Bild mit gleichem Ausschnitt passt also weiterhin. Große Bilder werden auf max. 4096 px verkleinert.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Button(onClick = { imagePicker.launch(arrayOf("image/*")) }, enabled = !vm.imageLoading) {
                        Icon(Icons.Filled.Image, null)
                        Spacer(Modifier.width(8.dp))
                        Text(if (vm.mapImage == null) "Bild importieren" else "Bild ersetzen")
                    }
                    if (vm.mapImage != null) OutlinedButton(onClick = { confirm = "image" }) { Text("Entfernen") }
                    if (vm.imageLoading) CircularProgressIndicator(Modifier.padding(start = 4.dp))
                }
            }
        }

        item {
            Section("Marker-Daten") {
                Text(
                    "${vm.data.markers.size} Marker in ${vm.data.categories.size} Kategorien",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    "Export/Import als JSON – zum Sichern, zum Übertragen auf ein anderes Gerät oder zum Teilen von Marker-Sammlungen mit Freunden.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilledTonalButton(onClick = { exporter.launch("leonida-map.json") }) {
                        Icon(Icons.Filled.Upload, null)
                        Spacer(Modifier.width(8.dp))
                        Text("Exportieren")
                    }
                    FilledTonalButton(onClick = { importer.launch(arrayOf("application/json", "text/plain", "*/*")) }) {
                        Icon(Icons.Filled.Download, null)
                        Spacer(Modifier.width(8.dp))
                        Text("Importieren")
                    }
                }
            }
        }

        item {
            Section("Darstellung") {
                Text("Markergröße: ${vm.markerSize.toInt()} dp", style = MaterialTheme.typography.bodyMedium)
                Slider(value = vm.markerSize, onValueChange = { vm.updateMarkerSize(it) }, valueRange = 10f..26f)
                SwitchRow("Namen beim Hineinzoomen anzeigen", vm.showLabels) { vm.updateShowLabels(it) }
                SwitchRow("Nahe Marker zusammenfassen (Cluster)", vm.cluster) { vm.updateCluster(it) }
                SwitchRow("IGN-Tab in Desktop-Ansicht laden", vm.ignDesktop) { vm.updateIgnDesktop(it) }
            }
        }

        item {
            Section("Kategorien") {
                Text(
                    "Kategorien bearbeitest du im Filter-Menü der Karte (Stift-Symbol) – dort kannst du auch neue anlegen.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedButton(onClick = { confirm = "categories" }) { Text("Standard-Kategorien wiederherstellen") }
            }
        }

        item {
            Section("Zurücksetzen") {
                OutlinedButton(onClick = { confirm = "progress" }) { Text("Fortschritt zurücksetzen") }
                OutlinedButton(onClick = { confirm = "markers" }) {
                    Text("Alle Marker löschen", color = MaterialTheme.colorScheme.error)
                }
            }
        }

        item {
            Text(
                "Leonida Map · eigene Marker, eigene Karte. Der IGN-Tab zeigt die Original-Karte von ign.com mit allen dortigen Filtern; Login und Fortschritt dort bleiben in der App gespeichert.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(4.dp),
            )
        }
    }

    pendingImport?.let { uri ->
        AlertDialog(
            onDismissRequest = { pendingImport = null },
            title = { Text("Marker importieren") },
            text = { Text("Sollen die Marker zu deinen bestehenden hinzugefügt werden, oder alles ersetzen?") },
            confirmButton = {
                TextButton(onClick = { vm.importFrom(uri, replace = false); pendingImport = null }) { Text("Hinzufügen") }
            },
            dismissButton = {
                TextButton(onClick = { vm.importFrom(uri, replace = true); pendingImport = null }) {
                    Text("Ersetzen", color = MaterialTheme.colorScheme.error)
                }
            },
        )
    }

    when (confirm) {
        "image" -> ConfirmDialog("Kartenbild entfernen?", "Die Marker bleiben erhalten.", "Entfernen", { vm.removeImage() }, { confirm = null })
        "categories" -> ConfirmDialog(
            "Standard-Kategorien wiederherstellen?",
            "Geänderte Standard-Kategorien werden zurückgesetzt. Eigene Kategorien mit Markern bleiben.",
            "Wiederherstellen", { vm.resetCategories() }, { confirm = null },
        )
        "progress" -> ConfirmDialog("Fortschritt zurücksetzen?", "Alle Marker gelten wieder als nicht gefunden.", "Zurücksetzen", { vm.resetProgress() }, { confirm = null })
        "markers" -> ConfirmDialog("Alle Marker löschen?", "Das kann nicht rückgängig gemacht werden. Exportiere vorher eine Sicherung.", "Löschen", { vm.deleteAllMarkers() }, { confirm = null })
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Card(
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
    ) {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            content()
        }
    }
}

@Composable
private fun SwitchRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable { onChange(!checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        Switch(checked = checked, onCheckedChange = onChange)
    }
}
