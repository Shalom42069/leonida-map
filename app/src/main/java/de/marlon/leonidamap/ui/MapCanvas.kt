package de.marlon.leonidamap.ui

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import de.marlon.leonidamap.data.Category
import de.marlon.leonidamap.data.MapMarker
import kotlinx.coroutines.launch
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Kamera der Karte: Weltkoordinaten = Pixel des (geladenen) Kartenbilds. */
@Stable
class MapCamera {
    var scale by mutableFloatStateOf(1f)
        private set
    var offset by mutableStateOf(Offset.Zero)
        private set
    var viewSize by mutableStateOf(Size.Zero)
        private set
    var worldW by mutableFloatStateOf(DEFAULT_WORLD)
        private set
    var worldH by mutableFloatStateOf(DEFAULT_WORLD)
        private set
    private var needsFit = true

    val fitScale: Float
        get() = if (viewSize.width <= 0f || viewSize.height <= 0f) 1f
        else min(viewSize.width / worldW, viewSize.height / worldH)
    val minScale: Float get() = fitScale * 0.6f
    val maxScale: Float get() = max(fitScale * 40f, 3f)
    val viewCenter: Offset get() = Offset(viewSize.width / 2f, viewSize.height / 2f)

    fun setWorld(w: Float, h: Float) {
        if (w != worldW || h != worldH) {
            worldW = w; worldH = h; needsFit = true
            if (viewSize.width > 0f) fit()
        }
    }

    fun onViewSize(s: Size) {
        if (s == viewSize) return
        val first = viewSize.width <= 0f
        val oldCenter = if (!first) screenToWorld(viewCenter) else null
        viewSize = s
        if (needsFit || first || oldCenter == null) fit() else {
            offset = viewCenter - oldCenter * scale
            clamp()
        }
    }

    fun fit() {
        scale = fitScale
        offset = Offset((viewSize.width - worldW * scale) / 2f, (viewSize.height - worldH * scale) / 2f)
        needsFit = false
    }

    fun transform(centroid: Offset, pan: Offset, zoom: Float) {
        val ns = (scale * zoom).coerceIn(minScale, maxScale)
        val f = ns / scale
        offset = centroid - (centroid - offset) * f + pan
        scale = ns
        clamp()
    }

    private fun clamp() {
        val w = worldW * scale
        val h = worldH * scale
        val mx = viewSize.width * 0.5f
        val my = viewSize.height * 0.5f
        offset = Offset(offset.x.coerceIn(mx - w, mx), offset.y.coerceIn(my - h, my))
    }

    fun worldToScreen(wx: Float, wy: Float) = Offset(wx * scale + offset.x, wy * scale + offset.y)
    fun screenToWorld(p: Offset) = Offset((p.x - offset.x) / scale, (p.y - offset.y) / scale)
    fun normToScreen(nx: Float, ny: Float) = worldToScreen(nx * worldW, ny * worldH)

    /** Sanfter Flug zu einem Weltpunkt (Zoom logarithmisch interpoliert). */
    suspend fun flyTo(world: Offset, targetScale: Float, durationMs: Int = 550) {
        val s0 = scale
        val c0 = screenToWorld(viewCenter)
        val s1 = targetScale.coerceIn(minScale, maxScale)
        animate(0f, 1f, animationSpec = tween(durationMs)) { t, _ ->
            val s = exp(ln(s0) + (ln(s1) - ln(s0)) * t)
            val c = Offset(c0.x + (world.x - c0.x) * t, c0.y + (world.y - c0.y) * t)
            scale = s
            offset = viewCenter - c * s
        }
        clamp()
    }

    suspend fun flyToNorm(nx: Float, ny: Float, targetScale: Float) =
        flyTo(Offset(nx * worldW, ny * worldH), targetScale)

    suspend fun zoomBy(factor: Float, focus: Offset = viewCenter) {
        val s0 = scale
        val s1 = (scale * factor).coerceIn(minScale, maxScale)
        val w = screenToWorld(focus)
        animate(0f, 1f, animationSpec = tween(250)) { t, _ ->
            val s = s0 + (s1 - s0) * t
            scale = s
            offset = focus - w * s
        }
        clamp()
    }

    suspend fun animateFit() = flyTo(Offset(worldW / 2f, worldH / 2f), fitScale)

    companion object {
        const val DEFAULT_WORLD = 4096f
    }
}

sealed interface RenderItem {
    val pos: Offset
}

data class MarkerItem(val marker: MapMarker, override val pos: Offset) : RenderItem
data class ClusterItem(val markers: List<MapMarker>, override val pos: Offset) : RenderItem

/** Sichtbare Marker berechnen und (optional) in Welt-Rastern zusammenfassen. */
fun layoutItems(
    markers: List<MapMarker>,
    camera: MapCamera,
    cluster: Boolean,
    cellPx: Float,
    marginPx: Float,
    selectedId: String?,
): List<RenderItem> {
    val vw = camera.viewSize.width
    val vh = camera.viewSize.height
    val onScreen = ArrayList<MarkerItem>(markers.size)
    var selected: MarkerItem? = null
    for (m in markers) {
        val p = camera.normToScreen(m.x, m.y)
        if (p.x < -marginPx || p.y < -marginPx || p.x > vw + marginPx || p.y > vh + marginPx) continue
        val item = MarkerItem(m, p)
        if (m.id == selectedId) selected = item else onScreen.add(item)
    }
    val result: List<RenderItem> =
        if (!cluster || camera.scale >= camera.maxScale * 0.6f || onScreen.size < 2) onScreen
        else {
            val cellWorld = cellPx / camera.scale
            val buckets = LinkedHashMap<Long, MutableList<MarkerItem>>()
            for (item in onScreen) {
                val gx = floor(item.marker.x * camera.worldW / cellWorld).toLong()
                val gy = floor(item.marker.y * camera.worldH / cellWorld).toLong()
                val key = (gx shl 32) xor (gy and 0xffffffffL)
                buckets.getOrPut(key) { ArrayList() }.add(item)
            }
            buckets.values.map { list ->
                if (list.size == 1) list[0]
                else ClusterItem(
                    list.map { it.marker },
                    Offset(
                        list.sumOf { it.pos.x.toDouble() }.toFloat() / list.size,
                        list.sumOf { it.pos.y.toDouble() }.toFloat() / list.size,
                    ),
                )
            }
        }
    return if (selected != null) result + selected else result
}

@Composable
fun MapCanvas(
    image: ImageBitmap?,
    markers: List<MapMarker>,
    categories: Map<String, Category>,
    selectedId: String?,
    markerSizeDp: Float,
    showLabels: Boolean,
    cluster: Boolean,
    camera: MapCamera,
    onTapMarker: (MapMarker) -> Unit,
    onTapEmpty: () -> Unit,
    onLongPress: (Float, Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val radius = with(density) { markerSizeDp.dp.toPx() }
    val scope = rememberCoroutineScope()

    val markersState = rememberUpdatedState(markers)
    val selectedState = rememberUpdatedState(selectedId)
    val clusterState = rememberUpdatedState(cluster)
    val radiusState = rememberUpdatedState(radius)
    val tapMarker = rememberUpdatedState(onTapMarker)
    val tapEmpty = rememberUpdatedState(onTapEmpty)
    val longPress = rememberUpdatedState(onLongPress)

    val iconPaint = remember { Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER } }
    val labelPaint = remember {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            textAlign = Paint.Align.CENTER
            color = android.graphics.Color.WHITE
            typeface = Typeface.DEFAULT_BOLD
            setShadowLayer(5f, 0f, 1.5f, android.graphics.Color.BLACK)
        }
    }
    val boldPaint = remember {
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            textAlign = Paint.Align.CENTER
            color = android.graphics.Color.WHITE
            typeface = Typeface.DEFAULT_BOLD
        }
    }

    Canvas(
        modifier
            .fillMaxSize()
            .clipToBounds()
            .onSizeChanged { camera.onViewSize(Size(it.width.toFloat(), it.height.toFloat())) }
            .pointerInput(Unit) {
                detectTransformGestures { centroid, pan, zoom, _ -> camera.transform(centroid, pan, zoom) }
            }
            .pointerInput(Unit) {
                detectTapGestures(
                    onDoubleTap = { p -> scope.launch { camera.zoomBy(2f, p) } },
                    onLongPress = { p ->
                        val w = camera.screenToWorld(p)
                        val nx = w.x / camera.worldW
                        val ny = w.y / camera.worldH
                        if (nx in 0f..1f && ny in 0f..1f) longPress.value(nx, ny)
                    },
                    onTap = { p ->
                        val r = radiusState.value
                        val items = layoutItems(
                            markersState.value, camera, clusterState.value, r * 3.2f, r * 2f, selectedState.value,
                        )
                        val hit = items
                            .minByOrNull { (it.pos - p).getDistance() }
                            ?.takeIf { (it.pos - p).getDistance() <= r * 1.7f + 10f }
                        when (hit) {
                            is MarkerItem -> tapMarker.value(hit.marker)
                            is ClusterItem -> scope.launch {
                                camera.flyTo(camera.screenToWorld(hit.pos), camera.scale * 2.5f, 380)
                            }
                            null -> tapEmpty.value()
                        }
                    },
                )
            }
    ) {
        drawRect(Color(0xFF0B1626))
        val dstOff = IntOffset(camera.offset.x.roundToInt(), camera.offset.y.roundToInt())
        val dstSize = IntSize(
            (camera.worldW * camera.scale).roundToInt().coerceAtLeast(1),
            (camera.worldH * camera.scale).roundToInt().coerceAtLeast(1),
        )
        if (image != null) {
            drawImage(
                image,
                srcOffset = IntOffset.Zero,
                srcSize = IntSize(image.width, image.height),
                dstOffset = dstOff,
                dstSize = dstSize,
                filterQuality = if (camera.scale > 2.5f) FilterQuality.None else FilterQuality.Low,
            )
        } else {
            drawPlaceholder(camera)
        }

        val items = layoutItems(markers, camera, cluster, radius * 3.2f, radius * 2f, selectedId)
        val labels = showLabels && camera.scale >= camera.fitScale * 2.5f
        for (item in items) {
            when (item) {
                is ClusterItem -> drawCluster(item, radius, boldPaint)
                is MarkerItem -> drawMarker(
                    item.marker, item.pos, categories[item.marker.categoryId], radius,
                    selected = item.marker.id == selectedId,
                    label = labels || item.marker.id == selectedId,
                    iconPaint = iconPaint, labelPaint = labelPaint, boldPaint = boldPaint,
                )
            }
        }
    }
}

private fun DrawScope.drawPlaceholder(camera: MapCamera) {
    val tl = camera.worldToScreen(0f, 0f)
    val br = camera.worldToScreen(camera.worldW, camera.worldH)
    drawRect(Color(0xFF13233A), topLeft = tl, size = Size(br.x - tl.x, br.y - tl.y))
    val step = 256f
    var i = 0
    var x = 0f
    while (x <= camera.worldW) {
        val sx = camera.worldToScreen(x, 0f).x
        drawLine(Color.White.copy(alpha = if (i % 4 == 0) 0.13f else 0.05f), Offset(sx, tl.y), Offset(sx, br.y), 1f)
        x += step; i++
    }
    i = 0
    var y = 0f
    while (y <= camera.worldH) {
        val sy = camera.worldToScreen(0f, y).y
        drawLine(Color.White.copy(alpha = if (i % 4 == 0) 0.13f else 0.05f), Offset(tl.x, sy), Offset(br.x, sy), 1f)
        y += step; i++
    }
    drawRect(ViceePink.copy(alpha = 0.6f), topLeft = tl, size = Size(br.x - tl.x, br.y - tl.y), style = Stroke(3f))
}

private fun DrawScope.drawCluster(item: ClusterItem, r: Float, paint: Paint) {
    val rr = r * (1.1f + min(0.7f, ln(item.markers.size.toFloat()) * 0.15f))
    val c = item.pos
    drawCircle(ViceePink.copy(alpha = 0.25f), rr * 1.5f, c)
    drawCircle(Color.Black.copy(alpha = 0.35f), rr + 1.5f, c + Offset(0f, rr * 0.15f))
    drawCircle(ViceePink, rr, c)
    drawCircle(Color.White, rr, c, style = Stroke(rr * 0.12f))
    drawIntoCanvas { canvas ->
        paint.textSize = rr * 0.85f
        paint.alpha = 255
        val fm = paint.fontMetrics
        canvas.nativeCanvas.drawText(item.markers.size.toString(), c.x, c.y - (fm.ascent + fm.descent) / 2f, paint)
    }
}

private fun DrawScope.drawMarker(
    m: MapMarker,
    pos: Offset,
    cat: Category?,
    r: Float,
    selected: Boolean,
    label: Boolean,
    iconPaint: Paint,
    labelPaint: Paint,
    boldPaint: Paint,
) {
    val base = cat?.let { Color(it.color) } ?: Color.Gray
    val a = if (m.found && !selected) 0.5f else 1f
    val rr = if (selected) r * 1.3f else r
    if (selected) drawCircle(Color.White.copy(alpha = 0.25f), rr * 1.9f, pos)
    drawCircle(Color.Black.copy(alpha = 0.4f * a), rr + 1.5f, pos + Offset(0f, rr * 0.18f))
    drawCircle(base.copy(alpha = a), rr, pos)
    drawCircle(Color.White.copy(alpha = a), rr, pos, style = Stroke(max(2f, rr * 0.13f)))
    if (selected) drawCircle(Color.White, rr * 1.45f, pos, style = Stroke(rr * 0.14f))

    if (m.found) {
        val bp = pos + Offset(rr * 0.78f, -rr * 0.78f)
        drawCircle(Color(0xFF2ECC71), rr * 0.42f, bp)
        drawCircle(Color.White, rr * 0.42f, bp, style = Stroke(rr * 0.08f))
    }

    drawIntoCanvas { canvas ->
        val nc = canvas.nativeCanvas
        iconPaint.textSize = rr * 1.05f
        iconPaint.alpha = (255 * a).toInt()
        val fm = iconPaint.fontMetrics
        nc.drawText(cat?.icon ?: "📍", pos.x, pos.y - (fm.ascent + fm.descent) / 2f, iconPaint)

        if (m.found) {
            val bp = pos + Offset(rr * 0.78f, -rr * 0.78f)
            boldPaint.textSize = rr * 0.55f
            boldPaint.alpha = 255
            val bfm = boldPaint.fontMetrics
            nc.drawText("✓", bp.x, bp.y - (bfm.ascent + bfm.descent) / 2f, boldPaint)
        }

        if (label && m.title.isNotBlank()) {
            labelPaint.textSize = r * 0.85f
            labelPaint.alpha = (255 * max(a, 0.75f)).toInt()
            val text = if (m.title.length > 32) m.title.take(31) + "…" else m.title
            nc.drawText(text, pos.x, pos.y + rr * (if (selected) 1.45f else 1f) + labelPaint.textSize * 1.15f, labelPaint)
        }
    }
}
