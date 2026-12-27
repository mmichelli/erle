package no.michelli.erle

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.inputmethodservice.InputMethodService
import android.os.Handler
import android.os.Looper
import android.view.View
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

/**
 * A keyboard with one key on it.
 *
 * This is the part a widget cannot do. An app floating over another app can
 * record, but it cannot put text into that app's field: Android does not let
 * one app write into another's views. A keyboard can, because putting text
 * into the field you are looking at is the one thing a keyboard is for.
 *
 * Press to listen, press again and the words appear where the cursor is. The
 * laptop is only lending its models; the words come back here.
 */
class Keyboard : InputMethodService() {

    private var mic: Mic? = null
    private var state = Halo.Mood.WAITING
    private lateinit var control: Control
    private lateinit var word: TextView
    private val ui = Handler(Looper.getMainLooper())

    private val watch = object : Runnable {
        override fun run() {
            val m = mic ?: return
            control.hear(Mic.shown(m.peak()))
            ui.postDelayed(this, 45)
        }
    }

    override fun onCreateInputView(): View {
        val v = layoutInflater.inflate(R.layout.keyboard, null)
        // Android's own buttons are drawn over the bottom of a keyboard.
        ViewCompat.setOnApplyWindowInsetsListener(v) { view, insets ->
            view.setPadding(0, 0, 0, insets.getInsets(WindowInsetsCompat.Type.systemBars()).bottom)
            insets
        }
        control = Control(this, true).also { v.findViewById<FrameLayout>(R.id.dot).addView(it) }
        word = v.findViewById(R.id.word)
        control.setOnClickListener { toggle() }
        v.findViewById<View>(R.id.switcher).setOnClickListener {
            // Back to the last keyboard. Without this you are stuck with one
            // key and no way to type a correction.
            switchToPreviousInputMethod()
        }
        rest()
        return v
    }

    private fun paint(next: Halo.Mood, said: String = "") {
        state = next
        control.mood = next
        word.text = said
        control.contentDescription = getString(when (next) {
            Halo.Mood.LISTENING -> R.string.stop
            Halo.Mood.WORKING -> R.string.sending
            else -> R.string.tap
        })
    }

    private fun rest(said: String = "") = paint(Halo.Mood.WAITING, said)

    private fun toggle() {
        when (state) {
            Halo.Mood.LISTENING -> send()
            Halo.Mood.WORKING -> { }              // one recording at a time
            else -> listen()
        }
    }

    private fun setup() =
        startActivity(Intent(this, Setup::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    private fun listen() {
        if (!Config.ready(this)) {
            setup()
            return
        }
        // A keyboard cannot ask for the microphone itself.
        if (!Mic.allowed(this)) {
            setup()
            return
        }
        val m = Mic(this, "keyboard.ogg", ::send)
        if (!m.start()) {
            rest("Couldn’t start the microphone")
            return
        }
        mic = m
        paint(Halo.Mood.LISTENING)
        ui.post(watch)
    }

    /** Something said, why it ended if nobody pressed, and the field it was said for. */
    private class Said(val voice: ByteArray, val why: String, val field: Int)

    /** What the laptop has not answered yet. None of it is dropped because the laptop is away. */
    private val said = ArrayDeque<Said>()
    private var asking = false
    private var field = 0

    /** [why] it ended, if nobody pressed. */
    private fun send(why: String = "") {
        val m = mic ?: return
        mic = null
        ui.removeCallbacks(watch)
        val voice = m.stop()
        if (voice == null || voice.size < Desk.ENOUGH) {
            rest(if (voice == null) "Couldn’t record anything" else "That was too short")
            return
        }
        said.addLast(Said(voice, why, field))
        paint(Halo.Mood.WORKING, why)
        ask()
    }

    /** The oldest, to the laptop. Tried again while it is out of reach and the field is still here. */
    private fun ask() {
        ui.removeCallbacks(again)
        if (asking) return
        val next = said.firstOrNull() ?: return
        asking = true
        Thread {
            val heard = Desk.heard(this, next.voice)
            ui.post {
                asking = false
                if (said.firstOrNull() !== next) return@post ask()      // shelved meanwhile
                val away = heard is Heard.Trouble && !heard.reached
                val shown = when {
                    !away -> { said.removeFirst(); place(heard, next) }
                    next.field != field -> { shelve(); "" }
                    else -> { ui.postDelayed(again, AGAIN); (heard as Heard.Trouble).why }
                }
                val mood = when {
                    said.isEmpty() -> Halo.Mood.WAITING
                    away -> Halo.Mood.GONE
                    else -> Halo.Mood.WORKING
                }
                if (state != Halo.Mood.LISTENING) paint(mood, shown)
                if (!away) ask()
            }
        }.start()
    }

    private val again = Runnable { ask() }

    /** Nobody is waiting for the words in that field any more: into the day's document they go. */
    private fun shelve() {
        while (said.isNotEmpty()) Shelf.today(this, said.removeFirst().voice)
    }

    /**
     * What to say when it is done. Why it was cut stays beside the words it was cut to, so that
     * what is missing is not a surprise.
     */
    private fun place(heard: Heard, from: Said): String = when (heard) {
        is Heard.Silence -> heard.why
        is Heard.Trouble -> if (heard.unheard) { Shelf.today(this, from.voice); "Kept for today’s note" } else heard.why
        is Heard.Words -> {
            // A keyboard's own connection is the ordinary way in, but it
            // is not always there: the field can lose focus while the
            // laptop is working, and then commitText returns quietly
            // having done nothing. That silence was the bug. Every step
            // down from here is reported.
            val input = currentInputConnection
            val before = input?.getTextBeforeCursor(1, 0)
            val gap = if (before.isNullOrBlank()) "" else " "
            val put = input?.commitText(gap + heard.text, 1) ?: false
            when {
                put -> from.why
                Inserter.insert(heard.text) -> from.why
                else -> {
                    (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                        .setPrimaryClip(ClipData.newPlainText("Erle", heard.text))
                    "Copied"
                }
            }
        }
    }

    override fun onFinishInput() {
        super.onFinishInput()
        field++
        if (state == Halo.Mood.GONE) {
            shelve()
            rest()
        }
        val m = mic ?: return
        mic = null
        ui.removeCallbacks(watch)
        // Stopped, not sent. The field this was recording for has gone, so
        // there is nowhere for the words to land.
        m.stop()
        rest()
    }

    override fun onDestroy() {
        ui.removeCallbacksAndMessages(null)
        mic?.stop()
        shelve()
        super.onDestroy()
    }

    private companion object {
        const val AGAIN = 3000L
    }
}
