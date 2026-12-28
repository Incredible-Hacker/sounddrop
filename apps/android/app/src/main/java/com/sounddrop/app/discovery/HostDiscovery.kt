package com.sounddrop.app.discovery

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import java.io.File
import java.net.Inet4Address
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket

data class DiscoveredHost(
    val name: String,
    val host: String,
    val port: Int,
    val fingerprint: String = "",
    val isUsb: Boolean = false,
)

data class UsbTetherState(
    val active: Boolean = false,
    val localIp: String? = null,
    val pcCandidates: List<String> = emptyList(),
)

class HostDiscovery(context: Context) {
    private val nsdManager = context.getSystemService(Context.NSD_SERVICE) as NsdManager
    private val _hosts = MutableStateFlow<List<DiscoveredHost>>(emptyList())
    val hosts: StateFlow<List<DiscoveredHost>> = _hosts

    private val _usbAvailable = MutableStateFlow(false)
    val usbAvailable: StateFlow<Boolean> = _usbAvailable

    private val _usbTetherState = MutableStateFlow(UsbTetherState())
    val usbTetherState: StateFlow<UsbTetherState> = _usbTetherState

    private var discoveryListener: NsdManager.DiscoveryListener? = null

    suspend fun probeUsbTunnel(port: Int = 59420): Boolean = withContext(Dispatchers.IO) {
        val ok = isTcpReachable("127.0.0.1", port, 300)
        _usbAvailable.value = ok
        ok
    }

    suspend fun probeUsbTethering(port: Int = 59420): UsbTetherState = withContext(Dispatchers.IO) {
        val tetherInfo = findUsbTetherLocalIp()
        if (tetherInfo == null) {
            val empty = UsbTetherState(active = false)
            _usbTetherState.value = empty
            return@withContext empty
        }
        val (ifaceName, localIp) = tetherInfo
        val subnetPrefix = localIp.substringBeforeLast('.') + "."
        val candidates = linkedSetOf<String>()

        // Check ARP neighbors on the USB tethering interface
        runCatching {
            File("/proc/net/arp").useLines { lines ->
                lines.drop(1).forEach { line ->
                    val cols = line.trim().split(Regex("\\s+"))
                    if (cols.size >= 6) {
                        val ip = cols[0]
                        val dev = cols[5]
                        if (ip.startsWith(subnetPrefix) && ip != localIp && (dev == ifaceName || dev.startsWith("rndis") || dev.startsWith("usb"))) {
                            candidates.add(ip)
                        }
                    }
                }
            }
        }

        // Also include NSD-discovered hosts on the same subnet
        _hosts.value.forEach { h ->
            if (h.host.startsWith(subnetPrefix) && h.host != localIp) {
                candidates.add(h.host)
            }
        }

        val reachable = candidates.filter { isTcpReachable(it, port, 250) }
        val state = UsbTetherState(
            active = true,
            localIp = localIp,
            pcCandidates = reachable,
        )
        _usbTetherState.value = state
        state
    }

    private fun findUsbTetherLocalIp(): Pair<String, String>? {
        return runCatching {
            val ifaces = NetworkInterface.getNetworkInterfaces() ?: return null
            while (ifaces.hasMoreElements()) {
                val nif = ifaces.nextElement()
                if (!nif.isUp || nif.isLoopback) continue
                val n = nif.name.lowercase()
                val looksLikeUsbTether = n.startsWith("rndis") || n.startsWith("usb") || n.startsWith("ncm") || n.startsWith("eth")
                if (!looksLikeUsbTether) continue
                val addrs = nif.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        val ip = addr.hostAddress ?: continue
                        return@runCatching nif.name to ip
                    }
                }
            }
            null
        }.getOrNull()
    }

    private fun isTcpReachable(host: String, port: Int, timeoutMs: Int): Boolean {
        return try {
            Socket().use { s ->
                s.connect(InetSocketAddress(host, port), timeoutMs)
                true
            }
        } catch (_: Exception) {
            false
        }
    }

    fun startLanDiscovery() {
        stopLanDiscovery()
        val listener = object : NsdManager.DiscoveryListener {
            override fun onStartDiscoveryFailed(serviceType: String?, errorCode: Int) {}
            override fun onStopDiscoveryFailed(serviceType: String?, errorCode: Int) {}
            override fun onDiscoveryStarted(serviceType: String?) {}
            override fun onDiscoveryStopped(serviceType: String?) {}

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                try {
                    @Suppress("DEPRECATION")
                    nsdManager.resolveService(serviceInfo, object : NsdManager.ResolveListener {
                        override fun onResolveFailed(info: NsdServiceInfo?, err: Int) {}
                        override fun onServiceResolved(resolved: NsdServiceInfo) {
                            @Suppress("DEPRECATION")
                            val ip = resolved.host?.hostAddress ?: return
                            val entry = DiscoveredHost(
                                name = resolved.serviceName,
                                host = ip,
                                port = resolved.port,
                            )
                            val current = _hosts.value.filterNot { it.host == ip && it.port == entry.port }
                            _hosts.value = current + entry
                        }
                    })
                } catch (_: Exception) {
                }
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                _hosts.value = _hosts.value.filterNot { it.name == serviceInfo.serviceName }
            }
        }
        discoveryListener = listener
        try {
            nsdManager.discoverServices("_sounddrop._tcp.", NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (_: Exception) {
        }
    }

    fun stopLanDiscovery() {
        discoveryListener?.let {
            try {
                nsdManager.stopServiceDiscovery(it)
            } catch (_: Exception) {
            }
        }
        discoveryListener = null
    }
}
