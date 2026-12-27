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
        data class Failed(val why: String, val reached: Boolean = true, val code: Int = 0, val error: String = "") : Reply()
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

    /** An invitation, `erle://address/key`, as the two things in it. Null if it is none. */
    fun invited(link: String): Pair<String, String>? {
        val t = link.trim()
        if (!t.startsWith(INVITATION)) return null
        val parts = t.removePrefix(INVITATION).trimEnd('/').split('/')
        // What stands before an @ would be shown as if it were the address.
        if (parts.size != 2 || parts.any { it.isEmpty() } || t.any { it.isWhitespace() || it in "@?#\\" }) return null
        return parts[0] to parts[1]
    }

    const val INVITATION = "erle://"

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
            "${where(base)} needs https", reached = false)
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
                else -> {
                    val said = conn.errorStream?.use { it.bufferedReader().readText() } ?: ""
                    val error = Json.field(said, "error") ?: ""
                    val why = if (error == NOT_YOURS) "Only the owner can do that" else why(code, where(base))
                    Reply.Failed(why, code = code, error = error)
                }
            }
        } catch (e: MalformedURLException) {
            Reply.Failed("Not an address: $base", reached = false)
        } catch (e: SSLException) {
            Reply.Failed("${where(base)} has no valid certificate", reached = false)
        } catch (e: SocketTimeoutException) {
            Reply.Failed("No answer from ${where(base)}", reached = false)
        } catch (e: ConnectException) {
            Reply.Failed("Erle is not running on ${where(base)}", reached = false)
        } catch (e: UnknownHostException) {
            Reply.Failed("${where(base)} not found", reached = false)
        } catch (e: IOException) {
            Reply.Failed("No connection to ${where(base)}", reached = false)
        } finally {
            conn?.disconnect()
        }
    }

    /** The key is right, and this is done to the owner's computer. */
    const val NOT_YOURS = "not yours"

    fun why(code: Int, host: String): String = when (code) {
        403 -> "Wrong key"
        404 -> "Erle on the laptop is too old"
        413 -> "The recording is too long"
        502, 503, 504 -> "Erle is not running on $host"
        else -> "$host answered $code"
    }
}
