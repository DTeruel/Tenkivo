package studio.gamedesign.workspace

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.result.ActivityResult
import androidx.core.content.FileProvider
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File

@TauriPlugin
class ReaderUpdater(private val host: Activity) : Plugin(host) {
    @Command
    fun install(invoke: Invoke) {
        try {
            if (Build.VERSION.SDK_INT >= 26 && !host.packageManager.canRequestPackageInstalls()) {
                val settings = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + host.packageName))
                startActivityForResult(invoke, settings, "permissionResult")
            } else openInstaller(invoke)
        } catch (e: Exception) { invoke.reject(e.message ?: "Could not open Android update settings.") }
    }

    @ActivityCallback
    fun permissionResult(invoke: Invoke, result: ActivityResult) {
        if (Build.VERSION.SDK_INT >= 26 && !host.packageManager.canRequestPackageInstalls()) {
            invoke.reject("Allow Tenkivo Reader to install updates, then try again.")
        } else openInstaller(invoke)
    }

    @Suppress("DEPRECATION")
    private fun openInstaller(invoke: Invoke) {
        try {
            val apk = File(host.cacheDir, "updates/Tenkivo-Reader.apk")
            val manager = host.packageManager
            val update = manager.getPackageArchiveInfo(apk.path, PackageManager.GET_SIGNATURES)
            val installed = manager.getPackageInfo(host.packageName, PackageManager.GET_SIGNATURES)
            if (update?.packageName != host.packageName || update.signatures?.toSet() != installed.signatures?.toSet()) {
                invoke.reject("This update requires a Reader installation signed with the same release key.")
                return
            }
            val uri = FileProvider.getUriForFile(host, host.packageName + ".fileprovider", apk)
            host.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
            invoke.resolve()
        } catch (e: Exception) { invoke.reject(e.message ?: "Could not open the Android installer.") }
    }
}
