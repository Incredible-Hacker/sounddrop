package com.sounddrop.app.discovery

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import java.net.InetSocketAddress
import java.net.Socket

data class DiscoveredHost(
    val name: String,
    val host: String,
    val port: Int,
    val fingerprint: String = "",
    val isUsb: Boolean = false,
)

class HostDiscovery(context: Context) {
    private val nsdManager = context.getSystemService(Context.NSD_SERVICE) as NsdManager
    private val _hosts = MutableStateFlow<List<DiscoveredHost>>(emptyList())
    val hosts: StateFlow<List<DiscoveredHost>> = _hosts

    private val _usbAvailable = MutableStateFlow(false)
    val usbAvailable: StateFlow<Boolean> = _usbAvailable

    private var discoveryListener: NsdManager.DiscoveryListener? = null

    suspend fun probeUsbTunnel(port: Int = 59420): Boolean = withContext(Dispatchers.IO) {
        val ok = try {
            Socket().use { s ->
                s.connect(InetSocketAddress("127.0.0.1", port), 350)
                true
            }
        } catch (_: Exception) {
            false
        }
        _usbAvailable.value = ok
        ok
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
