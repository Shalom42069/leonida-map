package de.marlon.leonidamap

import android.content.res.AssetManager
import android.net.Uri
import android.webkit.WebResourceResponse
import androidx.webkit.WebViewAssetLoader
import java.io.ByteArrayInputStream
import java.io.IOException

/**
 * Liefert die gebaute Web-App aus assets/atlas aus – wie ein statischer Webserver:
 * Ordner → index.html, unbekannte Routen ohne Dateiendung → index.html (SPA).
 */
class AtlasPathHandler(private val assets: AssetManager) : WebViewAssetLoader.PathHandler {

    override fun handle(path: String): WebResourceResponse {
        val clean = Uri.decode(path.substringBefore('?').substringBefore('#')).trimStart('/')
        if (clean.contains("..")) return notFound()
        val lastSegment = clean.substringAfterLast('/')
        val hasExtension = lastSegment.contains('.')

        val candidates = when {
            clean.isEmpty() || clean.endsWith("/") -> listOf(clean + "index.html")
            hasExtension -> listOf(clean)
            else -> listOf("$clean/index.html", "index.html")
        }
        for (c in candidates) open(c)?.let { return it }
        return notFound()
    }

    private fun open(relative: String): WebResourceResponse? = try {
        val stream = assets.open("$ROOT/$relative")
        WebResourceResponse(mimeType(relative), if (isText(relative)) "utf-8" else null, stream).apply {
            // Hashed build assets and tiles never change within an APK version.
            responseHeaders = mapOf(
                "Cache-Control" to if (relative.startsWith("assets/")) "max-age=31536000, immutable" else "no-cache",
            )
        }
    } catch (e: IOException) {
        null
    }

    private fun notFound() = WebResourceResponse(
        "text/plain", "utf-8", 404, "Not Found", emptyMap(), ByteArrayInputStream(ByteArray(0)),
    )

    private fun isText(p: String) = when (p.substringAfterLast('.').lowercase()) {
        "html", "js", "mjs", "css", "json", "txt", "svg", "md" -> true
        else -> false
    }

    private fun mimeType(p: String) = when (p.substringAfterLast('.').lowercase()) {
        "html" -> "text/html"
        "js", "mjs" -> "text/javascript"
        "css" -> "text/css"
        "json", "webmanifest" -> "application/json"
        "svg" -> "image/svg+xml"
        "png" -> "image/png"
        "jpg", "jpeg" -> "image/jpeg"
        "webp" -> "image/webp"
        "woff2" -> "font/woff2"
        "woff" -> "font/woff"
        "txt", "md" -> "text/plain"
        "glb" -> "model/gltf-binary"
        "wasm" -> "application/wasm"
        else -> "application/octet-stream"
    }

    companion object {
        const val ROOT = "atlas"
    }
}
