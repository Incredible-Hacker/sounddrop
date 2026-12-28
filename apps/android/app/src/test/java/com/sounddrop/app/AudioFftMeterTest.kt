package com.sounddrop.app

import com.sounddrop.app.ui.AudioFftMeter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.PI
import kotlin.math.sin

class AudioFftMeterTest {
    @Test
    fun processPcm16_handlesFullFrameWithoutOutOfBounds() {
        val meter = AudioFftMeter()
        val frames = 960 // 20ms @ 48kHz
        val buf = ByteBuffer.allocateDirect(frames * 4).order(ByteOrder.LITTLE_ENDIAN)
        for (i in 0 until frames) {
            val s = (sin(2.0 * PI * 440.0 * i / 48_000.0) * 16_000.0).toInt().toShort()
            buf.putShort(s)
            buf.putShort(s)
        }
        val levels = meter.processPcm16(buf, frames * 4)
        assertEquals(AudioFftMeter.BANDS, levels.spectrum.size)
        assertEquals(AudioFftMeter.WAVE_SAMPLES, levels.waveform.size)
        assertTrue(levels.leftRmsDb > -20f)
        assertTrue(levels.spectrum.any { it > 0.2f })
    }

    @Test
    fun processPcm16_clampsOversizedNumBytesToCapacity() {
        val meter = AudioFftMeter()
        val buf = ByteBuffer.allocateDirect(16).order(ByteOrder.LITTLE_ENDIAN)
        val levels = meter.processPcm16(buf, 1024)
        assertEquals(AudioFftMeter.BANDS, levels.spectrum.size)
        assertEquals(AudioFftMeter.WAVE_SAMPLES, levels.waveform.size)
    }
}
