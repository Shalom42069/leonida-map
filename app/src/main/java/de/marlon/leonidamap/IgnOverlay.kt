package de.marlon.leonidamap

import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.ComponentActivity

/**
 * IGN's online GTA 6 map (weapons, vehicles, collectibles with IGN's own filters) in a second
 * WebView on top of the atlas. Created on first use and kept alive, so the IGN login,
 * progress and position survive switching back and forth.
 */
class IgnOverlay(private val activity: ComponentActivity, private val host: FrameLayout) {

    private var root: LinearLayout? = null
    private var web: WebView? = null
    private var progress: ProgressBar? = null

    val isShowing: Boolean get() = root?.visibility == View.VISIBLE

    fun show() {
        val view = root ?: build().also { root = it }
        view.visibility = View.VISIBLE
        view.bringToFront()
        web?.onResume()
    }

    fun hide() {
        root?.visibility = View.GONE
        web?.onPause()
        CookieManager.getInstance().flush()
    }

    /** Back inside the IGN page first, then back to the atlas. */
    fun handleBack(): Boolean {
        if (!isShowing) return false
        val page = web
        if (page != null && page.canGoBack()) page.goBack() else hide()
        return true
    }

    fun destroy() {
        web?.destroy()
        web = null
    }

    private fun dp(value: Int) =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), activity.resources.displayMetrics).toInt()

    private fun barButton(text: String, description: String, onClick: () -> Unit) =
        TextView(activity).apply {
            this.text = text
            contentDescription = description
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            gravity = Gravity.CENTER
            minWidth = dp(48)
            minimumHeight = dp(48)
            setPadding(dp(12), 0, dp(12), 0)
            isClickable = true
            isFocusable = true
            val outValue = TypedValue()
            activity.theme.resolveAttribute(android.R.attr.selectableItemBackground, outValue, true)
            setBackgroundResource(outValue.resourceId)
            setOnClickListener { onClick() }
        }

    @SuppressLint("SetJavaScriptEnabled")
    private fun build(): LinearLayout {
        val bar = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(0xFF0B202C.toInt())
        }
        val title = TextView(activity).apply {
            text = activity.getString(R.string.ign_title)
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            typeface = Typeface.DEFAULT_BOLD
            maxLines = 1
        }
        val webView = WebView(activity).apply {
            setBackgroundColor(0xFF0F1E2A.toInt())
            with(settings) {
                javaScriptEnabled = true
                domStorageEnabled = true
                loadWithOverviewMode = true
                useWideViewPort = true
                setSupportMultipleWindows(false)
                mediaPlaybackRequiresUserGesture = true
            }
            CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                    val scheme = request.url.scheme ?: return false
                    if (scheme == "http" || scheme == "https") return false
                    return try {
                        val intent = if (scheme == "intent") Intent.parseUri(request.url.toString(), Intent.URI_INTENT_SCHEME)
                        else Intent(Intent.ACTION_VIEW, request.url)
                        activity.startActivity(intent)
                        true
                    } catch (e: Exception) {
                        true
                    }
                }
            }
            webChromeClient = object : WebChromeClient() {
                override fun onProgressChanged(view: WebView, newProgress: Int) {
                    val bar = this@IgnOverlay.progress ?: return
                    bar.progress = newProgress
                    bar.visibility = if (newProgress in 1..99) View.VISIBLE else View.GONE
                }
            }
            loadUrl(IGN_URL)
        }
        web = webView
        bar.addView(barButton("←  " + activity.getString(R.string.ign_back_to_atlas), activity.getString(R.string.ign_back_to_atlas)) { hide() })
        bar.addView(title, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        bar.addView(barButton("⟳", activity.getString(R.string.ign_reload)) { webView.reload() })
        bar.addView(barButton("↗", activity.getString(R.string.ign_open_browser)) {
            try {
                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(webView.url ?: IGN_URL)))
            } catch (e: Exception) {
                /* no browser */
            }
        })
        val bar2 = ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            visibility = View.GONE
        }
        progress = bar2
        val column = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(0xFF0F1E2A.toInt())
            isClickable = true // swallow touches so they never reach the atlas below
            addView(bar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(52)))
            addView(bar2, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(3)))
            addView(webView, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        }
        host.addView(column, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        return column
    }

    companion object {
        const val IGN_URL = "https://www.ign.com/maps/gta-6/leonida"
    }
}
