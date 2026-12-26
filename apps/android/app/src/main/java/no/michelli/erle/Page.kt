package no.michelli.erle

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

/** One document: a page to write on, and the control to speak into it. */
class Page : AppCompatActivity() {
    companion object {
        private const val NAME = "name"
        private const val LOOK = 2500L
        private const val SETTLED = 800L

        fun of(c: Context, name: String) = Intent(c, Page::class.java).putExtra(NAME, name)
    }

    private val ui = Handler(Looper.getMainLooper())
    private lateinit var name: String
    private lateinit var paper: Paper
    private lateinit var ring: Halo
    private lateinit var line: TextView
    private lateinit var undo: View

    /** How it read before each stretch of typing, for Undo. */
    private val before = ArrayDeque<Pair<String, Int>>()
    private var settled = true

    /** How many things said here are not written out yet. */
    private var unheard = 0
    private var showing = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        name = intent.getStringExtra(NAME)!!
        setContentView(screen())
        Shelf.opened(this, name)
        show()
        if (b == null && Shelf.sheet(this, name)?.now == "") paper.requestFocus()
    }

    override fun onResume() {
        super.onResume()
        Bubble.here(true)
        Shelf.told += told
        ui.post(look)
        ui.post(watch)
    }

    override fun onPause() {
        Bubble.here(false)
        Shelf.told -= told
        ui.removeCallbacksAndMessages(null)
        settled = true
        Shelf.send(this)
        super.onPause()
    }

    private val told: () -> Unit = { show() }

    private val look = object : Runnable {
        override fun run() {
            Shelf.send(this@Page, name)
            ui.postDelayed(this, LOOK)
        }
    }

    private val send = Runnable { settled = true; Shelf.send(this, name) }

    /** The page as the shelf has it. Only what differs is changed, so the cursor stays in its words. */
    private fun show() {
        val sheet = Shelf.sheet(this, name)
        val text = paper.text.toString()
        val change = if (sheet == null || sheet.typed(text).now == sheet.now) null else Sheet.change(text, sheet.page)
        val left = Shelf.unheard(this, name)
        if (change != null) {
            // Undo takes back what was done here, so it does not reach past what came from the
            // laptop. What was said is done here, and comes back from there as words.
            before.clear()
            if (left < unheard) before.addLast(text to paper.selectionStart)
            put(change)
        }
        val away = Shelf.trouble != null && sheet != null && sheet.waiting
        paper.lighter(if (away) sheet!!.lighter(paper.text.toString()) else emptyList())
        if (paper.isEnabled != (sheet != null)) paper.isEnabled = sheet != null
        unheard = left
        line.text = when {
            Shelf.trouble != null && unheard > 0 -> "$unheard to send"
            sheet == null -> Shelf.trouble ?: ""
            else -> ""
        }
        back()
    }

    /** Change the page without it counting as typing. */
    private fun put(change: Triple<Int, Int, String>) {
        showing = true
        paper.text!!.replace(change.first, change.second, change.third)
        showing = false
    }

    private fun back() { undo.isEnabled = before.isNotEmpty(); undo.alpha = if (undo.isEnabled) 1f else .3f }

    private fun typed(text: String, was: String, at: Int) {
        if (showing) return
        if (settled) { before.addLast(was to at); if (before.size > 100) before.removeFirst() }
        settled = false
        back()
        Shelf.typed(this, name, text)
        ui.removeCallbacks(send)
        ui.postDelayed(send, SETTLED)
    }

    private fun undo() {
        val (was, at) = before.removeLastOrNull() ?: return
        val change = Sheet.change(paper.text.toString(), was) ?: return undo()
        put(change)
        paper.setSelection(at.coerceIn(0, paper.length()))
        Shelf.typed(this, name, paper.text.toString())
        settled = true
        back()
        ui.removeCallbacks(send)
        ui.post(send)
    }

    private fun press() {
        if (!Mic.allowed(this)) { Mic.ask(this); return }
        val at = if (paper.hasFocus()) paper.selectionStart else paper.length()
        Recorder.toggle(this, name to Marks.near(paper.text.toString(), at))
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) press() else Mic.refused(this)
    }

    private val watch = object : Runnable {
        override fun run() {
            val writing = Recorder.state == Recorder.Companion.State.IDLE && unheard > 0 && Shelf.trouble == null
            ring.mood(if (writing) Halo.Mood.WORKING else Widget.moodOf(Recorder.state))
            if (Recorder.hears(name)) ring.hear(Widget.level)
            ring.contentDescription = getString(if (Recorder.hears(name)) R.string.stop else R.string.tap)
            ui.postDelayed(this, 125)
        }
    }

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)
        paper = Paper(this).apply {
            setPadding(dp(24f), dp(8f), dp(24f), dp(48f))
            addTextChangedListener(object : TextWatcher {
                private var was = ""
                private var at = 0
                override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) { was = s.toString(); at = start + count }
                override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable) = typed(s.toString(), was, at)
            })
        }
        ring = Halo(this).apply { isClickable = true; isFocusable = true; setOnClickListener { press() } }
        line = Look.label(TextView(this), 14f, Look.faint(this)).apply { gravity = Gravity.CENTER; accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE }
        val list = Look.sign(this, R.drawable.ic_docs, "Documents") { finish() }
        undo = Look.sign(this, R.drawable.ic_undo, "Undo") { undo() }
        val sheet = ScrollView(this).apply { isFillViewport = true; addView(paper, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)) }
        val reach = FrameLayout(this).apply {
            addView(undo, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.START or Gravity.CENTER_VERTICAL))
            addView(ring, FrameLayout.LayoutParams(dp(88f), dp(88f), Gravity.CENTER))
            setPadding(dp(16f), dp(8f), dp(16f), dp(8f))
        }
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Look.page(this@Page))
            addView(list, LinearLayout.LayoutParams(dp(48f), dp(48f)).apply { marginStart = dp(12f) })
            addView(sheet, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(line, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(reach, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            Look.clear(this)
        }
    }
}
