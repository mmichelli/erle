package no.michelli.erle

import java.io.IOException
import java.net.ConnectException
import java.net.HttpURLConnection
import java.net.MalformedURLException
import java.net.SocketTimeoutException
import java.net.URI
import java.net.URL
import java.net.UnknownHostException
import javax.net.ssl.SSLException

/**
 * One question to the service on the laptop, and its answer. What can be asked is in docs/api.md.
 *
 * Nothing here knows about Android, so it is tried against the real service without a phone.
 */
object Laptop {
    private const val CONNECT = 8000

    sealed class Reply {
        data class Body(val text: String) : Reply()
        data class Failed(val why: String, val reached: Boolean = true) : Reply()
    }

    /**
     * An address as it was typed, as a URL. With no scheme it is plain http on a private network,
     * where the VPN or the house is the encryption, and https anywhere else.
     */
    fun address(typed: String): String {
        val t = typed.trim().trimEnd('/')
        return when {
            t.isEmpty() -> ""
            t.startsWith("http://") || t.startsWith("https://") -> t
            isPrivate(t) -> "http://$t"
            else -> "https://$t"
        }
    }

    /** The address without its scheme, for a message about it. */
    fun where(url: String): String = url.substringAfter("://", url).substringBefore("/")

    /**
     * Whether an address is on a private network: a private or VPN range, this machine, or a name
     * that only a local network answers to.
     */
    fun isPrivate(address: String): Boolean {
        val url = if ("://" in address) address else "http://$address"
        val host = try { URI(url).host } catch (e: Exception) { null } ?: return false
        val name = host.trim('[', ']').lowercase()
        if (':' in name) return name == "::1" || name.startsWith("fc") || name.startsWith("fd") || name.startsWith("fe80:")
        val parts = name.split(".").map { it.toIntOrNull() }
        if (parts.size == 4 && parts.all { it != null && it in 0..255 }) {
            val (a, b) = parts.map { it!! }
            return a == 10 || a == 127 || (a == 172 && b in 16..31) || (a == 192 && b == 168) ||
                (a == 100 && b in 64..127) || (a == 169 && b == 254)
        }
        return '.' !in name || LOCAL.any { name.endsWith(it) }
    }

    private val LOCAL = listOf(".local", ".lan", ".home.arpa", ".internal", ".ts.net")

    fun ask(base: String, path: String, key: String, body: ByteArray, kind: String, wait: Int): Reply {
        if (base.startsWith("http://") && !isPrivate(base)) return Reply.Failed(
            "${where(base)} is not on a private network, so the key is not sent there without https.", reached = false)
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(base + path).openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                doOutput = true
                // A redirect would take the key along to wherever it points.
                instanceFollowRedirects = false
                connectTimeout = CONNECT
                readTimeout = wait
                setRequestProperty("X-Erle-Key", key)
                setRequestProperty("Content-Type", kind)
                setFixedLengthStreamingMode(body.size)
            }
            conn.outputStream.use { it.write(body) }
            when (val code = conn.responseCode) {
                200 -> Reply.Body(conn.inputStream.bufferedReader().readText())
                else -> Reply.Failed(why(code, path, where(base)))
            }
        } catch (e: MalformedURLException) {
            Reply.Failed("\"$base\" is not an address", reached = false)
        } catch (e: SSLException) {
            Reply.Failed("${where(base)} has no https that can be trusted", reached = false)
        } catch (e: SocketTimeoutException) {
            Reply.Failed("${where(base)} did not answer", reached = false)
        } catch (e: ConnectException) {
            Reply.Failed("Nothing is listening on ${where(base)}", reached = false)
        } catch (e: UnknownHostException) {
            Reply.Failed("Cannot find ${where(base)}", reached = false)
        } catch (e: IOException) {
            Reply.Failed(e.message ?: "The connection failed", reached = false)
        } finally {
            conn?.disconnect()
        }
    }

    fun why(code: Int, path: String, host: String): String = when (code) {
        403 -> "Key refused. Check it in Settings."
        404 -> "$host has no $path. The laptop is older than this app."
        413 -> "That was too long to send."
        502, 503, 504 -> "$host is there, but Erle is not running on it."
        else -> "$host answered $code."
    }
}
