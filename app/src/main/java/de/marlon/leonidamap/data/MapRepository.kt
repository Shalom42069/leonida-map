package de.marlon.leonidamap.data

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import java.io.File
import kotlin.math.max

class MapRepository(private val context: Context) {
    private val dataFile = File(context.filesDir, "leonida.json")
    private val imageFile = File(context.filesDir, "map_image")

    fun load(): MapData {
        if (!dataFile.exists()) return MapData(Defaults.categories, emptyList())
        return try {
            MapJson.decode(dataFile.readText())
        } catch (e: Exception) {
            MapData(Defaults.categories, emptyList())
        }
    }

    @Synchronized
    fun save(data: MapData) {
        val tmp = File(dataFile.path + ".tmp")
        tmp.writeText(MapJson.encode(data))
        if (!tmp.renameTo(dataFile)) {
            dataFile.writeText(tmp.readText())
            tmp.delete()
        }
    }

    fun readText(uri: Uri): String? =
        context.contentResolver.openInputStream(uri)?.use { it.readBytes().toString(Charsets.UTF_8) }

    fun writeText(uri: Uri, text: String): Boolean =
        context.contentResolver.openOutputStream(uri, "wt")?.use {
            it.write(text.toByteArray(Charsets.UTF_8)); true
        } ?: false

    fun importImage(uri: Uri): Boolean {
        val tmp = File(context.filesDir, "map_image.tmp")
        val ok = context.contentResolver.openInputStream(uri)?.use { input ->
            tmp.outputStream().use { input.copyTo(it) }
            true
        } ?: false
        if (!ok) return false
        val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(tmp.path, opts)
        if (opts.outWidth <= 0 || opts.outHeight <= 0) {
            tmp.delete(); return false
        }
        imageFile.delete()
        return tmp.renameTo(imageFile)
    }

    fun hasImage() = imageFile.exists()

    fun deleteImage() {
        imageFile.delete()
    }

    /** Original-Abmessungen des importierten Bildes. */
    fun imageSize(): Pair<Int, Int>? {
        if (!imageFile.exists()) return null
        val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(imageFile.path, opts)
        return if (opts.outWidth > 0) opts.outWidth to opts.outHeight else null
    }

    /** Lädt das Kartenbild, bei Bedarf verkleinert (längste Kante ≤ [maxEdge]). */
    fun loadImage(maxEdge: Int = 4096): Bitmap? {
        val (w, h) = imageSize() ?: return null
        var sample = 1
        while (max(w, h) / sample > maxEdge) sample *= 2
        val opts = BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        return try {
            BitmapFactory.decodeFile(imageFile.path, opts)
        } catch (e: OutOfMemoryError) {
            BitmapFactory.decodeFile(imageFile.path, BitmapFactory.Options().apply {
                inSampleSize = sample * 2
                inPreferredConfig = Bitmap.Config.RGB_565
            })
        }
    }
}
