package no.michelli.erle

import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.media.AudioFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.speech.ModelDownloadListener
import android.speech.RecognitionListener
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.annotation.RequiresApi
import java.util.concurrent.CopyOnWriteArraySet
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The phone's own speech recognition, for when the laptop is out of reach.
 *
 * Only the recogniser that works on the phone itself. Android has another, and that one may send
 * the voice to a company: it is never used here, and without the first the recording waits.
 *
 * It is given the recording Erle made, and not the microphone. That takes Android 13. Nothing it
 * hears is logged.
 */
object Ears {
    /** What this phone can do. [known] is whether it would say which languages it has. */
    data class Can(val onDevice: Boolean, val known: Boolean = false, val ready: List<String> = emptyList(), val coming: List<String> = emptyList(), val more: List<String> = emptyList())

    private val ui = Handler(Looper.getMainLooper())
    @Volatile private var can: Can? = null
    @Volatile private var looked = 0L

    /** It is turning something into words now. */
    @Volatile var busy = false
        private set

    /** Why the last recording did not become words here, or null if it did. Of what was said, nothing is in it. */
    @Volatile var why: String? = null
        private set

    /** Told, on the main thread, when it begins and ends, and when what it can do is known. */
    val told = CopyOnWriteArraySet<() -> Unit>()

    private fun tell(c: Context) = ui.post { told.forEach { it() }; Widget.refresh(c); Tile.refresh() }

    /** The languages the phone is set to. */
    fun used(c: Context): List<String> = c.resources.configuration.locales.let { all -> (0 until all.size()).map { all[it].toLanguageTag() } }

    /** From here on a recording can be given to it. */
    private val takes get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    /** From here on it can be asked which language was spoken. */
    private val tells get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE

    // ── what it can do ──────────────────────────────────────────────────────

    /** Ask the phone. [done] is told on the main thread. */
    fun look(c: Context, done: (Can) -> Unit = {}) {
        val app = c.applicationContext
        fun over(now: Can) { can = now; looked = SystemClock.elapsedRealtime(); done(now) }
        ui.post {
            val there = try { takes && SpeechRecognizer.isOnDeviceRecognitionAvailable(app) } catch (e: Exception) { false }
            if (there && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) ask(app, ::over) else over(Can(false))
        }
    }

    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    private fun ask(c: Context, done: (Can) -> Unit) {
        try {
            val on = SpeechRecognizer.createOnDeviceSpeechRecognizer(c)
            var over = false
            fun end(now: Can) { if (!over) { over = true; on.destroy(); done(now) } }
            on.checkRecognitionSupport(intent(used(c).first()), c.mainExecutor, object : RecognitionSupportCallback {
                override fun onSupportResult(s: RecognitionSupport) =
                    end(Can(true, true, s.installedOnDeviceLanguages, s.pendingOnDeviceLanguages, s.supportedOnDeviceLanguages - s.installedOnDeviceLanguages.toSet() - s.pendingOnDeviceLanguages.toSet()))
                override fun onError(error: Int) = end(Can(true))
            })
            ui.postDelayed({ end(Can(true)) }, 5000)
        } catch (e: Exception) { done(Can(false)) }
    }

    /** Not for the main thread, the first time. */
    private fun known(c: Context): Can {
        if (can == null) {
            val asked = CountDownLatch(1)
            look(c) { asked.countDown() }
            asked.await(6, TimeUnit.SECONDS)
        } else if (SystemClock.elapsedRealtime() - looked > OLD) look(c)
        return can ?: Can(false)
    }

    /** Whether the phone has something that listens, whatever language it knows. Asked before anything is said, so it takes no time. */
    fun there(c: Context) = takes && try { SpeechRecognizer.isOnDeviceRecognitionAvailable(c) } catch (e: Exception) { false }

    /** Someone has begun to talk: by the end of it, it is known who can listen. */
    fun warm(c: Context) { if (takes && can == null) look(c) }

    /** Whether the phone can turn what is said here into words. */
    fun able(c: Context) = takes && Mic.allowed(c) && Tongues.first(used(c), known(c).ready, tells) != null

    /** The writer pressed: get this language. Android may ask about it, and does the rest. */
    fun fetch(c: Context, tag: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        val app = c.applicationContext
        fun after() = look(app) { tell(app) }
        ui.post {
            try {
                val on = SpeechRecognizer.createOnDeviceSpeechRecognizer(app)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) on.triggerModelDownload(intent(tag), app.mainExecutor, object : ModelDownloadListener {
                    override fun onProgress(percent: Int) {}
                    override fun onSuccess() { on.destroy(); after() }
                    override fun onScheduled() { on.destroy(); after() }
                    override fun onError(error: Int) { on.destroy(); after() }
                }) else {
                    on.triggerModelDownload(intent(tag))
                    ui.postDelayed({ on.destroy(); after() }, 5000)
                }
            } catch (e: Exception) { after() }
        }
    }

    // ── one recording ───────────────────────────────────────────────────────

    /** The words in it, tidied as far as the phone can, or null if they are not all there for certain. Not for the main thread. */
    @Synchronized fun hear(c: Context, voice: ByteArray): String? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return null
        val app = c.applicationContext
        busy = true
        why = null
        tell(app)
        fun not(reason: String): String? { why = reason; return null }
        try {
            val sound = Sound.of(voice) ?: return not("Couldn’t read the recording")
            val (used, ready) = used(app) to known(app).ready
            var tag = Tongues.first(used, ready, tells) ?: return not("No language ready")
            var heard = Session(app, sound, tag).words() ?: return null
            val next = Tongues.next(used, ready, tag, heard.spoken)
            if (next is Tongues.Next.Again) {
                tag = next.tag
                heard = Session(app, sound, tag).words() ?: return null
                if (Tongues.next(used, ready, tag, heard.spoken) != Tongues.Next.Keep) return not(unsure(heard.spoken))
            } else if (next != Tongues.Next.Keep) return not(unsure(heard.spoken))
            return Helper.said(app, heard.text, Shelf.spelled(app), Tongues.of(tag) == "en").ifBlank { not("Heard no words") }
        } catch (e: Exception) { return not("Stopped: ${e.javaClass.simpleName}") } finally {
            busy = false
            tell(app)
        }
    }

    private fun unsure(spoken: Set<String>) = when (val one = spoken.distinctBy(Tongues::of).singleOrNull()) {
        null -> "Couldn’t tell which language it was"
        else -> "That was ${Tongues.short(one)}, which isn’t ready"
    }

    /** What Android calls the ways it can go wrong, as far as they say something. */
    private fun wrong(error: Int) = when (error) {
        SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED -> "The phone doesn’t have this language"
        SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> "The language isn’t on the phone yet"
        SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> "Heard no words"
        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "The phone’s speech may not listen"
        SpeechRecognizer.ERROR_RECOGNIZER_BUSY, SpeechRecognizer.ERROR_TOO_MANY_REQUESTS -> "The phone’s speech was busy"
        else -> "The phone’s speech stopped"
    } + " ($error)"

    private class Words(val text: String, val spoken: Set<String>)

    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    private class Session(private val c: Context, private val sound: ShortArray, private val tag: String) : RecognitionListener {
        private val over = CountDownLatch(1)
        private val parts = mutableListOf<String>()
        private val spoken = HashSet<String>()
        private var failed = false
        @Volatile private var given = 0

        fun words(): Words? {
            val (read, write) = ParcelFileDescriptor.createPipe()
            var on: SpeechRecognizer? = null
            ui.post {
                try {
                    on = SpeechRecognizer.createOnDeviceSpeechRecognizer(c).also {
                        it.setRecognitionListener(this)
                        it.startListening(listening(read))
                    }
                } catch (e: Exception) { why = "Stopped: ${e.javaClass.simpleName}"; end(true) }
            }
            Thread { give(write) }.start()
            val inTime = over.await(sound.size / Sound.RATE + 30L, TimeUnit.SECONDS)
            val came = given
            ui.post { on?.cancel(); on?.destroy() }
            try { read.close() } catch (e: Exception) { }       // whoever still writes is stopped by it
            return synchronized(this) {
                when {
                    !inTime -> why = "The phone’s speech didn’t answer"
                    failed -> { }       // it has said why
                    !all(came, sound) -> why = "The phone’s speech didn’t take all of the recording"
                    else -> return Words(parts.joinToString(" "), spoken.toSet())
                }
                null
            }
        }

        private fun listening(from: ParcelFileDescriptor) = intent(tag)
            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, from)
            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1)
            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING, AudioFormat.ENCODING_PCM_16BIT)
            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, Sound.RATE)
            // Until the recording ends, and not until the first pause in it.
            .putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_AUDIO_SOURCE)
            .putExtra(RecognizerIntent.EXTRA_ENABLE_FORMATTING, RecognizerIntent.FORMATTING_OPTIMIZE_QUALITY)
            .putExtra(RecognizerIntent.EXTRA_MASK_OFFENSIVE_WORDS, false)
            .apply {
                val used = Tongues.each(used(c))
                if (used.size > 1 && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    putExtra(RecognizerIntent.EXTRA_ENABLE_LANGUAGE_DETECTION, true)
                    putStringArrayListExtra(RecognizerIntent.EXTRA_LANGUAGE_DETECTION_ALLOWED_LANGUAGES, ArrayList(used))
                }
            }

        private fun give(to: ParcelFileDescriptor) {
            try {
                ParcelFileDescriptor.AutoCloseOutputStream(to).use { out ->
                    val some = ByteArray(3200)
                    var at = 0
                    while (at < sound.size + QUIET) {
                        for (i in 0 until some.size / 2) {
                            val s = sound.getOrElse(at + i) { 0 }.toInt()
                            some[2 * i] = s.toByte()
                            some[2 * i + 1] = (s shr 8).toByte()
                        }
                        out.write(some)
                        at += some.size / 2
                        given = at
                    }
                }
            } catch (e: Exception) { }      // nobody reads any more
        }

        @Synchronized private fun add(b: Bundle?) {
            // The first is with capitals and marks, where there are two.
            b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.trim()?.takeIf { it.isNotEmpty() }?.let { parts += it }
        }
        @Synchronized private fun end(wrong: Boolean) { failed = failed || wrong; over.countDown() }

        override fun onSegmentResults(b: Bundle) = add(b)
        override fun onEndOfSegmentedSession() = end(false)
        override fun onResults(b: Bundle?) { if (parts.isEmpty()) add(b); end(false) }
        override fun onError(error: Int) { why = wrong(error); end(true) }
        override fun onLanguageDetection(b: Bundle) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return
            val sure = b.getInt(SpeechRecognizer.LANGUAGE_DETECTION_CONFIDENCE_LEVEL) >= SpeechRecognizer.LANGUAGE_DETECTION_CONFIDENCE_LEVEL_CONFIDENT
            val tag = b.getString(SpeechRecognizer.DETECTED_LANGUAGE) ?: return
            if (sure) synchronized(this) { spoken += tag }
        }
        override fun onReadyForSpeech(b: Bundle?) {}
        override fun onBeginningOfSpeech() {}
        override fun onRmsChanged(rms: Float) {}
        override fun onBufferReceived(b: ByteArray?) {}
        override fun onEndOfSpeech() {}
        override fun onPartialResults(b: Bundle?) {}
        override fun onEvent(type: Int, b: Bundle?) {}
    }

    private fun intent(tag: String) = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE, tag)
        .putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)

    /** What a pipe holds that nobody has read, in samples. */
    private const val PIPE = 65_536 / 2
    /** Silence after the recording, and more than a pipe holds: when all is given, all that was said is read. */
    private const val QUIET = PIPE + 3200
    private const val OLD = 10 * 60_000L

    /**
     * Whether everything said was read from the pipe, of which so much was [given]. A recogniser that
     * stops at a pause has the beginning only, and one that takes no recordings has opened the
     * microphone instead, and read nothing.
     */
    fun all(given: Int, sound: ShortArray) = given - PIPE >= Sound.talking(sound) - Sound.RATE / 4

    // ── the sign for it ─────────────────────────────────────────────────────

    /** A small phone, around 0, 0, in lines like the microphone it stands in for. [u] is a 24th of it. */
    fun sign(canvas: Canvas, pen: Paint, u: Float) {
        pen.style = Paint.Style.STROKE
        pen.strokeWidth = 2 * u
        canvas.drawRoundRect(-6 * u, -10 * u, 6 * u, 10 * u, 2.5f * u, 2.5f * u, pen)
        canvas.drawLine(-1.5f * u, 6 * u, 1.5f * u, 6 * u, pen)
    }
}
