package com.sounddrop.app.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.nio.ByteBuffer
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

data class AudioFrameLevels(
    val leftRmsDb: Float = -60f,
    val rightRmsDb: Float = -60f,
    val leftPeakDb: Float = -60f,
    val rightPeakDb: Float = -60f,
    val clipping: Boolean = false,
    val spectrum: List<Float> = List(AudioFftMeter.BANDS) { 0f },
    val waveform: List<Float> = List(AudioFftMeter.WAVE_SAMPLES) { 0f },
)

class AudioFftMeter {
    private val window = FloatArray(FFT_SIZE) { i ->
        (0.5 * (1.0 - cos(2.0 * PI * i / (FFT_SIZE - 1)))).toFloat()
    }
    private val monoRing = FloatArray(FFT_SIZE)
    private var ringPos = 0
    private val smoothBands = FloatArray(BANDS)
    private var leftPeak = 0f
    private var rightPeak = 0f

    fun processPcm16(buffer: ByteBuffer, numBytes: Int): AudioFrameLevels {
        val safeBytes = min(numBytes, buffer.capacity()).coerceAtLeast(0)
        val samplePairs = safeBytes / 4
        if (samplePairs <= 0) return AudioFrameLevels()

        var sumSqL = 0.0
        var sumSqR = 0.0
        var maxL = 0f
        var maxR = 0f

        for (i in 0 until samplePairs) {
            val base = i * 4
            val lRaw = ((buffer.get(base + 1).toInt() shl 8) or (buffer.get(base).toInt() and 0xFF)).toShort()
            val rRaw = ((buffer.get(base + 3).toInt() shl 8) or (buffer.get(base + 2).toInt() and 0xFF)).toShort()
            val ls = lRaw / 32768f
            val rs = rRaw / 32768f
            val lAbs = abs(ls)
            val rAbs = abs(rs)
            sumSqL += (lAbs * lAbs).toDouble()
            sumSqR += (rAbs * rAbs).toDouble()
            if (lAbs > maxL) maxL = lAbs
            if (rAbs > maxR) maxR = rAbs
            monoRing[ringPos] = 0.5f * (ls + rs)
            ringPos = (ringPos + 1) % FFT_SIZE
        }

        val rmsL = sqrt(sumSqL / samplePairs).toFloat()
        val rmsR = sqrt(sumSqR / samplePairs).toFloat()
        leftPeak = max(maxL, leftPeak * 0.90f)
        rightPeak = max(maxR, rightPeak * 0.90f)

        val re = FloatArray(FFT_SIZE)
        val im = FloatArray(FFT_SIZE)
        val wave = FloatArray(WAVE_SAMPLES)

        for (i in 0 until FFT_SIZE) {
            val s = monoRing[(ringPos + i) % FFT_SIZE]
            re[i] = s * window[i]
        }
        for (w in 0 until WAVE_SAMPLES) {
            val idx = (w * FFT_SIZE) / WAVE_SAMPLES
            wave[w] = monoRing[(ringPos + idx) % FFT_SIZE].coerceIn(-1f, 1f)
        }

        fftInPlace(re, im)

        val half = FFT_SIZE / 2
        val norm = 2f / (FFT_SIZE * 0.5f)
        val minBin = 1f
        val maxBin = (half - 1).toFloat()

        for (b in 0 until BANDS) {
            val t0 = b.toFloat() / BANDS
            val t1 = (b + 1).toFloat() / BANDS
            val start = floor(minBin * (maxBin / minBin).pow(t0)).toInt().coerceIn(1, half - 1)
            val end = max(start + 1, floor(minBin * (maxBin / minBin).pow(t1)).toInt() + 1).coerceAtMost(half)
            var peakMag = 0f
            for (k in start until end) {
                val mag = sqrt(re[k] * re[k] + im[k] * im[k]) * norm
                if (mag > peakMag) peakMag = mag
            }
            val db = linearToDb(peakMag)
            val level = ((db + 60f) / 60f).coerceIn(0f, 1f)
            val prev = smoothBands[b]
            smoothBands[b] = if (level > prev) prev + (level - prev) * 0.65f else prev * 0.78f + level * 0.22f
        }

        return AudioFrameLevels(
            leftRmsDb = linearToDb(rmsL),
            rightRmsDb = linearToDb(rmsR),
            leftPeakDb = linearToDb(leftPeak),
            rightPeakDb = linearToDb(rightPeak),
            clipping = maxL >= 0.99f || maxR >= 0.99f,
            spectrum = smoothBands.toList(),
            waveform = wave.toList(),
        )
    }

    private fun fftInPlace(re: FloatArray, im: FloatArray) {
        var j = 0
        for (i in 1 until FFT_SIZE) {
            var bit = FFT_SIZE shr 1
            while ((j and bit) != 0) {
                j = j xor bit
                bit = bit shr 1
            }
            j = j xor bit
            if (i < j) {
                val tr = re[i]
                re[i] = re[j]
                re[j] = tr
                val ti = im[i]
                im[i] = im[j]
                im[j] = ti
            }
        }

        var len = 2
        while (len <= FFT_SIZE) {
            val half = len / 2
            val angle = -2.0 * PI / len
            val wlenRe = cos(angle).toFloat()
            val wlenIm = sin(angle).toFloat()
            var i = 0
            while (i < FFT_SIZE) {
                var wRe = 1f
                var wIm = 0f
                for (k in 0 until half) {
                    val uRe = re[i + k]
                    val uIm = im[i + k]
                    val vRe = re[i + k + half] * wRe - im[i + k + half] * wIm
                    val vIm = re[i + k + half] * wIm + im[i + k + half] * wRe
                    re[i + k] = uRe + vRe
                    im[i + k] = uIm + vIm
                    re[i + k + half] = uRe - vRe
                    im[i + k + half] = uIm - vIm
                    val nextRe = wRe * wlenRe - wIm * wlenIm
                    wIm = wRe * wlenIm + wIm * wlenRe
                    wRe = nextRe
                }
                i += len
            }
            len = len shl 1
        }
    }

    private fun linearToDb(amp: Float): Float {
        if (amp <= 1e-4f) return -60f
        return (20f * log10(amp)).coerceIn(-60f, 0f)
    }

    companion object {
        const val FFT_SIZE = 256
        const val BANDS = 24
        const val WAVE_SAMPLES = 48
    }
}

private enum class AnalyzerViewMode(val label: String) {
    SPLIT("Split"),
    SPECTRUM("Spectrum"),
    WAVEFORM("Wave"),
}

@Composable
fun AudioAnalyzerPanel(levels: AudioFrameLevels, modifier: Modifier = Modifier) {
    var mode by remember { mutableStateOf(AnalyzerViewMode.SPLIT) }
    val primary = MaterialTheme.colorScheme.primary
    val emerald = MaterialTheme.colorScheme.secondary
    val rose = MaterialTheme.colorScheme.error
    val signal = Color(0xFFE8B45C)
    val hairline = MaterialTheme.colorScheme.outlineVariant
    val bgWell = MaterialTheme.colorScheme.background

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(10.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, hairline),
    ) {
        Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        text = "Audio Analyzer",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = if (levels.clipping) {
                            "Clipping detected"
                        } else {
                            "L %.1f dB · R %.1f dB".format(levels.leftRmsDb, levels.rightRmsDb)
                        },
                        style = TextStyle(fontSize = 11.sp, fontFeatureSettings = "tnum"),
                        color = if (levels.clipping) rose else MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }

                Surface(
                    shape = RoundedCornerShape(7.dp),
                    color = bgWell,
                    border = BorderStroke(1.dp, hairline),
                ) {
                    Row(modifier = Modifier.padding(2.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                        AnalyzerViewMode.entries.forEach { m ->
                            val active = mode == m
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(if (active) MaterialTheme.colorScheme.primaryContainer else Color.Transparent)
                                    .clickable { mode = m }
                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                            ) {
                                Text(
                                    text = m.label,
                                    fontSize = 10.sp,
                                    fontWeight = FontWeight.Medium,
                                    color = if (active) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }

            if (mode == AnalyzerViewMode.SPLIT || mode == AnalyzerViewMode.SPECTRUM) {
                Surface(
                    shape = RoundedCornerShape(8.dp),
                    color = bgWell,
                    border = BorderStroke(1.dp, hairline),
                ) {
                    Column(modifier = Modifier.padding(horizontal = 8.dp, vertical = 8.dp)) {
                        Canvas(modifier = Modifier.fillMaxWidth().height(92.dp)) {
                            val bands = levels.spectrum
                            val count = max(1, bands.size)
                            val gap = 4.dp.toPx()
                            val barW = max(2f, (size.width - gap * (count - 1)) / count)

                            // Quiet horizontal dB grid lines
                            listOf(0.2f, 0.5f, 0.8f).forEach { frac ->
                                val y = size.height * frac
                                drawLine(
                                    color = hairline,
                                    start = Offset(0f, y),
                                    end = Offset(size.width, y),
                                    strokeWidth = 1f,
                                )
                            }

                            val grad = Brush.verticalGradient(
                                colors = listOf(rose, signal, primary, emerald),
                                startY = 0f,
                                endY = size.height,
                            )

                            for (i in 0 until count) {
                                val v = bands[i].coerceIn(0f, 1f)
                                val x = i * (barW + gap)
                                val barH = max(3f, v * size.height)
                                val y = size.height - barH

                                drawRect(
                                    color = hairline.copy(alpha = 0.25f),
                                    topLeft = Offset(x, 0f),
                                    size = Size(barW, size.height),
                                )
                                drawRoundRect(
                                    brush = grad,
                                    topLeft = Offset(x, y),
                                    size = Size(barW, barH),
                                    cornerRadius = CornerRadius(3f, 3f),
                                )
                                if (v > 0.04f) {
                                    drawRect(
                                        color = if (v > 0.88f) rose else signal,
                                        topLeft = Offset(x, max(0f, y - 2.5f)),
                                        size = Size(barW, 2.5f),
                                    )
                                }
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            listOf("60 Hz", "250 Hz", "1 kHz", "4 kHz", "16 kHz").forEach { lbl ->
                                Text(lbl, fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        }
                    }
                }
            }

            if (mode == AnalyzerViewMode.SPLIT || mode == AnalyzerViewMode.WAVEFORM) {
                Surface(
                    shape = RoundedCornerShape(8.dp),
                    color = bgWell,
                    border = BorderStroke(1.dp, hairline),
                ) {
                    Canvas(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(64.dp)
                            .padding(horizontal = 8.dp, vertical = 6.dp),
                    ) {
                        val pts = levels.waveform
                        val midY = size.height / 2f
                        drawLine(
                            color = hairline,
                            start = Offset(0f, midY),
                            end = Offset(size.width, midY),
                            strokeWidth = 1f,
                        )
                        if (pts.size >= 2) {
                            val strokePath = Path()
                            val fillPath = Path()
                            for (i in pts.indices) {
                                val x = i.toFloat() / (pts.size - 1) * size.width
                                val amp = (pts[i] * 1.4f).coerceIn(-1f, 1f)
                                val y = midY - amp * (size.height * 0.45f)
                                if (i == 0) {
                                    strokePath.moveTo(x, y)
                                    fillPath.moveTo(x, midY)
                                    fillPath.lineTo(x, y)
                                } else {
                                    strokePath.lineTo(x, y)
                                    fillPath.lineTo(x, y)
                                }
                            }
                            fillPath.lineTo(size.width, midY)
                            fillPath.close()

                            val strokeColor = if (levels.clipping) rose else primary
                            drawPath(path = fillPath, color = strokeColor.copy(alpha = 0.14f))
                            drawPath(
                                path = strokePath,
                                color = strokeColor,
                                style = Stroke(width = 2.2f, cap = StrokeCap.Round, join = StrokeJoin.Round),
                            )
                        }
                    }
                }
            }

            // Compact L / R peak bars
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                LevelMeterRow("Left", levels.leftRmsDb, levels.leftPeakDb, levels.clipping, emerald, signal, rose)
                LevelMeterRow("Right", levels.rightRmsDb, levels.rightPeakDb, levels.clipping, emerald, signal, rose)
            }
        }
    }
}

@Composable
private fun LevelMeterRow(
    label: String,
    rmsDb: Float,
    peakDb: Float,
    clipping: Boolean,
    emerald: Color,
    signal: Color,
    rose: Color,
) {
    val rmsNorm = ((rmsDb + 60f) / 60f).coerceIn(0f, 1f)
    val peakNorm = ((peakDb + 60f) / 60f).coerceIn(0f, 1f)
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.width(32.dp))
        Box(
            modifier = Modifier
                .weight(1f)
                .height(6.dp)
                .clip(RoundedCornerShape(999.dp))
                .background(MaterialTheme.colorScheme.outlineVariant),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(min(1f, rmsNorm))
                    .fillMaxHeight()
                    .background(if (clipping) rose else emerald),
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth(peakNorm)
                    .fillMaxHeight(),
                contentAlignment = Alignment.CenterEnd,
            ) {
                Box(modifier = Modifier.width(2.dp).fillMaxHeight().background(signal))
            }
        }
        Text(
            "%.1f dB".format(peakDb),
            style = TextStyle(fontSize = 10.sp, fontFeatureSettings = "tnum"),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.width(44.dp),
        )
    }
}
