package de.marlon.leonidamap

import android.app.AlertDialog
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import android.widget.Toast
import androidx.activity.ComponentActivity
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Self-update from GitHub: CI publishes version.json next to the APK on the `apk` branch.
 * The app checks it (on start at most every few hours, or on demand), downloads the APK,
 * verifies its SHA-256 and hands it to the system installer. The signature check is done by
 * Android: only APKs signed with the same key can replace the installed app.
 */
class Updater(private val activity: ComponentActivity) {

    data class Release(
        val versionCode: Int,
        val versionName: String,
        val apkUrl: String,
        val sha256: String,
        val size: Long,
        val notes: String,
    )

    private val prefs = activity.getSharedPreferences("updater", Context.MODE_PRIVATE)
    private val io = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private val busy = AtomicBoolean(false)
    private var waitingForInstallPermission: Release? = null

    val supported: Boolean get() = BuildConfig.UPDATES_ENABLED

    var autoCheck: Boolean
        get() = prefs.getBoolean(KEY_AUTO, true)
        set(value) = prefs.edit().putBoolean(KEY_AUTO, value).apply()

    /** Called from onCreate: quiet check, throttled, no message unless an update exists. */
    fun checkOnStart() {
        if (!supported || !autoCheck) return
        val last = prefs.getLong(KEY_LAST_CHECK, 0L)
        if (System.currentTimeMillis() - last < CHECK_INTERVAL_MS) return
        check(manual = false)
    }

    /** Called from onResume: continue an install that was waiting for the "unknown apps" permission. */
    fun onResume() {
        val release = waitingForInstallPermission ?: return
        if (canInstall()) {
            waitingForInstallPermission = null
            download(release)
        }
    }

    fun check(manual: Boolean) {
        if (!supported) {
            if (manual) toast(R.string.update_not_supported)
            return
        }
        if (!busy.compareAndSet(false, true)) return
        if (manual) toast(R.string.update_checking)
        io.execute {
            val result = runCatching { fetchManifest() }
            main.post {
                busy.set(false)
                if (activity.isFinishing) return@post
                result.onFailure { if (manual) toast(R.string.update_check_failed) }
                result.onSuccess { release ->
                    prefs.edit().putLong(KEY_LAST_CHECK, System.currentTimeMillis()).apply()
                    when {
                        release.versionCode <= BuildConfig.VERSION_CODE ->
                            if (manual) toast(activity.getString(R.string.update_latest, BuildConfig.VERSION_NAME))
                        !manual && release.versionCode == prefs.getInt(KEY_SKIPPED, -1) -> Unit
                        else -> offer(release)
                    }
                }
            }
        }
    }

    private fun fetchManifest(): Release {
        val url = URL("${BuildConfig.UPDATE_MANIFEST_URL}?t=${System.currentTimeMillis() / 60000}")
        val connection = (url.openConnection() as HttpURLConnection).apply {
            connectTimeout = 10_000
            readTimeout = 15_000
            useCaches = false
            setRequestProperty("Accept", "application/json")
        }
        try {
            if (connection.responseCode != 200) error("HTTP ${connection.responseCode}")
            val json = JSONObject(connection.inputStream.bufferedReader().use { it.readText() })
            val apkUrl = json.getString("apkUrl")
            require(apkUrl.startsWith("https://")) { "insecure APK url" }
            return Release(
                versionCode = json.getInt("versionCode"),
                versionName = json.optString("versionName", json.getInt("versionCode").toString()),
                apkUrl = apkUrl,
                sha256 = json.optString("sha256").lowercase(Locale.ROOT),
                size = json.optLong("size", 0L),
                notes = json.optString("notes").trim(),
            )
        } finally {
            connection.disconnect()
        }
    }

    private fun offer(release: Release) {
        val size = if (release.size > 0) String.format(Locale.getDefault(), "%.1f MB", release.size / 1_048_576.0) else "?"
        val message = buildString {
            append(activity.getString(R.string.update_installed, BuildConfig.VERSION_NAME))
            append('\n')
            append(activity.getString(R.string.update_size, size))
            if (release.notes.isNotEmpty()) append("\n\n").append(release.notes)
        }
        AlertDialog.Builder(activity)
            .setTitle(activity.getString(R.string.update_available, release.versionName))
            .setMessage(message)
            .setPositiveButton(R.string.update_install) { _, _ -> install(release) }
            .setNegativeButton(R.string.update_later, null)
            .setNeutralButton(R.string.update_skip) { _, _ ->
                prefs.edit().putInt(KEY_SKIPPED, release.versionCode).apply()
            }
            .show()
    }

    private fun canInstall(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O || activity.packageManager.canRequestPackageInstalls()

    private fun install(release: Release) {
        if (canInstall()) {
            download(release)
            return
        }
        // Android requires a one-time "install unknown apps" permission for this app.
        AlertDialog.Builder(activity)
            .setTitle(R.string.update_permission_title)
            .setMessage(R.string.update_permission_message)
            .setPositiveButton(R.string.update_permission_open) { _, _ ->
                waitingForInstallPermission = release
                activity.startActivity(
                    Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${activity.packageName}"))
                )
            }
            .setNegativeButton(R.string.update_later, null)
            .show()
    }

    private fun download(release: Release) {
        if (!busy.compareAndSet(false, true)) return
        val cancelled = AtomicBoolean(false)
        val bar = ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal).apply { max = 100 }
        val label = TextView(activity).apply { gravity = Gravity.END }
        val pad = (20 * activity.resources.displayMetrics.density).toInt()
        val content = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad / 2, pad, 0)
            addView(bar)
            addView(label)
        }
        val dialog = AlertDialog.Builder(activity)
            .setTitle(activity.getString(R.string.update_downloading, release.versionName))
            .setView(content)
            .setCancelable(false)
            .setNegativeButton(R.string.update_cancel) { _, _ -> cancelled.set(true) }
            .show()

        io.execute {
            val target = File(File(activity.cacheDir, "updates").apply { mkdirs() }, "update.apk")
            val result = runCatching {
                val connection = (URL(release.apkUrl).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 15_000
                    readTimeout = 30_000
                }
                try {
                    if (connection.responseCode != 200) error("HTTP ${connection.responseCode}")
                    val total = connection.contentLengthLong.takeIf { it > 0 } ?: release.size
                    val digest = MessageDigest.getInstance("SHA-256")
                    var done = 0L
                    var lastPercent = -1
                    connection.inputStream.use { input ->
                        target.outputStream().use { output ->
                            val buffer = ByteArray(64 * 1024)
                            while (true) {
                                if (cancelled.get()) error("cancelled")
                                val read = input.read(buffer)
                                if (read < 0) break
                                output.write(buffer, 0, read)
                                digest.update(buffer, 0, read)
                                done += read
                                val percent = if (total > 0) (done * 100 / total).toInt() else 0
                                if (percent != lastPercent) {
                                    lastPercent = percent
                                    val text = String.format(Locale.getDefault(), "%.1f / %.1f MB", done / 1_048_576.0, total / 1_048_576.0)
                                    main.post { bar.progress = percent; label.text = text }
                                }
                            }
                        }
                    }
                    val hash = digest.digest().joinToString("") { "%02x".format(it) }
                    if (release.sha256.isNotEmpty() && hash != release.sha256) error("checksum")
                } finally {
                    connection.disconnect()
                }
            }
            main.post {
                busy.set(false)
                if (dialog.isShowing) dialog.dismiss()
                result.onSuccess { installApk(target) }
                result.onFailure { e ->
                    target.delete()
                    when (e.message) {
                        "cancelled" -> Unit
                        "checksum" -> toast(R.string.update_checksum_failed)
                        else -> toast(R.string.update_download_failed)
                    }
                }
            }
        }
    }

    private fun installApk(apk: File) {
        io.execute {
            val result = runCatching {
                val installer = activity.packageManager.packageInstaller
                val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
                    setAppPackageName(activity.packageName)
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
                        setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
                }
                val sessionId = installer.createSession(params)
                installer.openSession(sessionId).use { session ->
                    session.openWrite("base.apk", 0, apk.length()).use { out ->
                        apk.inputStream().use { it.copyTo(out) }
                        session.fsync(out)
                    }
                    val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                        (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0)
                    val callback = PendingIntent.getBroadcast(
                        activity,
                        sessionId,
                        Intent(activity, UpdateReceiver::class.java).setAction(UpdateReceiver.ACTION),
                        flags,
                    )
                    session.commit(callback.intentSender)
                }
            }
            main.post {
                result.onSuccess { toast(R.string.update_installing) }
                result.onFailure { toast(R.string.update_install_failed) }
            }
        }
    }

    private fun toast(resId: Int) = toast(activity.getString(resId))
    private fun toast(text: String) = Toast.makeText(activity, text, Toast.LENGTH_SHORT).show()

    companion object {
        private const val KEY_AUTO = "auto"
        private const val KEY_LAST_CHECK = "lastCheck"
        private const val KEY_SKIPPED = "skipped"
        private const val CHECK_INTERVAL_MS = 4L * 60 * 60 * 1000
    }
}
