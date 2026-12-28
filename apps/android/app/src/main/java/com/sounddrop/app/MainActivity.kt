package com.sounddrop.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.sounddrop.app.data.PairingParser
import com.sounddrop.app.discovery.HostDiscovery
import com.sounddrop.app.service.SoundDropService
import com.sounddrop.app.ui.AudioAnalyzerPanel
import com.sounddrop.app.ui.SoundDropTheme
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    private lateinit var discovery: HostDiscovery

    private val micPermLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        discovery = HostDiscovery(this)
        discovery.startLanDiscovery()

        val deepLinkUri = intent?.data?.toString()
        val parsed = deepLinkUri?.let { PairingParser.parseUri(it) }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
            ) {
                micPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }

        setContent {
            SoundDropTheme {
                Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    SoundDropScreen(
                        discovery = discovery,
                        initialHost = parsed?.host ?: "",
                        initialPin = parsed?.pin ?: "",
                        onRequestMicPermission = {
                            micPermLauncher.launch(Manifest.permission.RECORD_AUDIO)
                        },
                        onOpenTetherSettings = {
                            val tetherIntent = Intent("android.settings.TETHER_SETTINGS")
                            val started = runCatching { startActivity(tetherIntent) }.isSuccess
                            if (!started) {
                                runCatching { startActivity(Intent(Settings.ACTION_WIRELESS_SETTINGS)) }
                            }
                        },
                        onConnect = { host, port, pin, isUsb, frameMs, enableMic, exclusive ->
                            val svc = Intent(this, SoundDropService::class.java).apply {
                                action = SoundDropService.ACTION_START
                                putExtra(SoundDropService.EXTRA_HOST, host)
                                putExtra(SoundDropService.EXTRA_PORT, port)
                                putExtra(SoundDropService.EXTRA_PIN, pin)
                                putExtra(SoundDropService.EXTRA_USB, isUsb)
                                putExtra(SoundDropService.EXTRA_FRAME_MS, frameMs)
                                putExtra(SoundDropService.EXTRA_MIC, enableMic)
                                putExtra(SoundDropService.EXTRA_EXCLUSIVE, exclusive)
                            }
                            ContextCompat.startForegroundService(this, svc)
                        },
                        onVolumeChange = { vol ->
                            startService(
                                Intent(this, SoundDropService::class.java).apply {
                                    action = SoundDropService.ACTION_VOLUME
                                    putExtra(SoundDropService.EXTRA_VOLUME, vol)
                                },
                            )
                        },
                        onDisconnect = {
                            startService(
                                Intent(this, SoundDropService::class.java).apply {
                                    action = SoundDropService.ACTION_STOP
                                },
                            )
                        },
                    )
                }
            }
        }
    }

    override fun onDestroy() {
        discovery.stopLanDiscovery()
        super.onDestroy()
    }
}

@Composable
private fun SoundDropScreen(
    discovery: HostDiscovery,
    initialHost: String,
    initialPin: String,
    onRequestMicPermission: () -> Unit,
    onOpenTetherSettings: () -> Unit,
    onConnect: (String, Int, String, Boolean, Int, Boolean, Boolean) -> Unit,
    onVolumeChange: (Float) -> Unit,
    onDisconnect: () -> Unit,
) {
    val stream by SoundDropService.state.collectAsState()
    val lanHosts by discovery.hosts.collectAsState()
    val usbReady by discovery.usbAvailable.collectAsState()
    val usbTether by discovery.usbTetherState.collectAsState()

    var host by remember { mutableStateOf(initialHost) }
    var pin by remember { mutableStateOf(initialPin) }
    var frameMs by remember { mutableIntStateOf(10) }
    var enableMic by remember { mutableStateOf(false) }
    var preferExclusive by remember { mutableStateOf(true) }

    val signalAmber = Color(0xFFE8B45C)

    LaunchedEffect(Unit) {
        while (true) {
            discovery.probeUsbTunnel()
            discovery.probeUsbTethering()
            delay(2500)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        // Compact Veritron masthead
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 2.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(RoundedCornerShape(7.dp))
                        .background(MaterialTheme.colorScheme.primary),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "SD",
                        color = MaterialTheme.colorScheme.onPrimary,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                Column {
                    Text(
                        text = "SoundDrop",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "SDP/1 · AAudio Low-Latency",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            Surface(
                shape = CircleShape,
                color = MaterialTheme.colorScheme.surface,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(
                                if (stream.connected) signalAmber
                                else MaterialTheme.colorScheme.onSurfaceVariant,
                            ),
                    )
                    Text(
                        text = if (stream.connected) "Live" else "Standby",
                        style = MaterialTheme.typography.labelSmall,
                        color = if (stream.connected) MaterialTheme.colorScheme.onSurface
                        else MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        // USB Tethering Banner
        if (usbTether.active && !stream.connected) {
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = MaterialTheme.colorScheme.primaryContainer,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.35f)),
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "USB Tethering Active",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                    if (usbTether.pcCandidates.isNotEmpty()) {
                        val pcIp = usbTether.pcCandidates.first()
                        Text(
                            "PC detected at $pcIp over USB.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                        Button(
                            onClick = {
                                host = pcIp
                                frameMs = 5
                                onConnect(pcIp, 59420, pin, false, 5, enableMic, preferExclusive)
                            },
                            enabled = PairingParser.isValidPin(pin),
                            shape = RoundedCornerShape(8.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Connect via USB Tethering (5ms)")
                        }
                    } else {
                        Text(
                            "Phone USB IP: ${usbTether.localIp ?: "active"} — allow USB interface in PC firewall or enter PC USB IP below.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            }
        }

        // USB ADB Banner
        if (usbReady && !stream.connected) {
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = MaterialTheme.colorScheme.secondaryContainer,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.secondary.copy(alpha = 0.35f)),
            ) {
                Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "USB ADB Tunnel Ready",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onSecondaryContainer,
                    )
                    Text(
                        "127.0.0.1:59420 reachable over cable.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Button(
                        onClick = { onConnect("127.0.0.1", 59420, pin, true, frameMs, enableMic, preferExclusive) },
                        enabled = PairingParser.isValidPin(pin),
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Connect via USB ADB")
                    }
                }
            }
        }

        if (stream.connected) {
            // Flat 3-column KPI strip (Veritron style)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                MetricWell("RTT", "%.1f".format(stream.rttMs), "ms", false, signalAmber, Modifier.weight(1f))
                MetricWell("Jitter", "%.1f".format(stream.jitterMs), "ms", stream.jitterMs > 20f, signalAmber, Modifier.weight(1f))
                MetricWell("Loss", "%.1f".format(stream.packetLossPct), "%", stream.packetLossPct >= 1f, signalAmber, Modifier.weight(1f))
            }

            // Live FFT Spectrum + Waveform Analyzer
            AudioAnalyzerPanel(levels = stream.levels)

            // Playback controls & session metadata
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = MaterialTheme.colorScheme.surface,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(
                                text = if (stream.transport == "usb_tcp") "USB ADB Stream" else "LAN / Tethering Stream",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = "${stream.host} · ${stream.codec.uppercase()} · Buffer %.0f ms".format(stream.bufferMs),
                                style = TextStyle(fontSize = 11.sp, fontFeatureSettings = "tnum"),
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }

                    Column {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text("Volume", style = MaterialTheme.typography.labelMedium)
                            Text(
                                "${(stream.volume * 100).toInt()}%",
                                style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium, fontFeatureSettings = "tnum"),
                            )
                        }
                        Slider(
                            value = stream.volume,
                            onValueChange = onVolumeChange,
                            valueRange = 0f..1.5f,
                        )
                    }

                    Button(
                        onClick = onDisconnect,
                        shape = RoundedCornerShape(8.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MaterialTheme.colorScheme.errorContainer,
                            contentColor = MaterialTheme.colorScheme.onErrorContainer,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Disconnect")
                    }
                }
            }
        } else {
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = MaterialTheme.colorScheme.surface,
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        "Connect to PC",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                    )

                    if (lanHosts.isNotEmpty()) {
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                "DISCOVERED ON LAN",
                                style = TextStyle(fontSize = 10.sp, fontWeight = FontWeight.Medium),
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            lanHosts.forEachIndexed { idx, d ->
                                val selected = host == d.host
                                Surface(
                                    onClick = { host = d.host },
                                    shape = RoundedCornerShape(8.dp),
                                    color = if (selected) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.background,
                                    border = BorderStroke(
                                        1.dp,
                                        if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant,
                                    ),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Text(
                                            "%02d".format(idx + 1),
                                            style = TextStyle(fontSize = 11.sp, fontFeatureSettings = "tnum"),
                                            color = if (selected) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                        Text(
                                            d.name,
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Medium,
                                            modifier = Modifier.weight(1f),
                                        )
                                        Text(
                                            d.host,
                                            style = TextStyle(fontSize = 11.sp, fontFeatureSettings = "tnum"),
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    OutlinedTextField(
                        value = host,
                        onValueChange = { host = it },
                        label = { Text("PC IP address (or 127.0.0.1 for USB)") },
                        singleLine = true,
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = pin,
                        onValueChange = { if (it.length <= 6) pin = it },
                        label = { Text("6-digit pairing PIN") },
                        singleLine = true,
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.fillMaxWidth(),
                    )

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(5, 10, 20).forEach { ms ->
                            FilterChip(
                                selected = frameMs == ms,
                                onClick = { frameMs = ms },
                                label = {
                                    Text(
                                        "${ms}ms",
                                        style = TextStyle(fontSize = 12.sp, fontFeatureSettings = "tnum"),
                                    )
                                },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = MaterialTheme.colorScheme.primaryContainer,
                                    selectedLabelColor = MaterialTheme.colorScheme.onPrimaryContainer,
                                ),
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Phone Mic → PC", style = MaterialTheme.typography.bodySmall)
                        Switch(
                            checked = enableMic,
                            onCheckedChange = { checked ->
                                if (checked) onRequestMicPermission()
                                enableMic = checked
                            },
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("AAudio Exclusive Mode", style = MaterialTheme.typography.bodySmall)
                        Switch(checked = preferExclusive, onCheckedChange = { preferExclusive = it })
                    }

                    Spacer(modifier = Modifier.height(2.dp))
                    Button(
                        onClick = {
                            val isUsb = host.trim() == "127.0.0.1"
                            onConnect(host.trim(), 59420, pin.trim(), isUsb, frameMs, enableMic, preferExclusive)
                        },
                        enabled = host.isNotBlank() && PairingParser.isValidPin(pin),
                        shape = RoundedCornerShape(8.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Connect Securely")
                    }

                    OutlinedButton(
                        onClick = onOpenTetherSettings,
                        shape = RoundedCornerShape(8.dp),
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("USB Tethering Settings")
                    }

                    if (stream.statusText != "Idle") {
                        Text(
                            text = stream.statusText,
                            style = TextStyle(fontSize = 11.sp, fontFeatureSettings = "tnum"),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MetricWell(
    label: String,
    value: String,
    unit: String,
    warn: Boolean,
    signalColor: Color,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(10.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
            Text(
                label.uppercase(),
                style = TextStyle(fontSize = 10.sp, fontWeight = FontWeight.Medium, letterSpacing = 0.5.sp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(modifier = Modifier.height(4.dp))
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    value,
                    style = TextStyle(
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Normal,
                        fontFeatureSettings = "tnum",
                    ),
                    color = if (warn) signalColor else MaterialTheme.colorScheme.onSurface,
                )
                Text(
                    unit,
                    style = TextStyle(fontSize = 11.sp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 3.dp),
                )
            }
        }
    }
}
