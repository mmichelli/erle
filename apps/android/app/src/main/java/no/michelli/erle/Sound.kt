package no.michelli.erle

import android.media.MediaCodec
import android.media.MediaDataSource
import android.media.MediaExtractor
import android.media.MediaFormat
import java.nio.ByteOrder
import java.nio.ShortBuffer

/** A recording, as the plain sound a recogniser takes: 16 bits, one channel, 16,000 a second. */
object Sound {
    const val RATE = 16_000

    /** Null if it cannot be read. It is only ever in memory. */
    fun of(voice: ByteArray): ShortArray? {
        val from = MediaExtractor()
        var codec: MediaCodec? = null
        return try {
            from.setDataSource(object : MediaDataSource() {
                override fun readAt(at: Long, to: ByteArray, offset: Int, size: Int): Int {
                    if (at >= voice.size) return -1
                    val n = minOf(size, voice.size - at.toInt())
                    voice.copyInto(to, offset, at.toInt(), at.toInt() + n)
                    return n
                }
                override fun getSize() = voice.size.toLong()
                override fun close() {}
            })
            val format = from.getTrackFormat(0)
            from.selectTrack(0)
            val on = MediaCodec.createDecoderByType(format.getString(MediaFormat.KEY_MIME)!!).also { codec = it }
            on.configure(format, null, null, 0)
            on.start()
            plain(on, from, format)
        } catch (e: Exception) { null } finally {
            codec?.release()
            from.release()
        }
    }

    private fun plain(on: MediaCodec, from: MediaExtractor, format: MediaFormat): ShortArray {
        fun one(f: MediaFormat) = Plain(f.getInteger(MediaFormat.KEY_SAMPLE_RATE), f.getInteger(MediaFormat.KEY_CHANNEL_COUNT))
        var plain = one(format)
        val info = MediaCodec.BufferInfo()
        var fed = false
        var idle = 0
        while (true) {
            if (!fed) on.dequeueInputBuffer(WAIT).takeIf { it >= 0 }?.let { i ->
                val n = from.readSampleData(on.getInputBuffer(i)!!, 0)
                fed = n < 0
                on.queueInputBuffer(i, 0, maxOf(n, 0), maxOf(from.sampleTime, 0), if (fed) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0)
                from.advance()
            }
            val o = on.dequeueOutputBuffer(info, WAIT)
            // It decodes at the rate it likes, and says so before the first of it.
            if (o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) plain = one(on.outputFormat)
            if (o < 0) { check(++idle < 1000); continue }
            idle = 0
            on.getOutputBuffer(o)!!.apply { position(info.offset); limit(info.offset + info.size) }.order(ByteOrder.nativeOrder()).asShortBuffer().let(plain::add)
            on.releaseOutputBuffer(o, false)
            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return plain.all()
        }
    }

    private const val WAIT = 10_000L

    /** Where the last of the talking is. What comes after is as good as silence, and need not be heard. */
    fun talking(sound: ShortArray): Int {
        val loudest = sound.maxOfOrNull { kotlin.math.abs(it.toInt()) } ?: return 0
        return sound.indexOfLast { kotlin.math.abs(it.toInt()) * 30 > loudest } + 1
    }
}

/**
 * Sound of another rate or more channels, made plain a piece at a time. It was recorded at
 * [Sound.RATE], so at a higher rate there is nothing in it that is lost by leaving samples out.
 */
class Plain(rate: Int, private val channels: Int) {
    private val step = rate.toDouble() / Sound.RATE
    private var out = ShortArray(Sound.RATE * 8)
    private var size = 0
    private var seen = 0L
    private var before = 0
    private var next = 0.0

    fun add(some: ShortBuffer) {
        while (some.remaining() >= channels) {
            var sum = 0
            repeat(channels) { sum += some.get() }
            val now = sum / channels
            while (next <= seen) {
                if (size == out.size) out = out.copyOf(size * 2)
                val back = seen - next
                out[size++] = (now + (before - now) * back).toInt().toShort()
                next += step
            }
            before = now
            seen++
        }
    }

    fun all() = out.copyOf(size)
}
