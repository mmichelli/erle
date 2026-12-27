package no.michelli.erle

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/** Files from the releases. Who asks, with what phone and which Erle, is not said. */
object Fetch {
    /** How a download ended: all that there is, cut off on the way, or it is not there. */
    enum class End { WHOLE, CUT, NOT }

    private const val SMALL = 64 * 1024

    private fun open(url: String, plain: Boolean) = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = 15_000
        readTimeout = 30_000
        // Android puts the name of the phone here.
        setRequestProperty("User-Agent", "Erle")
        setRequestProperty("Accept-Encoding", "identity")
        if (!plain && url.startsWith("http:")) throw IOException("only over https")
    }

    /** A redirect does not lead to plain http either. */
    private fun HttpURLConnection.answer(plain: Boolean): Int =
        responseCode.also { if (!plain && url.protocol != "https") throw IOException("only over https") }

    /** A small file, or null if it is not there. Throws where there is no network. */
    fun small(url: String, plain: Boolean = false): ByteArray? {
        val conn = open(url, plain)
        try {
            if (conn.answer(plain) != 200) return null
            val all = ByteArrayOutputStream()
            conn.inputStream.use { from ->
                // Not readNBytes, which came with Android 13.
                val some = ByteArray(8192)
                while (all.size() <= SMALL) {
                    val n = from.read(some)
                    if (n < 0) break
                    all.write(some, 0, n)
                }
            }
            return all.toByteArray().takeIf { it.size <= SMALL }
        } finally { conn.disconnect() }
    }

    /**
     * A file of this [size] into [part], from where the last time it was cut off. [stop] is asked
     * all along. Whether it is the right file is for [Release.New.fits] to say.
     */
    fun into(part: File, url: String, size: Long, plain: Boolean = false, stop: () -> Boolean = { false }): End {
        val had = part.length()
        if (had >= size) return End.WHOLE
        val conn = open(url, plain)
        try {
            if (had > 0) conn.setRequestProperty("Range", "bytes=$had-")
            val more = when (conn.answer(plain)) {
                200 -> false
                206 -> true
                416 -> return End.WHOLE       // there is no more of it
                else -> return End.NOT
            }
            FileOutputStream(part, more).use { out ->
                conn.inputStream.use { from ->
                    val some = ByteArray(1 shl 16)
                    var got = if (more) had else 0
                    val long = conn.contentLengthLong
                    val all = got + long
                    // A byte too many is enough to know that it is another file.
                    while (got <= size) {
                        if (stop()) return End.CUT
                        val n = from.read(some)
                        if (n < 0) break
                        out.write(some, 0, n)
                        got += n
                    }
                    // Hung up on is not always an error.
                    if (long >= 0 && got < minOf(all, size)) return End.CUT
                }
            }
            return End.WHOLE
        } catch (e: IOException) {
            return End.CUT
        } finally { conn.disconnect() }
    }
}
