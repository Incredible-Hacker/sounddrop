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
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.sounddrop.app.data.PairingParser
import com.sounddrop.app.discovery.HostDiscovery
import com.sounddrop.app.service.SoundDropService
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
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            text = "SoundDrop",
            style = MaterialTheme.typography.headlineMedium,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = "Encrypted low-latency PC ↔ Android audio (AAudio + SDP/1)",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.7f),
        )

        if (usbTether.active && !stream.connected) {
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.14f)),
            ) {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "USB Tethering Active",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    if (usbTether.pcCandidates.isNotEmpty()) {
                        val pcIp = usbTether.pcCandidates.first()
                        Text(
                            "Detected PC at $pcIp over USB tethering (zero Wi-Fi jitter).",
                            style = MaterialTheme.typography.bodySmall,
                        )
                        Button(
                            onClick = {
                                host = pcIp
                                frameMs = 5
                                onConnect(pcIp, 59420, pin, false, 5, enableMic, preferExclusive)
                            },
                            enabled = PairingParser.isValidPin(pin),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Connect over USB Tethering (5ms Ultra-Low)")
                        }
                    } else {
                        Text(
                            "Phone USB IP: ${usbTether.localIp ?: "active"}. Check PC firewall allows the USB interface, or enter your PC's USB IP below.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            }
        }

        if (usbReady && !stream.connected) {
            Card(
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondary.copy(alpha = 0.15f)),
            ) {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "PC via USB Cable Ready",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        "Zero Wi-Fi jitter detected on ADB tunnel (127.0.0.1:59420). Enter your PIN to connect.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Button(
                        onClick = { onConnect("127.0.0.1", 59420, pin, true, frameMs, enableMic, preferExclusive) },
                        enabled = PairingParser.isValidPin(pin),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Connect over USB (Ultra-Low Latency)")
                    }
                }
            }
        }

        if (stream.connected) {
            Card(shape = RoundedCornerShape(20.dp)) {
                Column(modifier = Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        text = if (stream.transport == "usb_tcp") "Streaming via USB Cable" else "Streaming via LAN",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.secondary,
                    )
                    Text("Host: ${stream.host} · Codec: ${stream.codec.uppercase()}")

                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        MetricTile("Jitter", "%.1f ms".format(stream.jitterMs))
                        MetricTile("Buffer", "%.0f ms".format(stream.bufferMs))
                        MetricTile("Loss", "%.1f%%".format(stream.packetLossPct))
                    }

                    Text("Volume: ${(stream.volume * 100).toInt()}%")
                    Slider(
                        value = stream.volume,
                        onValueChange = onVolumeChange,
                        valueRange = 0f..1.5f,
                    )

                    Button(
                        onClick = onDisconnect,
                        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Disconnect")
                    }
                }
            }
        } else {
            Card(shape = RoundedCornerShape(20.dp)) {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text("Connect to PC", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)

                    if (lanHosts.isNotEmpty()) {
                        Text("Discovered on LAN", style = MaterialTheme.typography.labelMedium)
                        lanHosts.forEach { d ->
                            FilterChip(
                                selected = host == d.host,
                                onClick = { host = d.host },
                                label = { Text("${d.name} (${d.host})") },
                            )
                        }
                    }

                    OutlinedTextField(
                        value = host,
                        onValueChange = { host = it },
                        label = { Text("PC IP Address (or 127.0.0.1 for USB)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = pin,
                        onValueChange = { if (it.length <= 6) pin = it },
                        label = { Text("6-Digit Pairing PIN") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(5, 10, 20).forEach { ms ->
                            FilterChip(
                                selected = frameMs == ms,
                                onClick = { frameMs = ms },
                                label = { Text("${ms}ms") },
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Phone Mic → PC (Bidirectional)", style = MaterialTheme.typography.bodyMedium)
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
                        Text("AAudio Exclusive Mode", style = MaterialTheme.typography.bodyMedium)
                        Switch(checked = preferExclusive, onCheckedChange = { preferExclusive = it })
                    }

                    Spacer(modifier = Modifier.height(4.dp))
                    Button(
                        onClick = {
                            val isUsb = host.trim() == "127.0.0.1"
                            onConnect(host.trim(), 59420, pin.trim(), isUsb, frameMs, enableMic, preferExclusive)
                        },
                        enabled = host.isNotBlank() && PairingParser.isValidPin(pin),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Connect Securely")
                    }

                    OutlinedButton(
                        onClick = onOpenTetherSettings,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("USB Tethering Settings")
                    }

                    if (stream.statusText != "Idle") {
                        Text(
                            text = "Status: ${stream.statusText}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.7f),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MetricTile(label: String, value: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(label, style = MaterialTheme.typography.labelSmall)
        Text(value, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
    }
}
