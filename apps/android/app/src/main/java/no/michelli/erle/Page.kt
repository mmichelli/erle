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
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import kotlin.math.roundToInt

/** One document: a page to write on, and the control to speak into it. */
class Page : AppCompatActivity() {
    companion object {
        private const val NAME = "name"
        private const val FIND = "find"
        private const val LINE = "line"
        private const val LOOK = 2500L
        private const val SETTLED = 800L
        private const val WORD = 4000L

        /** [find] is what was looked for, and [line] what was shown of the page: it opens there. */
        fun of(c: Context, name: String, find: String? = null, line: String? = null) = Intent(c, Page::class.java)
            .putExtra(NAME, name).putExtra(FIND, find).putExtra(LINE, line)
    }

    private val ui = Handler(Looper.getMainLooper())
    private lateinit var name: String
    private lateinit var paper: Paper
    private lateinit var scroll: ScrollView
    private lateinit var ring: Halo
    private lateinit var line: TextView
    private lateinit var undo: View
    private lateinit var panel: Panel
    private lateinit var whole: View
    private lateinit var overview: Overview

    /** What is offered now, and where to look for the next one after an answer. */
    private var offered: Find? = null
    private var after = -1

    /** What the editor suggests and the writer has not answered, where it stands now. */
    private var edits: List<Find> = emptyList()
    private var reading = false
    private var accepting = false

    /** Something to say above the ring for a moment. */
    private var word: String? = null
    private val quiet = Runnable { word = null; show() }

    /** How it read before each stretch of typing, for Undo. */
    private val before = ArrayDeque<Pair<String, Int>>()
    private var settled = true

    /** How many things said here are not written out yet. */
    private var unheard = 0
    private var showing = false
    private var hearing = false

    /** What was looked for, until the page has been there. */
    private var find: String? = null

    /** The page as the shelf last knew it. */
    private var shown = ""

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        name = intent.getStringExtra(NAME)!!
        find = intent.getStringExtra(FIND).takeIf { b == null }
        setContentView(screen())
        onBackPressedDispatcher.addCallback(this, out)
        Shelf.opened(this, name)
        show()
        if (b == null && Shelf.sheet(this, name)?.now == "") paper.requestFocus()
    }

    override fun onResume() {
        super.onResume()
        Shelf.warm(this)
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
        Shelf.settle(this)
        Shelf.send(this)
        super.onPause()
    }

    private val told: () -> Unit = { show() }

    /** Back closes the headings first. */
    private val out = object : OnBackPressedCallback(false) { override fun handleOnBackPressed() = whole(false) }

    /** The page as its headings, or to read and write on. */
    private fun whole(seen: Boolean) {
        if (seen == out.isEnabled || seen && !whole.isEnabled) return
        out.isEnabled = seen
        if (seen) { paper.clearFocus(); getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(paper.windowToken, 0) }
        overview.visibility = if (seen) View.VISIBLE else View.GONE
        // Still laid out: a heading is gone to as soon as it is pressed.
        scroll.visibility = if (seen) View.INVISIBLE else View.VISIBLE
        slips()
    }

    private fun goToHeading(at: Int) {
        whole(false)
        val layout = paper.layout ?: return
        scroll.scrollTo(0, layout.getLineTop(layout.getLineForOffset(at.coerceAtMost(paper.length()))))
    }

    /** A section is moved. It is a step of its own for Undo. */
    private fun move(part: Int, place: Int) {
        val now = paper.text.toString()
        val change = Sheet.change(now, Outline(now).moved(part, place)) ?: return
        settled = true
        paper.text!!.replace(change.first, change.second, change.third)
        ui.removeCallbacks(send)
        send.run()
    }

    private val look = object : Runnable {
        override fun run() {
            Shelf.send(this@Page, name)
            if (settled) Shelf.check(this@Page, paper.text.toString())
            ui.postDelayed(this, LOOK)
        }
    }

    private val send = Runnable {
        settled = true
        Shelf.send(this, name)
        Shelf.check(this, paper.text.toString())
        slips()
    }

    /** The page as the shelf has it. Only what differs is changed, so the cursor stays in its words. */
    private fun show() {
        val sheet = Shelf.sheet(this, name)
        val text = paper.text.toString()
        val change = if (sheet == null || sheet.typed(text).now == sheet.now) null else Sheet.change(text, sheet.page)
        val left = Shelf.unheard(this, name)
        // Not while something written or said here is still to be sent: that makes the document again.
        if (Shelf.gone == name && settled && left == 0 && sheet?.waiting != true && !Recorder.hears(name)) return finish()
        if (change != null) {
            // Undo takes back what was done here, so it does not reach past what came from the
            // laptop. What was said is done here, and comes back from there as words.
            before.clear()
            if (left < unheard) before.addLast(text to paper.selectionStart)
            put(change)
            shown = paper.text.toString()
        }
        val away = Shelf.trouble != null && sheet != null && sheet.waiting
        paper.lighter(if (away) sheet!!.lighter(paper.text.toString()) else emptyList())
        if (paper.isEnabled != (sheet != null)) paper.isEnabled = sheet != null
        unheard = left
        line.text = when {
            Shelf.trouble != null && unheard > 0 -> "$unheard to send"
            sheet == null -> Shelf.trouble ?: ""
            else -> word.orEmpty()
        }
        back()
        slips()
        val looking = find?.takeIf { sheet != null && paper.length() > 0 }?.let(Looking::of) ?: return
        find = null
        looking.at(paper.text.toString(), intent.getStringExtra(LINE) ?: "")?.let { at -> paper.post { goTo(at) } }
    }

    /** Bring what was looked for into view, a third down the page, and mark it until something is typed. */
    private fun goTo(at: IntRange) {
        val layout = paper.layout ?: return
        if (at.last >= paper.length()) return
        paper.sought(at)
        scroll.scrollTo(0, layout.getLineTop(layout.getLineForOffset(at.first)) - scroll.height / 3)
    }

    /** A long page, as the handle moves it. It says the heading. */
    private val way = object : Handle.Way {
        private fun most() = paper.height - scroll.height
        override fun at() = if (paper.height < scroll.height * 3) null else (scroll.scrollY / most().toFloat()).coerceIn(0f, 1f)
        override fun go(to: Float) = scroll.scrollTo(0, (to * most()).roundToInt())
        override fun says(): String {
            val layout = paper.layout ?: return ""
            return paper.heading(layout.getLineStart(layout.getLineForVertical(scroll.scrollY + scroll.height / 3)))
        }
    }

    /** A page with one heading or none has no overview. */
    private fun headings(text: String) {
        val some = Marks.rows(text).count { it.line == Marks.Line.HEADING } > 1
        whole.isEnabled = some
        whole.visibility = if (some) View.VISIBLE else View.INVISIBLE
        if (!out.isEnabled) return
        if (some) overview.show(text) else whole(false)
    }

    /** Mark the words that may be wrong, and offer what could stand in one of them. */
    private fun slips() {
        val text = paper.text.toString()
        headings(text)
        val cursor = if (paper.hasFocus()) paper.selectionStart else -1
        val slips = Finds.on(text, Shelf.found(text), Shelf.kept(this, name), if (settled) -1 else cursor)
        val all = edits + slips.filterNot { slip -> edits.any { it.start < slip.end && slip.start < it.end } }
        val next = when {
            out.isEnabled || Recorder.hears(name) -> null
            edits.isNotEmpty() -> edits.first()
            after >= 0 -> all.firstOrNull { it.start >= after }
            cursor >= 0 -> Finds.near(text, all, cursor)
            else -> null
        }
        paper.mark(all, next)
        if (next == offered) return place()
        val same = next != null && next.was == offered?.was && next.offers == offered?.offers
        offered = next
        if (next != null && !same) panel.show(next)
        place()
    }

    /** Beside the ring there is one thing at a time: something to say, or what is offered. */
    private fun place() {
        val offers = offered != null && word == null
        panel.visibility = if (offers) View.VISIBLE else View.GONE
        line.visibility = if (offers) View.GONE else View.VISIBLE
    }

    private val marking = Runnable { slips() }

    /** Once, when the key has been dealt with. */
    private fun soon() { ui.removeCallbacks(marking); ui.post(marking) }

    private fun take(offer: String) {
        val now = offered ?: return
        if (!paper.text!!.startsWith(now.was, now.start)) return
        // An answer is a step of its own for Undo.
        settled = true
        after = now.start + offer.length
        val edited = now in edits
        accepting = edited
        paper.text!!.replace(now.start, now.end, offer)
        accepting = false
        Shelf.check(this, paper.text.toString())
        // Sent by itself, before anything is typed: it is the editor's, and the rest is not.
        if (edited) { ui.removeCallbacks(send); send.run() } else slips()
        bring(edits.firstOrNull())
    }

    private fun keep() {
        val now = offered ?: return
        after = now.end
        if (now in edits) edits = edits - now else Shelf.keepWord(this, name, now.was)
        slips()
        bring(edits.firstOrNull())
    }

    /** The laptop's editor reads the page and is heard about the words [at]. It can be written on meanwhile. */
    private fun suggest(at: IntRange) {
        val text = paper.text.toString()
        if (reading) return
        reading = true
        Thread {
            val read = Desk.suggests(this, text)
            ui.post {
                reading = false
                val now = paper.text.toString()
                if (read.finds != null) edits = Finds.prose(now, Finds.still(text, now, read.finds.filter { it.start <= at.last && at.first < it.end }))
                word = read.why ?: if (edits.isEmpty()) "Nothing to change" else null
                ui.removeCallbacks(quiet)
                if (word != null) ui.postDelayed(quiet, WORD)
                show()
                bring(edits.firstOrNull())
            }
        }.start()
    }

    /** The suggestion that is offered is on the screen, wherever the page was. */
    private fun bring(at: Find?) = paper.post {
        val layout = paper.layout ?: return@post
        if (at == null || at.end > paper.length()) return@post
        val top = layout.getLineTop(layout.getLineForOffset(at.start)) + paper.totalPaddingTop
        if (top < scroll.scrollY || top > scroll.scrollY + scroll.height * 3 / 4) scroll.smoothScrollTo(0, top - scroll.height / 3)
    }

    /** Change the page without it counting as typing. */
    private fun put(change: Triple<Int, Int, String>) {
        showing = true
        paper.text!!.replace(change.first, change.second, change.third)
        showing = false
    }

    private fun back() { undo.isEnabled = before.isNotEmpty(); undo.alpha = if (undo.isEnabled) 1f else .3f }

    private fun typed(text: String, was: String, at: Int) {
        if (edits.isNotEmpty()) edits = Finds.still(was, text, edits)
        if (showing) return
        if (settled) { before.addLast(was to at); if (before.size > 100) before.removeFirst() }
        settled = false
        back()
        Shelf.typed(this, name, shown, text, accepting)
        shown = text
        soon()
        ui.removeCallbacks(send)
        ui.postDelayed(send, SETTLED)
    }

    private fun undo() {
        val (was, at) = before.removeLastOrNull() ?: return
        val change = Sheet.change(paper.text.toString(), was) ?: return undo()
        put(change)
        paper.setSelection(at.coerceIn(0, paper.length()))
        val now = paper.text.toString()
        Shelf.typed(this, name, shown, now)
        shown = now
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
            val writing = Recorder.state == Recorder.Companion.State.IDLE && (reading || unheard > 0 && Shelf.trouble == null)
            if (Recorder.hears(name) != hearing) { hearing = !hearing; slips() }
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
        paper.moved = { after = -1; if (!showing) soon() }
        paper.asked = ::suggest
        panel = Panel(this, ::take, ::keep).apply { visibility = View.GONE }
        ring = Halo(this).apply { isClickable = true; isFocusable = true; setOnClickListener { press() } }
        line = Look.label(TextView(this), 14f, Look.faint(this)).apply { setPadding(dp(16f), 0, dp(8f), 0); accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE }
        val list = Look.sign(this, R.drawable.ic_docs, "Documents") { finish() }
        undo = Look.sign(this, R.drawable.ic_undo, "Undo") { undo() }
        scroll = ScrollView(this).apply {
            isVerticalScrollBarEnabled = false
            isFillViewport = true
            addView(paper, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        val handle = Handle(this, way)
        overview = Overview(this, ::goToHeading, ::move).apply { visibility = View.GONE }
        whole = Look.sign(this, R.drawable.ic_outline, "Headings") { whole(!out.isEnabled) }
        val sheet = Pinch(this) { whole(it) }.apply {
            addView(scroll, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(handle, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(overview, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }
        scroll.setOnScrollChangeListener { _, _, _, _, _ -> paper.scrolled(); handle.invalidate() }
        scroll.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> paper.scrolled() }
        val reach = LinearLayout(this).apply {
            gravity = Gravity.BOTTOM
            clipToPadding = false
            addView(FrameLayout(context).apply {
                clipToPadding = false
                addView(line, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL))
                addView(panel, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
                minimumHeight = dp(88f)
                setPadding(0, dp(8f), 0, dp(12f))
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(ring, LinearLayout.LayoutParams(dp(88f), dp(88f)))
            setPadding(dp(8f), 0, 0, 0)
        }
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Look.page(this@Page))
            addView(FrameLayout(context).apply {
                addView(list, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.START))
                addView(whole, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.END).apply { marginEnd = dp(48f) })
                addView(undo, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.END))
                setPadding(dp(12f), 0, dp(12f), 0)
            }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(sheet, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(reach, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            Look.clear(this)
        }
    }
}
