package com.stread.strmusic

import android.app.Activity
import android.content.pm.PackageManager
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.zxing.client.android.Intents
import com.journeyapps.barcodescanner.ScanOptions

@TauriPlugin
class SyncScannerPlugin(private val host: Activity) : Plugin(host) {
    @Command
    fun scan(invoke: Invoke) {
        if (!host.packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)) {
            finish(invoke, "unavailable")
            return
        }
        val intent = ScanOptions()
            .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            .setPrompt("将 StrMusic 同步配置二维码放入框内，按返回键取消")
            .setBeepEnabled(false)
            .setBarcodeImageEnabled(false)
            .setOrientationLocked(false)
            .setTimeout(90_000L)
            .addExtra(Intents.Scan.CHARACTER_SET, "UTF-8")
            .addExtra(Intents.Scan.SHOW_MISSING_CAMERA_PERMISSION_DIALOG, false)
            .createScanIntent(host)
        startActivityForResult(invoke, intent, "scanResult")
    }

    @ActivityCallback
    fun scanResult(invoke: Invoke, result: ActivityResult) {
        val data = result.data
        when {
            data?.getBooleanExtra(Intents.Scan.MISSING_CAMERA_PERMISSION, false) == true -> finish(invoke, "denied")
            data?.getBooleanExtra(Intents.Scan.TIMEOUT, false) == true -> finish(invoke, "timeout")
            result.resultCode != Activity.RESULT_OK -> finish(invoke, "cancelled")
            else -> finish(invoke, "read", data?.getStringExtra(Intents.Scan.RESULT).orEmpty())
        }
    }

    private fun finish(invoke: Invoke, state: String, content: String? = null) {
        val result = JSObject()
        result.put("state", state)
        if (content != null) result.put("content", content)
        invoke.resolve(result)
    }
}
