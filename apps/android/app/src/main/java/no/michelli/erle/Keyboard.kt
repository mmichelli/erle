package no.michelli.erle

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.inputmethodservice.InputMethodService
import android.os.Handler
import android.os.Looper
import android.view.View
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
    private lateinit var halo: Halo
    private lateinit var word: TextView
    private val ui = Handler(Looper.getMainLooper())

    private val watch = object : Runnable {
        override fun run() {
            val m = mic ?: return
            halo.hear(Mic.shown(m.peak()))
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
        halo = v.findViewById(R.id.dot)
        word = v.findViewById(R.id.word)
        halo.setOnClickListener { toggle() }
        v.findViewById<View>(R.id.switcher).setOnClickListener {
            // Back to the last keyboard. Without this you are stuck with one
            // key and no way to type a correction.
            switchToPreviousInputMethod()
        }
        rest(getString(R.string.tap))
        return v
    }

    private fun paint(next: Halo.Mood, said: String) {
        state = next
        halo.mood(next)
        word.text = said
    }

    private fun rest(said: String) = paint(Halo.Mood.WAITING, said)

    private fun toggle() {
        when (state) {
            Halo.Mood.LISTENING -> send()
            Halo.Mood.WORKING -> { }              // one recording at a time
            else -> listen()
        }
    }

    private fun listen() {
        if (!Config.ready(this)) {
            rest("Open Erle and set the address")
            return
        }
        val m = Mic(this, "keyboard.ogg")
        if (!m.start()) {
            // Almost always the microphone permission, which a keyboard cannot
            // ask for: it has no activity to put the dialog in.
            rest("Open Erle once to allow the microphone")
            return
        }
        mic = m
        paint(Halo.Mood.LISTENING, getString(R.string.listening))
        ui.post(watch)
    }

    private fun send() {
        val m = mic ?: return
        mic = null
        ui.removeCallbacks(watch)
        val voice = m.stop()
        paint(Halo.Mood.WORKING, getString(R.string.typing))
        Thread {
            val heard = Desk.heard(this, voice)
            ui.post { place(heard) }
        }.start()
    }

    private fun place(heard: Heard) {
        if (heard is Heard.Trouble && !heard.reached) {
            paint(Halo.Mood.GONE, heard.why)
            return
        }
        when (heard) {
            is Heard.Silence -> rest(heard.why)
            is Heard.Trouble -> rest(heard.why)
            is Heard.Words -> {
                // A keyboard's own connection is the ordinary way in, but it
                // is not always there: the field can lose focus while the
                // laptop is working, and then commitText returns quietly
                // having done nothing. That silence was the bug. Every step
                // down from here is reported.
                val field = currentInputConnection
                val before = field?.getTextBeforeCursor(1, 0)
                val gap = if (before.isNullOrBlank()) "" else " "
                val put = field?.commitText(gap + heard.text, 1) ?: false
                when {
                    put -> rest(getString(R.string.tap))
                    Inserter.insert(heard.text) -> rest(getString(R.string.tap))
                    else -> {
                        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                            .setPrimaryClip(ClipData.newPlainText("Erle", heard.text))
                        rest("No field took it. Copied, long press to paste.")
                    }
                }
            }
        }
    }

    override fun onFinishInput() {
        super.onFinishInput()
        val m = mic ?: return
        mic = null
        ui.removeCallbacks(watch)
        // Stopped, not sent. The field this was recording for has gone, so
        // there is nowhere for the words to land.
        m.stop()
        rest(getString(R.string.tap))
    }
}
