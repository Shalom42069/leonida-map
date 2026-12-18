package de.marlon.leonidamap.ui

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Computer
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.OpenInBrowser
import androidx.compose.material.icons.filled.PhoneAndroid
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.foundation.layout.statusBarsPadding
import de.marlon.leonidamap.MapViewModel

const val IGN_URL = "https://www.ign.com/maps/gta-6/leonida"
private const val DESKTOP_UA =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

/** Hält die WebView über Tab-Wechsel hinweg am Leben (Login, Fortschritt, Scroll-Position). */
class IgnController(context: Context) {
    var progress by mutableIntStateOf(0)
        private set
    var canGoBack by mutableStateOf(false)
        private set
    var canGoForward by mutableStateOf(false)
        private set
    var title by mutableStateOf("IGN · Leonida")
        private set
    private var started = false
    private var desktop: Boolean? = null

    @SuppressLint("SetJavaScriptEnabled")
    val webView: WebView = WebView(context).apply {
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        setBackgroundColor(0xFF120B1E.toInt())
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.loadWithOverviewMode = true
        settings.useWideViewPort = true
        settings.setSupportZoom(true)
        settings.builtInZoomControls = true
        settings.displayZoomControls = false
        settings.mediaPlaybackRequiresUserGesture = true
        CookieManager.getInstance().setAcceptCookie(true)
        CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)

        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val uri = request.url
                val scheme = uri.scheme ?: return false
                if (scheme == "http" || scheme == "https") return false
                // intent:, mailto:, market: … an das System weitergeben
                return try {
                    val intent = if (scheme == "intent") Intent.parseUri(uri.toString(), Intent.URI_INTENT_SCHEME)
                    else Intent(Intent.ACTION_VIEW, uri)
                    view.context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                    true
                } catch (e: Exception) {
                    true
                }
            }

            override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
                updateNav(view)
            }

            override fun onPageFinished(view: WebView, url: String?) {
                updateNav(view)
                CookieManager.getInstance().flush()
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                updateNav(view)
            }
        }
        webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView, newProgress: Int) {
                this@IgnController.progress = newProgress
            }

            override fun onReceivedTitle(view: WebView, t: String?) {
                if (!t.isNullOrBlank()) this@IgnController.title = t
            }
        }
    }

    private fun updateNav(view: WebView) {
        canGoBack = view.canGoBack()
        canGoForward = view.canGoForward()
    }

    fun ensureStarted(desktopMode: Boolean) {
        if (desktop != desktopMode) {
            desktop = desktopMode
            webView.settings.userAgentString = if (desktopMode) DESKTOP_UA else null
            if (started) webView.reload()
        }
        if (!started) {
            started = true
            webView.loadUrl(IGN_URL)
        }
    }

    fun back() = webView.goBack()
    fun forward() = webView.goForward()
    fun reload() = webView.reload()
    fun home() = webView.loadUrl(IGN_URL)
    fun currentUrl(): String = webView.url ?: IGN_URL
}

@Composable
fun IgnScreen(
    vm: MapViewModel,
    controller: IgnController,
    fullscreen: Boolean,
    onFullscreen: (Boolean) -> Unit,
) {
    val desktop = vm.ignDesktop
    LaunchedEffect(desktop) { controller.ensureStarted(desktop) }
    DisposableEffect(Unit) {
        controller.webView.onResume()
        onDispose { controller.webView.onPause() }
    }
    BackHandler(enabled = controller.canGoBack) { controller.back() }

    Column(Modifier.fillMaxSize()) {
        if (!fullscreen) {
            Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = { controller.back() }, enabled = controller.canGoBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, "Zurück")
                    }
                    IconButton(onClick = { controller.forward() }, enabled = controller.canGoForward) {
                        Icon(Icons.AutoMirrored.Filled.ArrowForward, "Vor")
                    }
                    Text(
                        controller.title, Modifier.weight(1f).padding(horizontal = 4.dp),
                        maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleSmall,
                    )
                    IconButton(onClick = { controller.reload() }) { Icon(Icons.Filled.Refresh, "Neu laden") }
                    IconButton(onClick = { controller.home() }) { Icon(Icons.Filled.Home, "Leonida-Karte") }
                    IconButton(onClick = { vm.updateIgnDesktop(!desktop) }) {
                        Icon(if (desktop) Icons.Filled.Computer else Icons.Filled.PhoneAndroid, if (desktop) "Desktop-Ansicht" else "Mobile Ansicht")
                    }
                    val ctx = controller.webView.context
                    IconButton(onClick = {
                        try {
                            ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(controller.currentUrl())))
                        } catch (e: ActivityNotFoundException) {
                        }
                    }) { Icon(Icons.Filled.OpenInBrowser, "Im Browser öffnen") }
                    IconButton(onClick = { onFullscreen(true) }) { Icon(Icons.Filled.Fullscreen, "Vollbild") }
                }
            }
        }
        if (controller.progress in 1..99) {
            LinearProgressIndicator(progress = { controller.progress / 100f }, modifier = Modifier.fillMaxWidth().height(3.dp))
        }
        Box(Modifier.fillMaxSize()) {
            AndroidView(
                factory = {
                    (controller.webView.parent as? ViewGroup)?.removeView(controller.webView)
                    controller.webView
                },
                modifier = Modifier.fillMaxSize(),
            )
            if (fullscreen) {
                SmallFloatingActionButton(
                    onClick = { onFullscreen(false) },
                    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh.copy(alpha = 0.85f),
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .statusBarsPadding()
                        .padding(10.dp),
                ) { Icon(Icons.Filled.FullscreenExit, "Vollbild beenden") }
            }
        }
    }
}
