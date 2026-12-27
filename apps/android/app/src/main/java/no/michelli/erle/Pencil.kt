package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * The field in the keyboard's place, to draw on and to talk about. The microphone is on from the
 * beginning. Nothing is sent before the round button is pressed, and what was drawn and said stays
 * until there is an answer. Then [got] is told how the text reads with it, and what is asked first.
 */
@SuppressLint("ViewConstructor")
class Pencil(c: Context, private val got: (Fixed, List<Find>) -> Unit) : FrameLayout(c) {
    private companion object {
        /** Whoever is still talking after this has gone away from it. */
        const val MOST = 300_000L
    }

    private val ui = Handler(Looper.getMainLooper())
    private fun dp(n: Float) = Look.dp(context, n)

    private val words = Look.label(TextView(c), 21f, Look.ink(c)).apply {
        // The last line can be scrolled clear of the button.
        setPadding(dp(24f), dp(16f), dp(24f), dp(96f))
        setLineSpacing(dp(10f).toFloat(), 1f)
    }
    private val scroll = ScrollView(c).apply { isVerticalScrollBarEnabled = false; isFillViewport = true; defaultFocusHighlightEnabled = false }
    private val ink: Ink = Ink(c, words, scroll)
    private val line = Look.label(TextView(c), 15f, Look.faint(c)).apply {
        setBackgroundColor(Look.float(c))
        setPadding(dp(24f), dp(8f), dp(8f), dp(24f))
        accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
    }
    private val button = Control(c, true).apply { held = true; isClickable = true; isFocusable = true; setOnClickListener { press() } }

    init {
        setBackgroundColor(Look.float(c))
        clipChildren = false
        scroll.addView(FrameLayout(c).apply {
            addView(words, LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(ink, LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(scroll, LayoutParams(MATCH_PARENT, MATCH_PARENT))
        addView(View(c).apply { setBackgroundColor(Look.rule(c)) }, LayoutParams(MATCH_PARENT, dp(1f)))
        addView(line, LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply { marginEnd = dp(104f) })
        addView(button, LayoutParams(dp(96f), dp(96f), Gravity.BOTTOM or Gravity.END).apply { setMargins(0, 0, dp(12f), dp(4f)) })
    }

    /** A stroke round the first word begins at the edge of the screen, and is not Back. */
    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        super.onLayout(changed, l, t, r, b)
        systemGestureExclusionRects = listOf(Rect(0, 0, dp(48f), b - t))
    }

    var open = false
        private set

    private var mic: Mic? = null
    private var began = 0L

    /** What was said, until it is written out, and then its words. */
    private var voice: ByteArray? = null
    private var note = ""

    /** Which asking is waited for. An answer to another one is nobody's. */
    private var turn = 0

    fun open(text: String) {
        close()
        open = true
        words.text = text
        scroll.scrollTo(0, 0)
        ink.stylus = false
        paint(Halo.Mood.WAITING)
        say(null)
        // The first time it can take a second to start, and the sheet is drawn on before that.
        val mine = turn
        postOnAnimation { ui.post { if (open && turn == mine) listen() } }
    }

    /** Away with it, and with what was drawn and said. */
    fun close() {
        if (!open) return
        open = false
        turn++
        hush()
        voice = null
        note = ""
        ink.strokes = emptyList()
    }

    /** The field reads [text] now. What was drawn stays by its words. */
    fun show(text: String) {
        val was = words.text.toString()
        if (text == was) return
        ink.strokes = ink.strokes.map { it.moved(was, text) }
        words.text = text
    }

    private fun paint(mood: Halo.Mood) {
        button.mood = mood
        button.contentDescription = if (mood == Halo.Mood.WORKING) context.getString(R.string.sending) else "Send"
        ink.on = mood != Halo.Mood.WORKING
    }

    private fun say(what: String?) {
        line.text = what
        line.visibility = if (what == null) View.GONE else View.VISIBLE
    }

    // ── speaking ────────────────────────────────────────────────────────────

    private fun listen() {
        val m = Mic(context, "pencil.ogg", ::stopped)
        if (!Mic.allowed(context) || !m.start()) return say("Couldn’t start the microphone")
        mic = m
        began = SystemClock.elapsedRealtime()
        paint(Halo.Mood.LISTENING)
        ui.post(watch)
    }

    private val watch = object : Runnable {
        override fun run() {
            val m = mic ?: return
            button.hear(Mic.shown(m.peak()))
            if (SystemClock.elapsedRealtime() - began > MOST) return stopped("The recording stopped")
            ui.postDelayed(this, 45)
        }
    }

    /** It ended by itself. What was said until then goes with the rest when the button is pressed. */
    private fun stopped(why: String) {
        hush()
        paint(Halo.Mood.WAITING)
        say(why)
    }

    private fun hush() {
        val m = mic ?: return
        mic = null
        ui.removeCallbacks(watch)
        voice = m.stop()?.takeIf { it.size >= Desk.ENOUGH }
    }

    // ── asking ──────────────────────────────────────────────────────────────

    private fun press() {
        if (button.mood == Halo.Mood.WORKING) return
        hush()
        say(null)
        paint(Halo.Mood.WORKING)
        val text = words.text.toString()
        val marks = ink.marks(text)
        val strokes = ink.strokes.size
        val said = voice
        val before = note
        val mine = ++turn
        fun back(what: () -> Unit) = ui.post { if (turn == mine) what() }
        Thread {
            val heard = said?.let { Desk.heard(context, it) }
            if (heard is Heard.Trouble) { back { again(heard.why) }; return@Thread }
            val told = if (heard is Heard.Words) heard.text else before
            back { voice = null; note = told }
            val read = when (val next = Asking.next(strokes, marks, told)) {
                is Asking.Next.Ask -> Desk.asks(context, Request(text, next.marks, note = next.note))
                is Asking.Next.Read -> Desk.suggests(context, text)
                is Asking.Next.Again -> Desk.Suggested(null, next.why)
            }
            val answer = read.finds?.let { Asking.answer(it, marks) }
            back { if (answer == null || answer.empty) again(read.why ?: "No suggestions") else take(text, answer) }
        }.start()
    }

    private fun again(why: String) {
        paint(Halo.Mood.WAITING)
        say(why)
    }

    /** The answer to [asked] goes into the text as it reads now. */
    private fun take(asked: String, answer: Asking.Answer) {
        val now = words.text.toString()
        val still = answer.carried(asked, now)
        if (still.empty) return again("The text changed. Try again")
        val (all, questions) = Asking.put(now, still)
        close()
        got(all, questions)
    }
}
