package de.marlon.leonidamap

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.util.Base64
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.ServiceWorkerClientCompat
import androidx.webkit.ServiceWorkerControllerCompat
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

/**
 * Hülle um Leonida Atlas (AGPL-3.0, github.com/navanem/gta6-leonida-atlas).
 * Die komplette Web-App liegt offline in assets/atlas und wird über
 * https://appassets.androidplatform.net/ ausgeliefert – so funktionieren
 * IndexedDB (Favoriten, Notizen, eigene Marker), Routing und der 3D-Modus.
 */
class MainActivity : ComponentActivity() {

    private lateinit var webView: WebView
    private lateinit var loader: WebViewAssetLoader
    private val updater by lazy { Updater(this) }
    private lateinit var ign: IgnOverlay

    private var fileCallback: ValueCallback<Array<Uri>>? = null
    private var pendingSave: ByteArray? = null

    private val pickFile = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        fileCallback?.onReceiveValue(uri?.let { arrayOf(it) })
        fileCallback = null
    }

    private val saveFile = registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        val bytes = pendingSave
        pendingSave = null
        if (uri == null || bytes == null) return@registerForActivityResult
        val ok = runCatching {
            contentResolver.openOutputStream(uri, "wt")?.use { it.write(bytes) } != null
        }.getOrDefault(false)
        toast(if (ok) "Backup gespeichert" else "Backup konnte nicht gespeichert werden")
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        )

        loader = WebViewAssetLoader.Builder()
            .setDomain(HOST)
            .addPathHandler("/", AtlasPathHandler(assets))
            .build()

        val root = FrameLayout(this).apply { setBackgroundColor(BG) }
        webView = WebView(this).apply { setBackgroundColor(BG) }
        root.addView(webView, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        setContentView(root)
        ign = IgnOverlay(this, root)

        // Inhalt nicht unter Statusleiste, Navigationsleiste, Kamera-Loch oder Tastatur
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val b = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
            )
            v.setPadding(b.left, b.top, b.right, b.bottom)
            WindowInsetsCompat.CONSUMED
        }

        with(webView.settings) {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mediaPlaybackRequiresUserGesture = true
            setSupportMultipleWindows(false)
            textZoom = 100
            // Rasterise slightly beyond the viewport: smoother panning at a small memory cost.
            offscreenPreRaster = true
        }
        CookieManager.getInstance().setAcceptCookie(true)
        webView.addJavascriptInterface(Bridge(), "AtlasAndroid")

        val docStart = WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)
        if (docStart) WebViewCompat.addDocumentStartJavaScript(webView, DOWNLOAD_PATCH, setOf("https://$HOST"))

        webView.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? =
                loader.shouldInterceptRequest(request.url)

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val url = request.url
                if (url.host == HOST) return false
                openExternal(url)
                return true
            }

            override fun onPageFinished(view: WebView, url: String?) {
                if (!docStart) view.evaluateJavascript(DOWNLOAD_PATCH, null)
            }
        }

        webView.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(
                view: WebView,
                callback: ValueCallback<Array<Uri>>,
                params: FileChooserParams,
            ): Boolean {
                fileCallback?.onReceiveValue(null)
                fileCallback = callback
                return try {
                    pickFile.launch(arrayOf("application/json", "text/plain", "*/*"))
                    true
                } catch (e: ActivityNotFoundException) {
                    fileCallback = null
                    false
                }
            }
        }

        // Normale (Nicht-Blob-)Downloads an den Browser geben
        webView.setDownloadListener { url, _, _, _, _ ->
            if (!url.startsWith("blob:")) openExternal(Uri.parse(url))
        }

        // Der Service Worker der Web-App lädt ebenfalls aus den App-Assets
        if (WebViewFeature.isFeatureSupported(WebViewFeature.SERVICE_WORKER_BASIC_USAGE) &&
            WebViewFeature.isFeatureSupported(WebViewFeature.SERVICE_WORKER_SHOULD_INTERCEPT_REQUEST)
        ) {
            ServiceWorkerControllerCompat.getInstance().setServiceWorkerClient(object : ServiceWorkerClientCompat() {
                override fun shouldInterceptRequest(request: WebResourceRequest): WebResourceResponse? =
                    loader.shouldInterceptRequest(request.url)
            })
        }

        // Back closes the topmost layer of the atlas first (popup, dialog, details, sidebar),
        // then navigates back, and only then leaves the app.
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (ign.handleBack()) return
                webView.evaluateJavascript("(window.__atlasBack ? window.__atlasBack() : false)") { result ->
                    if (result == "true") return@evaluateJavascript
                    if (webView.canGoBack()) webView.goBack() else finish()
                }
            }
        })

        if (savedInstanceState == null || webView.restoreState(savedInstanceState) == null) {
            webView.loadUrl("https://$HOST/")
        }

        if (savedInstanceState == null) updater.checkOnStart()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        webView.saveState(outState)
    }

    override fun onResume() {
        super.onResume()
        webView.onResume()
        updater.onResume()
    }

    override fun onPause() {
        webView.onPause()
        CookieManager.getInstance().flush()
        super.onPause()
    }

    override fun onDestroy() {
        ign.destroy()
        fileCallback?.onReceiveValue(null)
        fileCallback = null
        webView.destroy()
        super.onDestroy()
    }

    private fun openExternal(uri: Uri) {
        try {
            startActivity(Intent(Intent.ACTION_VIEW, uri))
        } catch (e: ActivityNotFoundException) {
            toast("Keine App zum Öffnen gefunden")
        }
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    /** Von der Web-App aufgerufen: Backups, Teilen und App-Updates. */
    private inner class Bridge {
        @JavascriptInterface
        fun appVersion(): String = BuildConfig.VERSION_NAME

        @JavascriptInterface
        fun updatesSupported(): Boolean = BuildConfig.UPDATES_ENABLED

        @JavascriptInterface
        fun isAutoUpdate(): Boolean = updater.autoCheck

        @JavascriptInterface
        fun setAutoUpdate(enabled: Boolean) {
            updater.autoCheck = enabled
        }

        @JavascriptInterface
        fun openIgn() {
            runOnUiThread { ign.show() }
        }

        @JavascriptInterface
        fun checkForUpdates() {
            runOnUiThread { updater.check(manual = true) }
        }

        @JavascriptInterface
        fun share(text: String) {
            runOnUiThread {
                val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
                try {
                    startActivity(Intent.createChooser(send, null))
                } catch (e: ActivityNotFoundException) {
                    toast("Keine App zum Teilen gefunden")
                }
            }
        }

        @JavascriptInterface
        fun saveFile(name: String, base64: String) {
            val bytes = runCatching { Base64.decode(base64, Base64.DEFAULT) }.getOrNull() ?: return
            runOnUiThread {
                pendingSave = bytes
                saveFile.launch(name.ifBlank { "leonida-atlas-backup.json" })
            }
        }
    }

    companion object {
        const val HOST = "appassets.androidplatform.net"
        private const val BG = 0xFF0F1E2A.toInt()

        /** Leitet Blob-Downloads (Backups) an die App weiter, weil die WebView sie selbst nicht speichern kann. */
        private val DOWNLOAD_PATCH = """
            (function () {
              if (window.__atlasAndroidPatched) return;
              window.__atlasAndroidPatched = true;
              var original = HTMLAnchorElement.prototype.click;
              HTMLAnchorElement.prototype.click = function () {
                if (this.download && this.href && this.href.indexOf('blob:') === 0 && window.AtlasAndroid) {
                  var name = this.download;
                  fetch(this.href).then(function (r) { return r.blob(); }).then(function (blob) {
                    var reader = new FileReader();
                    reader.onload = function () {
                      var s = String(reader.result);
                      window.AtlasAndroid.saveFile(name, s.substring(s.indexOf(',') + 1));
                    };
                    reader.readAsDataURL(blob);
                  });
                  return;
                }
                return original.apply(this, arguments);
              };
            })();
        """.trimIndent()
    }
}
