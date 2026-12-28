package com.sounddrop.app.nativebridge

import java.nio.ByteBuffer

object NativeAudio {
    init {
        System.loadLibrary("sounddrop_aaudio")
    }

    external fun nativeCreate(): Long

    external fun nativeStartPlayback(
        handle: Long,
        sampleRate: Int,
        preferExclusive: Boolean,
    ): Int

    external fun nativeStartMic(
        handle: Long,
        sampleRate: Int,
    ): Int

    external fun nativeWritePlayback(
        handle: Long,
        buffer: ByteBuffer,
        numBytes: Int,
    ): Int

    external fun nativeReadMic(
        handle: Long,
        buffer: ByteBuffer,
        maxBytes: Int,
    ): Int

    external fun nativeStop(handle: Long)

    external fun nativeDestroy(handle: Long)
}
