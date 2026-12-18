package de.marlon.leonidamap

import android.app.Activity
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Checklist
import androidx.compose.material.icons.filled.Map
import androidx.compose.material.icons.filled.Public
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import de.marlon.leonidamap.ui.DataScreen
import de.marlon.leonidamap.ui.IgnController
import de.marlon.leonidamap.ui.IgnScreen
import de.marlon.leonidamap.ui.LeonidaTheme
import de.marlon.leonidamap.ui.MapCamera
import de.marlon.leonidamap.ui.MapScreen
import de.marlon.leonidamap.ui.ProgressScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { LeonidaTheme { App() } }
    }
}

enum class Tab(val label: String, val icon: ImageVector) {
    MAP("Karte", Icons.Filled.Map),
    IGN("IGN-Karte", Icons.Filled.Public),
    PROGRESS("Fortschritt", Icons.Filled.Checklist),
    DATA("Daten", Icons.Filled.Tune),
}

@Composable
fun App(vm: MapViewModel = viewModel()) {
    val context = LocalContext.current
    var tab by rememberSaveable { mutableStateOf(Tab.MAP) }
    var fullscreen by rememberSaveable { mutableStateOf(false) }
    val camera = remember { MapCamera() }
    val ign = remember { IgnController(context) }
    val snackbar = remember { SnackbarHostState() }

    LaunchedEffect(vm.message) {
        val msg = vm.message ?: return@LaunchedEffect
        vm.message = null
        snackbar.showSnackbar(msg)
    }

    LaunchedEffect(fullscreen) {
        val window = (context as? Activity)?.window ?: return@LaunchedEffect
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        if (fullscreen) {
            controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        } else {
            controller.show(WindowInsetsCompat.Type.systemBars())
        }
    }
    BackHandler(enabled = fullscreen) { fullscreen = false }
    BackHandler(enabled = !fullscreen && tab != Tab.MAP && !(tab == Tab.IGN && ign.canGoBack)) { tab = Tab.MAP }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        snackbarHost = { SnackbarHost(snackbar) },
        bottomBar = {
            if (!fullscreen) {
                NavigationBar(containerColor = MaterialTheme.colorScheme.surfaceContainer) {
                    Tab.entries.forEach { t ->
                        NavigationBarItem(
                            selected = tab == t,
                            onClick = { tab = t },
                            icon = { Icon(t.icon, null) },
                            label = { Text(t.label) },
                        )
                    }
                }
            }
        },
    ) { padding ->
        Box(
            Modifier
                .fillMaxSize()
                .padding(if (fullscreen) PaddingValues() else padding)
        ) {
            when (tab) {
                Tab.MAP -> MapScreen(vm, camera, fullscreen, { fullscreen = it }, onOpenData = { tab = Tab.DATA })
                Tab.IGN -> IgnScreen(vm, ign, fullscreen) { fullscreen = it }
                Tab.PROGRESS -> ProgressScreen(vm)
                Tab.DATA -> DataScreen(vm)
            }
        }
    }
}
