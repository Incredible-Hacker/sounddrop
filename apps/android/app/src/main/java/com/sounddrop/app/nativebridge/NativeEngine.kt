package com.sounddrop.app.nativebridge

import java.nio.ByteBuffer

object NativeEngine {
    init {
        System.loadLibrary("sounddrop_ffi")
    }

    external fun nativeCreate(): Long

    external fun nativeConnect(
        handle: Long,
        host: String,
        controlPort: Int,
        pin: String,
        transportMode: Int, // 0 = UDP LAN, 1 = USB ADB TCP
        codecMode: Int,     // 0 = Opus, 1 = PCM16
        frameMs: Int,
        enableMic: Int,
    ): Int

    external fun nativeReadPlaybackPcm(
        handle: Long,
        outBuffer: ByteBuffer,
        maxBytes: Int,
    ): Int

    external fun nativeWriteMicPcm(
        handle: Long,
        inBuffer: ByteBuffer,
        numBytes: Int,
    ): Int

    external fun nativeSetVolume(handle: Long, volume: Float)

    external fun nativeGetTelemetryJson(handle: Long): String

    external fun nativeDisconnect(handle: Long)

    external fun nativeDestroy(handle: Long)
}
