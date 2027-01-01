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

    override fun onCreate() {
        super.onCreate()
        Middle.watch(this) { mic != null || spoken.waits || isInputViewShown }
    }

    override fun onWindowShown() { super.onWindowShown(); Middle.touched() }
    override fun onWindowHidden() { super.onWindowHidden(); Middle.touched() }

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
        if (!Config.hears(this)) {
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

    /** What was said, and the field it was said for. */
    private var field = 0
    private val spoken: Spoken<Int> = Spoken.on(this, ui, { field }) { heard, said ->
        val shown = when {
            !heard.away -> place(heard, said)
            spoken.waits -> (heard as Heard.Trouble).why
            else -> ""
        }
        val mood = when {
            !spoken.waits -> Halo.Mood.WAITING
            heard.away -> Halo.Mood.GONE
            else -> Halo.Mood.WORKING
        }
        if (state != Halo.Mood.LISTENING) paint(mood, shown)
    }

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
        paint(Halo.Mood.WORKING, why)
        spoken.say(voice, why)
    }

    /**
     * What to say when it is done. Why it was cut stays beside the words it was cut to, so that
     * what is missing is not a surprise.
     */
    private fun place(heard: Heard, said: Said<Int>): String = when (heard) {
        is Heard.Silence -> heard.why
        is Heard.Trouble -> if (heard.unheard) "${heard.why}. It’s kept for today’s note" else heard.why
        is Heard.Words -> {
            // A keyboard's own connection is the ordinary way in, but it
            // is not always there: the field can lose focus while the
            // laptop is working, and then commitText returns quietly
            // having done nothing. That silence was the bug. Every step
            // down from here is reported.
            if (said.lands(field, { type(heard.text) }, { Inserter.insert(heard.text) })) said.why
            else {
                (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                    .setPrimaryClip(ClipData.newPlainText("Erle", heard.text))
                "Copied"
            }
        }
    }

    private fun type(text: String): Boolean {
        val input = currentInputConnection ?: return false
        val gap = if (input.getTextBeforeCursor(1, 0).isNullOrBlank()) "" else " "
        return input.commitText(gap + text, 1)
    }

    override fun onFinishInput() {
        super.onFinishInput()
        field++
        if (state == Halo.Mood.GONE) {
            spoken.shelve()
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
        Middle.leave(this)
        ui.removeCallbacksAndMessages(null)
        mic?.stop()
        spoken.shelve()
        super.onDestroy()
    }
}
