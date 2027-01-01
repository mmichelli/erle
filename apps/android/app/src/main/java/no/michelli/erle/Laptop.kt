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
        /** [sent] is whether all of the question went out. Then it may have been done, even if nothing came back. */
        data class Failed(val why: String, val reached: Boolean = true, val code: Int = 0, val error: String = "", val sent: Boolean = true) : Reply() {
            /** Something answers there, and nothing can listen: the recogniser is off, or Erle behind a web server is. */
            val deaf get() = error == NOT_HEARD || error.isEmpty() && code in 502..503
        }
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
            "The address has to start with https://", reached = false, sent = false)
        var conn: HttpURLConnection? = null
        var sent = false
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
            conn.outputStream.use { it.write(body); sent = true }
            when (val code = conn.responseCode) {
                200 -> Reply.Body(conn.inputStream.bufferedReader().readText())
                else -> {
                    val said = conn.errorStream?.use { it.bufferedReader().readText() } ?: ""
                    Reply.Failed(why(code, said, where(base)), code = code, error = Json.field(said, "error") ?: "")
                }
            }
        } catch (e: MalformedURLException) {
            Reply.Failed("$base isn’t an address", reached = false, sent = sent)
        } catch (e: SSLException) {
            Reply.Failed("${where(base)} isn’t secure, so Erle didn’t connect", reached = false, sent = sent)
        } catch (e: SocketTimeoutException) {
            Reply.Failed("${where(base)} didn’t answer", reached = false, sent = sent)
        } catch (e: ConnectException) {
            Reply.Failed("Erle isn’t running on ${where(base)}", reached = false, sent = sent)
        } catch (e: UnknownHostException) {
            Reply.Failed("Couldn’t find ${where(base)}", reached = false, sent = sent)
        } catch (e: IOException) {
            Reply.Failed("Couldn’t connect to ${where(base)}", reached = false, sent = sent)
        } finally {
            conn?.disconnect()
        }
    }

    /** The key is right, and this is done to the owner's computer. */
    const val NOT_YOURS = "not yours"

    /** The laptop has the recording and nothing to listen to it with just now. */
    const val NOT_HEARD = "not heard"

    /** Why not, as the laptop [said] it. One of before 0.1.2 sends only the code, and what is no Erle neither. */
    fun why(code: Int, said: String, host: String): String {
        Json.field(said, "say")?.let { return it.replace('\'', '’') }
        val error = Json.field(said, "error")
        return when {
            error == "key" -> "That key isn’t right"
            error == "no editor" -> "The AI editor is off"
            error == NOT_HEARD -> "Couldn’t turn that recording into text"
            error == "nothing said" -> "Didn’t catch that. Try again"
            error == "no folder" -> "Erle doesn’t know where your notes are yet"
            error == null && code == 404 -> "Your laptop needs a newer Erle"
            error == null && code == 413 -> "That’s too long to send"
            error == null && code in 502..504 -> "Erle isn’t running on $host"
            else -> "Something went wrong ($code)"
        }
    }
}
