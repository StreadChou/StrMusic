package com.stread.strmusic

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.MediaPlayer
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import androidx.core.content.ContextCompat
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import org.json.JSONObject
import kotlin.random.Random

class PlaybackService : Service(), AudioManager.OnAudioFocusChangeListener {
    companion object {
        private const val CHANNEL = "strmusic.playback"
        private const val NOTIFICATION = 41
        private var serial = 0L
        private var eventId = 0L
        var instance: PlaybackService? = null
            private set
        var starting: Invoke? = null
        var events: Channel? = null
        var visible = true
    }

    private val main = Handler(Looper.getMainLooper())
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
    private lateinit var session: MediaSession
    private lateinit var manager: AudioManager
    private lateinit var notifications: NotificationManager
    private lateinit var wake: PowerManager.WakeLock
    private lateinit var openApp: PendingIntent
    private var focusRequest: AudioFocusRequest? = null
    private var hasFocus = false
    private var resumeOnGain = false
    private var player: MediaPlayer? = null
    private var stream: AudioStream? = null
    private var ready = false
    private var desired = false
    private var loading = false
    private var foreground = false
    private var generation = 0L
    private var revision = 0L
    private var sequence = 0L
    private var count = 0
    private var index = 0
    private var shuffle = false
    private var repeat = "all"
    private var volume = 0.8f
    private var pauseOnDisconnect = false
    private var keepAwake = true
    private var duration = 0L
    private var position = 0L
    private var seeking = false
    private var title = "StrMusic"
    private var artist = ""
    private var album = ""
    private var cover: Bitmap? = null
    private var source = ""
    private var quality = ""
    private var error = ""
    private var sleepDeadline = 0L
    private val sleepTimeout = Runnable { expireSleepTimer() }
    private val disconnected = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (pauseOnDisconnect && desired) pause()
        }
    }
    private val progress = object : Runnable {
        override fun run() {
            if (!desired || !ready || expireSleepTimer()) return
            if (visible) snapshot()
            main.postDelayed(this, if (visible) 500L else 5000L)
        }
    }
    private val confirm = Runnable {
        if (desired && ready && currentPosition() > 0) event("confirm")
    }
    private val renewWakeLock = object : Runnable {
        override fun run() {
            if (!desired || !keepAwake) return
            wake.acquire(15 * 60 * 1000L)
            main.postDelayed(this, 10 * 60 * 1000L)
        }
    }
    private val controls = object : MediaSession.Callback() {
        override fun onPlay() = play()
        override fun onPause() = pause()
        override fun onSkipToNext() = skip(1)
        override fun onSkipToPrevious() = skip(-1)
        override fun onSeekTo(pos: Long) = seek(pos)
        override fun onStop() = stopPlayback()
    }

    override fun onCreate() {
        super.onCreate()
        instance = this
        notifications = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            notifications.createNotificationChannel(NotificationChannel(CHANNEL, "音乐播放", NotificationManager.IMPORTANCE_LOW))
        }
        manager = getSystemService(AudioManager::class.java)
        wake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "StrMusic:Playback")
        wake.setReferenceCounted(false)
        openApp = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        session = MediaSession(this, "StrMusic").apply {
            setCallback(controls, main)
            setSessionActivity(openApp)
            setPlaybackToLocal(attributes)
        }
        ContextCompat.registerReceiver(this, disconnected, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), ContextCompat.RECEIVER_NOT_EXPORTED)
    }

    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val request = intent?.getStringExtra("request")
        if (request != null) {
            try {
                promote()
                control(JSONObject(request))
                starting?.resolve()
            } catch (exception: Exception) {
                starting?.reject("启动媒体播放失败", exception)
                stopPlayback()
            } finally {
                starting = null
            }
        } else {
            when (intent?.action) {
                "previous" -> skip(-1)
                "next" -> skip(1)
                "play" -> play()
                "pause" -> pause()
                "stop" -> stopPlayback()
            }
            if (count == 0) stopSelf()
        }
        return START_NOT_STICKY
    }

    fun control(args: JSONObject) {
        revision = args.getLong("revision")
        sequence = args.getLong("sequence")
        args.optJSONObject("options")?.let {
            shuffle = it.getBoolean("shuffle")
            repeat = it.getString("repeat")
            volume = it.getDouble("volume").toFloat()
            keepAwake = it.getBoolean("awake")
            pauseOnDisconnect = it.getBoolean("pauseOnDisconnect")
            if (ready) player?.setVolume(volume, volume)
        }
        when (args.getString("action")) {
            "load", "sync" -> {
                count = args.getInt("count")
                index = args.getInt("index")
                if (args.getString("action") == "load" || generation == 0L) {
                    load(index, args.getBoolean("autoplay"))
                } else publish()
            }
            "configure" -> {
                if (loading && args.getBoolean("invalidate")) load(index, desired, position)
                else publish()
            }
            "seek" -> seek(args.getLong("position"))
            "timer" -> {
                setSleepTimer(args.getInt("minutes"))
                snapshot()
            }
            "play" -> play()
            "pause" -> pause()
            "stop" -> stopPlayback()
        }
    }

    private fun setSleepTimer(minutes: Int) {
        main.removeCallbacks(sleepTimeout)
        val duration = minutes * 60_000L
        sleepDeadline = if (duration > 0) SystemClock.elapsedRealtime() + duration else 0L
        if (duration > 0) main.postDelayed(sleepTimeout, duration)
    }

    // Handler delays exclude deep sleep. Also check elapsed time on playback and foreground events.
    private fun expireSleepTimer(): Boolean {
        if (sleepDeadline == 0L || SystemClock.elapsedRealtime() < sleepDeadline) return false
        setSleepTimer(0)
        pause()
        return true
    }

    private fun event(kind: String) {
        events?.send(JSObject().put("kind", kind).put("generation", generation)
            .put("revision", revision).put("index", index))
    }

    private fun load(target: Int, autoplay: Boolean, seekMs: Long = 0) {
        if (target !in 0 until count) return
        releasePlayer()
        generation = ++serial
        index = target
        error = ""
        title = "StrMusic"
        artist = ""
        album = ""
        cover = null
        source = ""
        quality = ""
        position = seekMs
        duration = 0
        desired = autoplay
        loading = true
        resumeOnGain = false
        publish()
        event("load")
    }

    fun artwork(target: Long, image: Bitmap) {
        if (generation != target || count == 0) return
        cover = image
        updateMetadata()
        notifications.notify(NOTIFICATION, notification())
    }

    fun deliver(args: JSONObject): Boolean {
        if (args.getLong("generation") != generation || !loading) return false
        when {
            args.has("error") -> fail(args.getString("error"))
            args.has("title") -> {
                title = args.getString("title")
                artist = args.getString("artist")
                album = args.getString("album")
                duration = args.getLong("duration")
                publish()
            }
            args.has("streamId") -> {
                source = args.getString("sourceName")
                quality = args.getString("quality")
                try {
                    prepare(AudioStream(args.getLong("streamId"), args.optLong("size", -1L)))
                } catch (exception: Exception) {
                    fallback()
                }
            }
        }
        return true
    }

    private fun prepare(input: AudioStream) {
        stream = input
        val audio = MediaPlayer()
        player = audio
        audio.setAudioAttributes(attributes)
        audio.setVolume(volume, volume)
        audio.setOnPreparedListener {
            if (audio !== player) return@setOnPreparedListener
            ready = true
            loading = false
            audio.setVolume(volume, volume)
            if (audio.duration > 0) duration = audio.duration.toLong()
            if (position > 0) seek(position)
            if (desired) play() else publish()
        }
        audio.setOnSeekCompleteListener {
            if (audio === player) {
                seeking = false
                publish()
            }
        }
        audio.setOnCompletionListener {
            if (audio !== player || !desired || expireSleepTimer()) return@setOnCompletionListener
            if (repeat == "one" || (count == 1 && (repeat == "all" || shuffle))) {
                seek(0)
                play()
            } else if (canSkip(1)) skip(1)
            else {
                position = duration
                pause()
            }
        }
        audio.setOnErrorListener { _, _, _ ->
            if (audio === player) fallback()
            true
        }
        audio.setDataSource(input)
        audio.prepareAsync()
    }

    private fun fallback() {
        releasePlayer()
        loading = true
        publish()
        event("failed")
    }

    private fun fail(message: String) {
        releasePlayer()
        desired = false
        loading = false
        error = message
        abandonFocus()
        publish()
    }

    private fun canSkip(delta: Int) = count > 1 && (shuffle || repeat == "all" || index + delta in 0 until count)

    private fun skip(delta: Int) {
        if (!canSkip(delta)) return
        val next = if (shuffle) index + Random.nextInt(1, count) else index + delta
        load((next + count) % count, true)
    }

    private fun currentPosition(): Long {
        if (ready && !seeking) position = player?.currentPosition?.toLong()?.coerceAtLeast(0) ?: position
        return position
    }

    private fun seek(value: Long) {
        position = value.coerceIn(0, if (duration > 0) duration else 86400000L)
        if (ready) {
            seeking = true
            player?.seekTo(position.toInt())
        }
        publish()
    }

    private fun play() {
        if (count == 0 || expireSleepTimer()) return
        if (!ready && !loading) return load(index, true)
        desired = true
        error = ""
        promote()
        if (ready) {
            if (!requestFocus()) {
                desired = false
                error = "无法获得音频焦点，请重试"
            } else {
                player?.start()
                main.removeCallbacks(progress)
                main.post(progress)
                main.removeCallbacks(confirm)
                main.postDelayed(confirm, 1000)
            }
        }
        publish()
    }

    private fun pause(transient: Boolean = false) {
        resumeOnGain = transient && desired
        desired = false
        if (ready && player?.isPlaying == true) player?.pause()
        main.removeCallbacks(progress)
        main.removeCallbacks(confirm)
        if (!transient) abandonFocus()
        publish()
    }

    @Suppress("DEPRECATION")
    private fun requestFocus(): Boolean {
        if (hasFocus) return true
        val result = if (Build.VERSION.SDK_INT >= 26) {
            val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(attributes).setOnAudioFocusChangeListener(this, main)
                .setWillPauseWhenDucked(true).build()
            focusRequest = request
            manager.requestAudioFocus(request)
        } else manager.requestAudioFocus(this, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN)
        hasFocus = result == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        return hasFocus
    }

    @Suppress("DEPRECATION")
    private fun abandonFocus() {
        if (Build.VERSION.SDK_INT >= 26) focusRequest?.let { manager.abandonAudioFocusRequest(it) }
        else manager.abandonAudioFocus(this)
        hasFocus = false
        focusRequest = null
        resumeOnGain = false
    }

    override fun onAudioFocusChange(change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> pause()
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                hasFocus = false
                if (desired) pause(true)
            }
            AudioManager.AUDIOFOCUS_GAIN -> if (resumeOnGain) {
                resumeOnGain = false
                hasFocus = true
                play()
            }
        }
    }

    fun snapshot(stopped: Boolean = false) {
        if (count == 0 || expireSleepTimer()) return
        val remaining = (sleepDeadline - SystemClock.elapsedRealtime()).coerceAtLeast(0L)
        val state = JSObject().put("revision", revision).put("sequence", sequence).put("event", ++eventId)
            .put("sleepDeadline", if (remaining > 0) System.currentTimeMillis() + remaining else 0L)
            .put("index", index).put("position", currentPosition()).put("duration", duration)
            .put("playing", desired).put("loading", loading).put("error", error).put("stopped", stopped)
            .put("sourceName", source).put("quality", quality)
        events?.send(JSObject().put("kind", "state").put("snapshot", state))
    }

    private fun publish() {
        if (count == 0) return
        if (desired && keepAwake) {
            if (!wake.isHeld) {
                main.removeCallbacks(renewWakeLock)
                renewWakeLock.run()
            }
        } else releaseWakeLock()
        val status = when {
            error.isNotEmpty() -> PlaybackState.STATE_ERROR
            !desired -> PlaybackState.STATE_PAUSED
            loading -> PlaybackState.STATE_BUFFERING
            else -> PlaybackState.STATE_PLAYING
        }
        var actions = PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_PLAY or
            PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_SEEK_TO or PlaybackState.ACTION_STOP
        if (canSkip(1)) actions = actions or PlaybackState.ACTION_SKIP_TO_NEXT
        if (canSkip(-1)) actions = actions or PlaybackState.ACTION_SKIP_TO_PREVIOUS
        updateMetadata()
        session.setPlaybackState(PlaybackState.Builder().setActions(actions)
            .setState(status, currentPosition(), if (desired && ready) 1f else 0f).setErrorMessage(error).build())
        session.isActive = true
        if (desired || resumeOnGain) promote()
        else if (foreground) {
            stopForeground(STOP_FOREGROUND_DETACH)
            foreground = false
        }
        notifications.notify(NOTIFICATION, notification())
        snapshot()
    }

    private fun updateMetadata() {
        val metadata = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, duration)
        cover?.let { metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
        session.setMetadata(metadata.build())
    }

    private fun promote() {
        if (foreground) return
        startForeground(NOTIFICATION, notification())
        foreground = true
    }

    @Suppress("DEPRECATION")
    private fun notification(): Notification {
        val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
        fun intent(action: String) = PendingIntent.getService(this, 0,
            Intent(this, PlaybackService::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE)
        cover?.let { builder.setLargeIcon(it) }
        return builder.setSmallIcon(R.drawable.ic_strmusic_notification).setContentTitle(title)
            .setContentText(error.ifEmpty { artist }).setShowWhen(false).setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PUBLIC).setCategory(Notification.CATEGORY_TRANSPORT)
            .setContentIntent(openApp).setDeleteIntent(intent("stop")).setOngoing(desired)
            .addAction(android.R.drawable.ic_media_previous, "上一首", intent("previous"))
            .addAction(if (desired) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
                if (desired) "暂停" else "播放", intent(if (desired) "pause" else "play"))
            .addAction(android.R.drawable.ic_media_next, "下一首", intent("next"))
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken).setShowActionsInCompactView(0, 1, 2))
            .build()
    }

    private fun releasePlayer() {
        main.removeCallbacks(progress)
        main.removeCallbacks(confirm)
        ready = false
        seeking = false
        stream?.close()
        stream = null
        player?.release()
        player = null
    }

    private fun releaseWakeLock() {
        main.removeCallbacks(renewWakeLock)
        if (wake.isHeld) wake.release()
    }

    private fun stopPlayback() {
        setSleepTimer(0)
        desired = false
        loading = false
        snapshot(stopped = true)
        event("stop")
        count = 0
        generation = 0
        releasePlayer()
        abandonFocus()
        releaseWakeLock()
        session.isActive = false
        stopForeground(STOP_FOREGROUND_REMOVE)
        foreground = false
        notifications.cancel(NOTIFICATION)
        stopSelf()
    }

    override fun onDestroy() {
        instance = null
        if (count > 0) stopPlayback()
        unregisterReceiver(disconnected)
        session.release()
        super.onDestroy()
    }
}
