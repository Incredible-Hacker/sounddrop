package com.sounddrop.app.service

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.sounddrop.app.MainActivity
import com.sounddrop.app.nativebridge.NativeAudio
import com.sounddrop.app.nativebridge.NativeEngine
import com.sounddrop.app.ui.AudioFftMeter
import com.sounddrop.app.ui.AudioFrameLevels
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.nio.ByteBuffer
import java.nio.ByteOrder

data class StreamUiState(
    val connected: Boolean = false,
    val statusText: String = "Idle",
    val host: String = "",
    val transport: String = "udp",
    val codec: String = "pcm16",
    val rttMs: Float = 0f,
    val jitterMs: Float = 0f,
    val packetLossPct: Float = 0f,
    val bufferMs: Float = 0f,
    val underruns: Long = 0L,
    val volume: Float = 1f,
    val micEnabled: Boolean = false,
    val levels: AudioFrameLevels = AudioFrameLevels(),
)

class SoundDropService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var engineHandle: Long = 0L
    private var audioHandle: Long = 0L
    private var streamJob: Job? = null
    private var telemetryJob: Job? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null

    override fun onCreate() {
        super.onCreate()
        createChannel()
        engineHandle = NativeEngine.nativeCreate()
        audioHandle = NativeAudio.nativeCreate()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START -> {
                val host = intent.getStringExtra(EXTRA_HOST) ?: return START_NOT_STICKY
                val port = intent.getIntExtra(EXTRA_PORT, 59420)
                val pin = intent.getStringExtra(EXTRA_PIN) ?: ""
                val isUsb = intent.getBooleanExtra(EXTRA_USB, false)
                val frameMs = intent.getIntExtra(EXTRA_FRAME_MS, 10)
                val requestedMic = intent.getBooleanExtra(EXTRA_MIC, false)
                val hasMicPerm = ContextCompat.checkSelfPermission(
                    this,
                    Manifest.permission.RECORD_AUDIO,
                ) == PackageManager.PERMISSION_GRANTED
                val enableMic = requestedMic && hasMicPerm
                val exclusive = intent.getBooleanExtra(EXTRA_EXCLUSIVE, true)
                startForegroundWithType(enableMic, "Connecting to $host…")
                connectAndPump(host, port, pin, isUsb, frameMs, enableMic, exclusive)
            }
            ACTION_VOLUME -> {
                val vol = intent.getFloatExtra(EXTRA_VOLUME, 1f).coerceIn(0f, 1.5f)
                if (engineHandle != 0L) NativeEngine.nativeSetVolume(engineHandle, vol)
                _state.update { it.copy(volume = vol) }
            }
            ACTION_STOP -> {
                stopStreaming()
                stopSelf()
            }
        }
        return START_NOT_STICKY
    }

    private fun startForegroundWithType(withMic: Boolean, text: String) {
        val notif = buildNotification(text)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val baseType = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
            val fullType = if (withMic && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                baseType or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            } else {
                baseType
            }
            try {
                startForeground(NOTIF_ID, notif, fullType)
            } catch (_: SecurityException) {
                // Fall back to mediaPlayback-only if microphone FGS permission is denied on API 34+
                runCatching { startForeground(NOTIF_ID, notif, baseType) }
            }
        } else {
            startForeground(NOTIF_ID, notif)
        }
    }

    private fun acquireLocks() {
        val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "SoundDrop::AudioLock").apply {
            acquire(6 * 60 * 60 * 1000L)
        }
        val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            WifiManager.WIFI_MODE_FULL_LOW_LATENCY
        } else {
            @Suppress("DEPRECATION")
            WifiManager.WIFI_MODE_FULL_HIGH_PERF
        }
        wifiLock = wm.createWifiLock(mode, "SoundDrop::WifiLock").apply {
            acquire()
        }
    }

    private fun releaseLocks() {
        runCatching { if (wakeLock?.isHeld == true) wakeLock?.release() }
        runCatching { if (wifiLock?.isHeld == true) wifiLock?.release() }
        wakeLock = null
        wifiLock = null
    }

    private fun connectAndPump(
        host: String,
        port: Int,
        pin: String,
        isUsb: Boolean,
        frameMs: Int,
        enableMic: Boolean,
        exclusive: Boolean,
    ) {
        stopStreaming()
        acquireLocks()
        _state.update {
            it.copy(
                connected = false,
                statusText = "Connecting…",
                host = host,
                transport = if (isUsb) "usb_tcp" else "udp",
                micEnabled = enableMic,
            )
        }

        streamJob = scope.launch {
            try {
                val res = NativeEngine.nativeConnect(
                    handle = engineHandle,
                    host = host,
                    controlPort = port,
                    pin = pin,
                    transportMode = if (isUsb) 1 else 0,
                    codecMode = 1,
                    frameMs = frameMs,
                    enableMic = if (enableMic) 1 else 0,
                )
                if (res != 0) {
                    val err = runCatching {
                        JSONObject(NativeEngine.nativeGetTelemetryJson(engineHandle)).optString("state")
                    }.getOrDefault("Connection failed")
                    _state.update { it.copy(connected = false, statusText = err) }
                    releaseLocks()
                    return@launch
                }

                NativeAudio.nativeStartPlayback(audioHandle, 48_000, exclusive)
                if (enableMic) {
                    NativeAudio.nativeStartMic(audioHandle, 48_000)
                }

                val playBuf = ByteBuffer.allocateDirect(48_000 * 2 * 2 / 50).order(ByteOrder.nativeOrder())
                val micBuf = ByteBuffer.allocateDirect(48_000 * 2 * 2 / 50).order(ByteOrder.nativeOrder())
                val fftMeter = AudioFftMeter()
                var lastMeterEmitMs = 0L

                updateNotification(if (isUsb) "USB Audio Active" else "Connected to $host")

                while (isActive) {
                    playBuf.clear()
                    val read = NativeEngine.nativeReadPlaybackPcm(engineHandle, playBuf, playBuf.capacity())
                    if (read > 0) {
                        NativeAudio.nativeWritePlayback(audioHandle, playBuf, read)
                        val nowMs = System.currentTimeMillis()
                        if (nowMs - lastMeterEmitMs >= 33L) {
                            lastMeterEmitMs = nowMs
                            val analyzed = fftMeter.processPcm16(playBuf, read)
                            _state.update { it.copy(levels = analyzed) }
                        }
                    }
                    if (enableMic) {
                        micBuf.clear()
                        val micRead = NativeAudio.nativeReadMic(audioHandle, micBuf, micBuf.capacity())
                        if (micRead > 0) {
                            NativeEngine.nativeWriteMicPcm(engineHandle, micBuf, micRead)
                        }
                    }
                    if (read == 0) {
                        delay(2)
                    }
                }
            } catch (t: Throwable) {
                if (t is kotlinx.coroutines.CancellationException) throw t
                _state.update {
                    it.copy(
                        connected = false,
                        statusText = "Stream error: ${t.message ?: t.javaClass.simpleName}",
                    )
                }
                releaseLocks()
            }
        }

        telemetryJob = scope.launch {
            while (isActive) {
                delay(500)
                runCatching {
                    val obj = JSONObject(NativeEngine.nativeGetTelemetryJson(engineHandle))
                    _state.update {
                        it.copy(
                            connected = obj.optBoolean("connected", false),
                            statusText = obj.optString("state", "idle"),
                            transport = obj.optString("transport", "udp"),
                            codec = obj.optString("codec", "pcm16"),
                            rttMs = obj.optDouble("rtt_ms", 0.0).toFloat(),
                            jitterMs = obj.optDouble("jitter_ms", 0.0).toFloat(),
                            packetLossPct = obj.optDouble("packet_loss_pct", 0.0).toFloat(),
                            bufferMs = obj.optDouble("buffer_ms", 0.0).toFloat(),
                            underruns = obj.optLong("underruns", 0L),
                        )
                    }
                }
            }
        }
    }

    private fun stopStreaming() {
        streamJob?.cancel()
        telemetryJob?.cancel()
        if (engineHandle != 0L) NativeEngine.nativeDisconnect(engineHandle)
        if (audioHandle != 0L) NativeAudio.nativeStop(audioHandle)
        releaseLocks()
        _state.update { it.copy(connected = false, statusText = "Idle", levels = AudioFrameLevels()) }
    }

    override fun onDestroy() {
        stopStreaming()
        scope.cancel()
        if (audioHandle != 0L) NativeAudio.nativeDestroy(audioHandle)
        if (engineHandle != 0L) NativeEngine.nativeDestroy(engineHandle)
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun createChannel() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val ch = NotificationChannel(CHANNEL_ID, "SoundDrop Streaming", NotificationManager.IMPORTANCE_LOW)
        nm.createNotificationChannel(ch)
    }

    private fun buildNotification(text: String): Notification {
        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, SoundDropService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_lock_silent_mode_off)
            .setContentTitle("SoundDrop")
            .setContentText(text)
            .setContentIntent(openIntent)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Disconnect", stopIntent)
            .setOngoing(true)
            .build()
    }

    private fun updateNotification(text: String) {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.notify(NOTIF_ID, buildNotification(text))
    }

    companion object {
        private const val CHANNEL_ID = "sounddrop_stream"
        private const val NOTIF_ID = 59420
        const val ACTION_START = "com.sounddrop.app.START"
        const val ACTION_STOP = "com.sounddrop.app.STOP"
        const val ACTION_VOLUME = "com.sounddrop.app.VOLUME"
        const val EXTRA_HOST = "host"
        const val EXTRA_PORT = "port"
        const val EXTRA_PIN = "pin"
        const val EXTRA_USB = "usb"
        const val EXTRA_FRAME_MS = "frame_ms"
        const val EXTRA_MIC = "mic"
        const val EXTRA_EXCLUSIVE = "exclusive"
        const val EXTRA_VOLUME = "volume"

        private val _state = MutableStateFlow(StreamUiState())
        val state: StateFlow<StreamUiState> = _state
    }
}
