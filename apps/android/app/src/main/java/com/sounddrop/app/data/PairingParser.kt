package com.sounddrop.app.data

import android.net.Uri

data class PairingTarget(
    val host: String,
    val port: Int,
    val pin: String,
    val name: String,
    val isUsb: Boolean = false,
)

object PairingParser {
    fun parseUri(raw: String): PairingTarget? {
        return try {
            val trimmed = raw.trim()
            if (!trimmed.startsWith("sounddrop://pair")) return null
            val uri = Uri.parse(trimmed)
            val host = uri.getQueryParameter("ip") ?: return null
            val port = uri.getQueryParameter("port")?.toIntOrNull() ?: 59420
            val pin = uri.getQueryParameter("pin") ?: return null
            val name = uri.getQueryParameter("name") ?: host
            PairingTarget(host = host, port = port, pin = pin, name = name, isUsb = host == "127.0.0.1")
        } catch (_: Exception) {
            null
        }
    }

    fun isValidPin(pin: String): Boolean = pin.trim().length == 6 && pin.trim().all { it.isDigit() }
}
