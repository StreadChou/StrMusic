package com.stread.strmusic

import android.app.Activity
import android.content.Intent
import android.graphics.BitmapFactory
import android.util.Base64
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.util.concurrent.Executors

@InvokeArg
class PlaybackChannel {
    lateinit var events: Channel
}

@TauriPlugin
class PlaybackPlugin(private val host: Activity) : Plugin(host) {
    private val decoder = Executors.newSingleThreadExecutor()

    @Command
    fun control(invoke: Invoke) {
        val events = invoke.parseArgs(PlaybackChannel::class.java).events
        val args = invoke.getArgs()
        host.runOnUiThread {
            try {
                val action = args.getString("action")
                PlaybackService.events = events
                val service = PlaybackService.instance
                if (service != null) {
                    service.control(args)
                } else if (action == "load" || action == "sync") {
                    val intent = Intent(host, PlaybackService::class.java).putExtra("request", args.toString())
                    ContextCompat.startForegroundService(host, intent)
                    // Serialize subsequent controls behind service creation, including a quick pause.
                    PlaybackService.starting = invoke
                    return@runOnUiThread
                } else if (action != "stop" && action != "configure") {
                    invoke.reject("播放服务已停止，请重新播放")
                    return@runOnUiThread
                }
                invoke.resolve()
            } catch (error: Exception) {
                invoke.reject("无法启动播放服务，请返回应用重试", error)
            }
        }
    }

    @Command
    fun deliver(invoke: Invoke) {
        val args = invoke.getArgs()
        host.runOnUiThread {
            val service = PlaybackService.instance
            try {
                if (service == null || !service.deliver(args)) invoke.reject("曲目已切换")
                else invoke.resolve()
            } catch (exception: Exception) {
                invoke.reject("播放服务加载音频失败", exception)
            }
        }
    }

    @Command
    fun artwork(invoke: Invoke) {
        val args = invoke.getArgs()
        val generation = args.getLong("generation")
        decoder.execute {
            val bitmap = runCatching {
                val bytes = Base64.decode(args.getString("image").substringAfter(','), Base64.DEFAULT)
                val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
                options.inJustDecodeBounds = false
                options.inSampleSize = 1
                while (maxOf(options.outWidth, options.outHeight) / options.inSampleSize > 384) {
                    options.inSampleSize *= 2
                }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            }.getOrNull()
            host.runOnUiThread {
                if (bitmap != null) PlaybackService.instance?.artwork(generation, bitmap)
                invoke.resolve()
            }
        }
    }

    override fun onDestroy(activity: AppCompatActivity) {
        decoder.shutdown()
    }

    override fun onResume(activity: AppCompatActivity) {
        PlaybackService.visible = true
        PlaybackService.instance?.snapshot()
    }

    override fun onPause(activity: AppCompatActivity) {
        PlaybackService.visible = false
    }
}
