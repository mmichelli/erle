package no.michelli.erle

import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import kotlin.math.roundToInt

/**
 * One document: a page to write on, and the control to speak into it. The pencil decides what is
 * said and written. With it off it goes into the page, and with it on it is about the page.
 */
class Page : AppCompatActivity() {
    companion object {
        private const val NAME = "name"
        private const val FIND = "find"
        private const val LINE = "line"
        private const val LOOK = 2500L
        private const val SETTLED = 800L
        private const val WORD = 4000L

        /** From this width, in dp, what is open stands beside the page, and is this wide. */
        private const val WIDE = 720
        private const val BESIDE = 360f

        /** [find] is what was looked for, and [line] what was shown of the page: it opens there. */
        fun of(c: Context, name: String, find: String? = null, line: String? = null) = Intent(c, Page::class.java)
            .putExtra(NAME, name).putExtra(FIND, find).putExtra(LINE, line)
    }

    private val ui = Handler(Looper.getMainLooper())
    private lateinit var name: String
    private lateinit var paper: Paper
    private lateinit var scroll: ScrollView
    private lateinit var ink: Ink
    private lateinit var control: Control
    private lateinit var number: TextView
    private lateinit var pill: View
    private lateinit var line: TextView
    private lateinit var undo: View
    private lateinit var redo: View
    private lateinit var pencil: ImageButton
    private lateinit var all: Button
    private lateinit var card: View
    private lateinit var note: Note
    private lateinit var panel: Panel
    private lateinit var tools: Tools
    private lateinit var seek: Seek
    private lateinit var band: View
    private lateinit var sheet: View
    private lateinit var whole: View
    private lateinit var overview: Headings

    /** What is offered now, and where to look for the next one after an answer. */
    private var offered: Find? = null
    private var after = -1
    private val choice = Choice()

    /** What was suggested and the writer has not answered, where it stands now, and the request it came of. */
    private var edits: List<Find> = emptyList()
    private var answer: String? = null
    private var accepting = false

    /** Everything there is to look at, and whether the writer goes through it. */
    private var finds: List<Find> = emptyList()
    private var opened = false

    /** Other words for one that is right: the one they are [more] for was pressed, and [other] is that one while they are shown. */
    private var more: Find? = null
    private var other: Find? = null

    /** What was put right here, as it was written and as it is now, and what is worth remembering of it while that is shown. */
    private val righted = mutableListOf<Pair<String, String>>()
    private var lessons: List<Lesson> = emptyList()
    private var taught: List<Lesson> = emptyList()

    /** What the rules found, in the page as it read then. */
    private var slips: List<Find> = emptyList()
    private var marked = ""

    /** The page is changed by an answer and not by a key. */
    private var ours = false

    /** Somebody was writing when the card opened, and gets the keyboard back. */
    private var wrote = false

    /** The card was closed or gone through, and does not open by itself again until the words are others. */
    private var resting = false

    /** What is open over the page. Nothing else is, then: no card, no headings and no pencil. */
    private var tool: Tool? = null

    /** What has come since is about a page that is not like that any more. */
    private var turn = 0

    /** Nothing was written or pressed since the request was sent, so its answer may open by itself. */
    private var untouched = false

    /** The page as it reads while an answer is held, and how it read before that. */
    private var trying: String? = null

    /** Something to say beside the control for a moment. */
    private var word: String? = null

    /** What the recorder said last about this page. */
    private var ended: String? = null
    private val quiet = Runnable { word = null; show() }

    /** How it read before each stretch of typing, for Undo. */
    private val before = ArrayDeque<Step>()

    /** What Undo took back, for Redo. Gone when something else is written. */
    private val undone = ArrayDeque<Step>()
    private var settled = true

    /** What is being put in by a press. */
    private var puts: List<Put> = emptyList()

    /** What was done last is a step by itself: what is typed next is another. */
    private var apart = false

    /** The keyboard is up, or there is one of its own. Without one nobody is writing, wherever the cursor is. */
    private var keys = false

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
        ended = Recorder.told(name)
        find = intent.getStringExtra(FIND).takeIf { b == null }
        resting = find != null      // it opens where that is, and not at a mistake
        setContentView(screen())
        beside()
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
        untouched = false
        tried(null)
        keepAsks()
        Shelf.settle(this)
        Shelf.send(this)
        super.onPause()
    }

    /** Turned: what stands side by side is laid again. A name that is being typed stays as it is. */
    override fun onConfigurationChanged(now: Configuration) {
        super.onConfigurationChanged(now)
        if (on?.cards?.isNotEmpty() == true) { on = null; slips() }
        beside()
    }

    private val told: () -> Unit = { show() }

    /** Back closes what is open: the headings, the pencil or the card. */
    private val out = object : OnBackPressedCallback(false) { override fun handleOnBackPressed() {
        if (tool != null) closed() else if (seen) whole(false) else if (ink.on) pencil(false) else shut()
    } }

    // ── what is behind the one button ───────────────────────────────────────

    /** [to] is open from here on, and nothing else; or nothing is. */
    private fun open(to: Tool?) {
        if (to == tool) return
        val chosen = if (to == Tool.FIND && paper.hasFocus()) paper.text!!.substring(paper.selectionStart, paper.selectionEnd).takeIf { '\n' !in it }.orEmpty() else ""
        if (to != null) {
            if (!paper.isEnabled) return
            whole(false)
            pencil(false)
            hold()
            opened = false
        }
        panelOff()
        tool = to
        tools.visibility = if (to != null && to != Tool.FIND) View.VISIBLE else View.GONE
        seek.visibility = if (to == Tool.FIND) View.VISIBLE else View.GONE
        band.visibility = if (to == Tool.FIND) View.GONE else View.VISIBLE
        beside()
        if (to == Tool.FIND) write(seek.begin(chosen, false))
        slips()
        if (to != null && to != Tool.FIND) tools.requestFocus()
    }

    /** What was open is put away. */
    private fun panelOff() {
        tools.findFocus()?.let(::quietly)
        tools.shut()
        if (tool != Tool.FIND) return
        seek.findFocus()?.let(::quietly)
        // The cursor goes to what was found.
        places.getOrNull(place)?.let { ours = true; paper.setSelection(it.first, it.last + 1); ours = false }
        places = emptyList()
        paper.places(places, -1)
    }

    /** The cursor is in [field], and the keyboard is there. */
    private fun write(field: View) {
        field.requestFocus()
        field.post { getSystemService(InputMethodManager::class.java).showSoftInput(field, 0) }
    }

    // ── finding in it ───────────────────────────────────────────────────────

    /** Where it is that is looked for, and which of those it is at. */
    private var places: List<IntRange> = emptyList()
    private var place = -1

    private val seeks = object : Seek.Does {
        override fun sought() { if (tool == Tool.FIND) at(places.getOrNull(place)?.first ?: top(), show = true) }

        /** Look again, and be at the first from [from] on. */
        fun at(from: Int, show: Boolean) {
            places = Places.of(paper.text.toString(), seek.what, seek.caps, seek.whole)
            to(places.indexOfFirst { it.first >= from }.let { if (it < 0) 0 else it }, show)
        }

        fun to(at: Int, show: Boolean) {
            place = if (places.isEmpty()) -1 else Math.floorMod(at, places.size)
            seek.says(place, places.size)
            paper.places(places, place)
            if (show) places.getOrNull(place)?.let { bring(it.first, it.last + 1) }
        }

        override fun next(before: Boolean) = to(if (before) place - 1 else place + 1, true)

        override fun replace() {
            val one = places.getOrNull(place) ?: return
            put(listOf(one))
            at(one.first + seek.instead.length, true)
        }

        override fun replaceAll() {
            if (places.isEmpty()) return
            val many = places.size
            put(places)
            seek.findFocus()?.let(::quietly)        // so that it is seen, and Undo with it
            say("$many replaced")
            show()
        }

        private fun put(all: List<IntRange>) {
            val text = paper.text.toString()
            val (now, puts) = Places.replaced(text, all, seek.instead)
            slips = Finds.after(text, puts, slips)
            marked = now
            becomes(now, Finds.after(text, puts, edits), false, puts = puts)
        }

        override fun close() = closed()
    }

    /** What stands first on the screen. */
    private fun top(): Int = paper.layout?.let { it.getLineStart(it.getLineForVertical(scroll.scrollY - paper.totalPaddingTop)) } ?: 0

    /** With a keyboard: what VS Code does with these. */
    override fun dispatchKeyEvent(e: KeyEvent): Boolean {
        if (e.action == KeyEvent.ACTION_DOWN && keyed(e)) { eaten = e.keyCode; return true }
        // Let go, Enter would go on to the next field.
        if (e.action == KeyEvent.ACTION_UP && e.keyCode == eaten) { eaten = -1; return true }
        return super.dispatchKeyEvent(e)
    }

    /** The key that is down and was dealt with here. */
    private var eaten = -1

    private fun keyed(e: KeyEvent): Boolean {
        val ctrl = e.isCtrlPressed || e.isMetaPressed
        val (shift, alt) = e.isShiftPressed to e.isAltPressed
        val finding = tool == Tool.FIND
        when (e.keyCode) {
            KeyEvent.KEYCODE_F -> if (ctrl && !alt && !shift) { open(Tool.FIND); write(seek.begin("", false)) } else return false
            KeyEvent.KEYCODE_H -> if (ctrl && !alt && !shift) { open(Tool.FIND); write(seek.begin("", true)) } else return false
            KeyEvent.KEYCODE_F3 -> if (finding) seeks.next(shift) else open(Tool.FIND)
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> when {
                !finding || seek.findFocus() !is EditText -> return false
                ctrl && alt -> seeks.replaceAll()
                seek.replacing -> seeks.replace()
                else -> seeks.next(shift)
            }
            KeyEvent.KEYCODE_W -> if (finding && alt && !ctrl) seek.turnWhole() else return false
            KeyEvent.KEYCODE_C -> if (finding && alt && !ctrl) seek.turnCapitals() else return false
            // The page's own, and not the one Android has for each field. It knows nothing of what was put right.
            KeyEvent.KEYCODE_Z -> if (ctrl && !alt && seek.findFocus() == null && !note.hasFocus()) { if (shift) { if (undone.isNotEmpty()) step(undone, before) } else undo() } else return false
            KeyEvent.KEYCODE_ESCAPE -> if (out.isEnabled) out.handleOnBackPressed() else return false
            else -> return false
        }
        return true
    }

    /** It was closed, and not left for something else: whoever was writing goes on. */
    private fun closed() {
        // The keyboard is on its way, and the hint is for when it goes.
        if (wrote) resting = true
        open(null)
        again()
    }

    /** What the sheet shows, of the page as it is now. */
    private fun fill() {
        val text = marked
        when (val open = tool ?: return) {
            Tool.MORE -> {
                val wrong = finds.count { it.wrong }
                tools.show(open, wrong) { listOf(
                    Item.Thing("To look at", end = "$wrong") { open(Tool.FOUND) },
                    Item.Thing("Changes") { open(Tool.CHANGES) },
                    Item.Rule,
                    Item.Thing("Find and replace") { open(Tool.FIND) },
                ) }
            }
            Tool.FOUND -> tools.show(open, text to finds) { found(text) }
            Tool.CHANGES -> tools.show(open, text) { changes(text) }
            // Something was written by somebody else meanwhile, or taken back.
            Tool.FIND -> if (sought != text) { sought = text; seeks.at(places.getOrNull(place)?.first ?: top(), false) }
        }
    }

    /** The page as it read when it was looked through last. */
    private var sought: String? = null

    /** Everything that was found, by kind, each in its sentence with what could stand there. */
    private fun found(text: String): List<Item> = Finds.kinds(finds).flatMap { (kind, all) ->
        listOf(Item.Head(kind, all.size)) + all.map { find ->
            val (words, from, to) = Places.around(text, find.start, find.end)
            val offers = if (find.to != null) "Move it" else find.offers.take(3).joinToString(", ") { it.ifEmpty { "Leave out" } }
            Item.Thing(Look.marked(this, words, from until to), Look.both(this, offers, if (find.why == kind) "" else find.why)) { go(find) }
        }
    }.ifEmpty { listOf(Item.Thing("Nothing to look at")) }

    /** What was changed by a press, in the sentence it stands in now, and a way to have it as it was. */
    private fun changes(text: String): List<Item> = Changes.of(before, text).map { one ->
        val (words, from, to) = Places.around(text, one.start, one.end)
        val was = one.was.ifBlank { "nothing" }
        Item.Thing(Look.marked(this, words, from until to), "Was: $was", sign = R.drawable.ic_undo, says = "Take back ${one.now}", signed = { takeBack(one) }) { open(null); bring(one.start, one.end) }
    }.ifEmpty { listOf(Item.Thing("Nothing changed yet")) }

    /** One change is as it was written, and is the writer's own: it is not asked about again. */
    private fun takeBack(one: Change) {
        val text = paper.text.toString()
        if (!text.startsWith(one.now, one.start)) return
        val put = Put(one.start, one.now, one.was)
        val now = text.replaceRange(one.start, one.end, one.was)
        if (one.slipped && one.was.isNotBlank()) {
            val mine = Find(one.start, one.start + one.was.length, one.was, emptyList())
            for (find in listOf(mine, mine.copy(slip = Slip.GRAMMAR))) Shelf.keepWord(this, name, find.name(now))
        }
        slips = Finds.after(text, listOf(put), slips)
        marked = now
        becomes(now, Finds.after(text, listOf(put), edits), false, puts = listOf(put))
    }

    /** To one that was found, with its card open. */
    private fun go(find: Find) {
        open(null)
        if (find !in finds) return
        nothing()
        after = find.start
        offered = find
        opened = true
        slips()
        bring(offered)
    }

    private fun wide() = resources.configuration.screenWidthDp >= WIDE

    /** Over the lower part of the page, or beside it where there is room for both. */
    private fun beside() {
        fun dp(n: Float) = Look.dp(this, n)
        val wide = wide()
        seek.lay(wide)
        val room = if (wide && tools.visibility == View.VISIBLE) dp(BESIDE + 12f) else 0
        (sheet.layoutParams as LinearLayout.LayoutParams).let { if (it.marginEnd != room) { it.marginEnd = room; sheet.layoutParams = it } }
        tools.layoutParams = FrameLayout.LayoutParams(if (wide) dp(BESIDE) else MATCH_PARENT, if (wide) MATCH_PARENT else WRAP_CONTENT, if (wide) Gravity.END else Gravity.BOTTOM)
            .apply { setMargins(dp(12f), if (wide) dp(56f) else 0, dp(12f), dp(88f)) }
    }

    /** A press on the page closes the sheet over it. The press is for the page as well. */
    override fun dispatchTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN && tool != null && tool != Tool.FIND && within(sheet, e) && !within(tools, e)) { wrote = false; open(null) }
        return super.dispatchTouchEvent(e)
    }

    private fun within(view: View, e: MotionEvent): Boolean {
        val at = IntArray(2).also(view::getLocationInWindow)
        return e.x >= at[0] && e.x < at[0] + view.width && e.y >= at[1] && e.y < at[1] + view.height
    }

    /** The headings are seen, and not the page. */
    private var seen = false

    /** The page as its headings, or to read and write on. */
    private fun whole(seen: Boolean) {
        if (seen == this.seen || seen && !paper.isEnabled) return
        if (seen) { open(null); pencil(false) }
        this.seen = seen
        out.isEnabled = seen
        if (seen) quietly(paper)
        if (!seen) quietly(overview)
        overview.visibility = if (seen) View.VISIBLE else View.GONE
        // Still laid out: a heading is gone to as soon as it is pressed.
        scroll.visibility = if (seen) View.INVISIBLE else View.VISIBLE
        slips()
    }

    /** Nobody writes in it any more, and the keyboard is put away. */
    private fun quietly(field: View) {
        field.clearFocus()
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(field.windowToken, 0)
    }

    // ── the pencil ──────────────────────────────────────────────────────────

    /** The pencil is taken up, or put down. What was drawn stays on the page, and in the request. */
    private fun pencil(on: Boolean) {
        if (on == ink.on) return
        if (on) {
            whole(false)
            open(null)
            if (Recorder.hears(name)) Recorder.toggle(this)         // it is kept, in the page
            val draft = Asks.recall(this, name)
            note.show(draft.note)
            note.hint = Asks.unheard(this, name).let { if (it > 0) "Said" else "Note" }
            quietly(paper)
        } else {
            if (Recorder.asks(name)) Recorder.hold(this)
            quietly(note)
        }
        out.isEnabled = on
        ink.on = on
        pencil.isSelected = on
        // The words on offer are what the request is about: that offer was not it.
        if (on) offered?.let { find -> if (find in edits) { ink.under(find.start, find.end); drafted() } }
        opened = false
        word = null
        back()
        slips()
    }

    /** These words are asked about. */
    private fun ask(at: IntRange) {
        offered = null
        pencil(true)
        ink.under(at.first, at.last + 1)
        drafted()
    }

    /** The request as it is drawn and written now. */
    private fun drafted() {
        val text = paper.text.toString()
        Asks.change(this, name) { it.copy(text = text, marks = ink.marks(text), strokes = ink.strokes, note = note.text.toString().trim(), why = "") }
        back()
    }

    private fun asks() {
        if (ink.on) drafted()
        // The laptop may have changed the page since the last answers: the next are fitted in with those.
        keepAsks()
        untouched = true
        Asks.send(this, name)
    }

    /** What is not answered, where it stands on the page now. */
    private fun keepAsks() {
        val text = paper.text.toString()
        Asks.change(this, name) {
            val draft = if (it.sent == null && it.drafted) it.copy(text = text, marks = ink.marks(text), strokes = ink.strokes) else it
            if (it.answer == answer) draft.copy(finds = edits, of = if (edits.isEmpty()) "" else text) else draft
        }
    }

    /** What has become of the request. */
    private fun asked(text: String) {
        val now = Asks.of(this, name)
        if (now.sent != null && ink.on) pencil(false)
        if (now.answer != answer || !read) {
            if (!read || now.strokes != ink.strokes) ink.strokes = now.strokes.map { it.moved(now.text, text) }
            edits = Finds.carried(now.of, text, now.finds)
            if (read && edits.isEmpty()) say("No suggestions")
            if (read && untouched && offered == null) { opened = true; bring(edits.firstOrNull()) }
            answer = now.answer
            read = true
        }
    }

    /** The request on the disk has been looked at. */
    private var read = false

    private fun say(what: String) {
        word = what
        ui.removeCallbacks(quiet)
        ui.postDelayed(quiet, WORD)
    }

    private fun goToHeading(at: Int) {
        whole(false)
        val layout = paper.layout ?: return
        scroll.scrollTo(0, layout.getLineTop(layout.getLineForOffset(at.coerceAtMost(paper.length()))))
    }

    /** The page as it was put in order. It is a step of its own for Undo. */
    private fun shaped(text: String) {
        val change = Sheet.change(paper.text.toString(), text) ?: return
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
        keepAsks()
        Shelf.send(this, name)
        Shelf.check(this, paper.text.toString())
        slips()
    }

    /** The page as the shelf has it. Only what differs is changed, so the cursor stays in its words. */
    private fun show() {
        if (trying != null) return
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
            undone.clear()
            val at = paper.selectionStart
            resting = resting && find != null
            if (left < unheard) before.addLast(Step(text, at, false))
            put(change)
            // The cursor goes on after what was said at it, so what is said next comes after that.
            val here = paper.hasFocus() && settled && at <= change.first && '\n' !in text.substring(at, change.first).trimEnd('\n')
            if (left < unheard && here) paper.setSelection(change.first + change.third.trimEnd('\n').length)
            shown = paper.text.toString()
        }
        val away = Shelf.trouble != null && sheet != null && sheet.waiting
        paper.lighter(if (away) sheet!!.lighter(paper.text.toString()) else emptyList())
        if (paper.isEnabled != (sheet != null)) paper.isEnabled = sheet != null
        unheard = left
        if (sheet != null) asked(paper.text.toString())
        val wait = unheard + if (Asks.of(this, name).sent != null) 1 else 0
        status = when {
            unheard > 0 && !Config.ready(this) && !Ears.busy -> "$unheard not heard yet"
            (Shelf.trouble != null || Asks.away) && wait > 0 -> "$wait to send"
            sheet == null -> Shelf.trouble ?: ""
            else -> word.orEmpty()
        }
        back()
        slips()
        val looking = find?.takeIf { sheet != null && paper.length() > 0 }?.let(Looking::of) ?: return
        find = null
        looking.at(paper.text.toString(), intent.getStringExtra(LINE) ?: "")?.let { at -> paper.post { goTo(at) } }
    }

    private var status = ""

    /** How it goes, or else what can be had for the word that was pressed. */
    private fun says() {
        val asks = status.isEmpty() && more != null
        line.text = if (asks) "Other words" else status
        line.setTextColor(if (asks) Look.ink(this) else Look.faint(this))
        line.isClickable = asks
        line.typeface = if (asks) Typeface.create(Look.hand(this), Typeface.BOLD) else Look.hand(this)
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

    /** Mark the words that may be wrong, and offer what could stand in one of them. */
    private fun slips() {
        val text = paper.text.toString()
        if (seen) overview.show(text)
        val cursor = if (paper.hasFocus() && (keys || !settled)) paper.selectionStart else -1
        val (known, kept) = Shelf.found(text) to Shelf.kept(this, name)
        // A line that was changed is not read yet. What was found in it stands until it is.
        val rows = Marks.rows(text)
        val before = Finds.still(marked, text, slips).filter { find -> rows.last { it.start <= find.start }.said !in known && find.name(text) !in kept }
        slips = (Finds.on(text, known, kept, if (settled) -1 else cursor) + before).sortedBy { it.start }
        marked = text
        finds = edits + slips.filterNot { slip -> edits.any { it.start < slip.end && slip.start < it.end } }
        val away = seen || ink.on || Recorder.hears(name)
        val hidden = away || tool != null
        // Nobody is writing: what the first one is, and why, is shown without a press.
        if (!hidden && !opened && !resting && cursor < 0 && other == null && lessons.isEmpty()) byItself()?.let { opened = true; after = it }
        val next = when {
            hidden -> null
            other != null -> other
            // One's own request first.
            opened -> choice.through(edits.ifEmpty { finds.filter { it.wrong } }, finds, offered, after)
            // What is no mistake is not brought up while somebody writes. It is pressed.
            cursor >= 0 && after < 0 -> choice.near(text, finds.filter { it.wrong && it.slip != Slip.DOUBT }, offered, cursor)
            else -> null
        }
        if (hidden) { other = null; lessons = emptyList() }
        val read = known.keys.containsAll(Finds.lines(text))
        if (next == null && opened && (hidden || read)) { opened = false; if (!hidden) { resting = true; over() } }
        val whole = opened || other != null
        paper.mark(if (ink.on) emptyList() else finds, next)
        val same = next != null && next.was == on?.was && next.offers == on?.offers && next.to == on?.to && next.slip == on?.slip && whole == onWhole
        offered = next
        on = next
        onWhole = whole
        if (next != null && !same) panel.show(next, whole)
        if (next != null) lessons = emptyList()
        large = next != null && whole && Sides.needs(next) || lessons.isNotEmpty()
        val wrong = finds.count { it.wrong }
        control.good = !ink.on && wrong == 0 && text.isNotBlank() && read
        number.text = wrong.toString()
        number.contentDescription = resources.getQuantityString(R.plurals.found, wrong, wrong)
        // What is large has the room of the number too.
        number.visibility = if (hidden || wrong == 0 || large) View.GONE else View.VISIBLE
        pill.elevation = if (number.visibility == View.VISIBLE) Look.dp(this, 4f).toFloat() else 0f
        all.text = if (edits.isEmpty()) "Fix all" else "Take all"
        all.visibility = if (!away && tool != Tool.FIND && (if (edits.isEmpty()) finds.count { it.certain } else edits.count { it.plain }) > 0) View.VISIBLE else View.GONE
        if (hidden) more = null
        says()
        place()
        fill()
    }

    /** Where to begin when the card opens by itself: on the screen. Whoever was writing there is not taken away from it. */
    private fun byItself(): Int? {
        val wrong = finds.filter { it.wrong }.ifEmpty { return null }
        val layout = paper.layout ?: return 0
        fun line(y: Int) = layout.getLineForVertical(y - paper.totalPaddingTop)
        val top = layout.getLineStart(line(scroll.scrollY))
        if (!paper.hasFocus()) return top
        val end = layout.getLineEnd(line(scroll.scrollY + scroll.height))
        return top.takeIf { wrong.any { it.start in top until end } }
    }

    /** What the card was last made for, and whether it takes the whole width. */
    private var on: Find? = null
    private var onWhole = false
    private var large = false

    /** Above the row there is one thing at a time: the request that is written, an offer, or why there is none. */
    private fun place() {
        val why = Asks.of(this, name).why
        val failed = tool == null && offered == null && lessons.isEmpty() && !ink.on && !seen && why.isNotEmpty() && !Recorder.hears(name)
        // Not made again while it stands there: a finger may be on it.
        if (failed && why != failing) panel.failed(why) { asks() }
        failing = if (failed) why else null
        panel.visibility = if (offered != null || failed || lessons.isNotEmpty()) View.VISIBLE else View.GONE
        if (panel.visibility == View.GONE || failed) on = null
        out.isEnabled = tool != null || seen || ink.on || offered != null || lessons.isNotEmpty()
        (card.layoutParams as FrameLayout.LayoutParams).let {
            val end = Look.dp(this, if (large) 12f else 96f)
            if (it.rightMargin != end) { it.rightMargin = end; card.layoutParams = it }
        }
        fit()
        note.visibility = if (ink.on) View.VISIBLE else View.GONE
        offered?.let(::clear)
    }

    /** Why there was no answer, while that is what the card says. */
    private var failing: String? = null

    /** The card leaves a line or two of the page, and the page can be drawn up from under it. */
    private fun fit() {
        fun dp(n: Float) = Look.dp(this, n)
        panel.most = maxOf(dp(120f), scroll.height - dp(108f))
        tools.most = maxOf(dp(160f), scroll.height * 2 / 3)
        val lies = if (panel.visibility == View.VISIBLE) card.height else if (tools.visibility == View.VISIBLE && !wide()) tools.height else 0
        val under = maxOf(dp(136f), lies + dp(24f))
        if (paper.paddingBottom != under) paper.setPadding(paper.paddingLeft, paper.paddingTop, paper.paddingRight, under)
    }

    /** The words on offer are not under the offer. */
    private fun clear(find: Find) = card.post {
        fit()
        val layout = paper.layout ?: return@post
        if (find.end > paper.length() || panel.visibility != View.VISIBLE) return@post
        val under = paper.totalPaddingTop + layout.getLineBottom(layout.getLineForOffset(find.until)) - (scroll.scrollY + scroll.height - card.height - Look.dp(this, 8f))
        if (under > 0) scroll.post { scroll.smoothScrollBy(0, under) }
    }

    private val marking = Runnable { slips() }

    /** Once, when the key has been dealt with. */
    private fun soon() { ui.removeCallbacks(marking); ui.post(marking) }

    /** The page reads [text] now, and [left] is not answered yet. It is a step of its own for Undo. The cursor goes [to] a place in it. */
    private fun becomes(text: String, left: List<Find>, edited: Boolean, to: Int? = null, puts: List<Put> = emptyList()) {
        val change = Sheet.change(paper.text.toString(), text)
        settled = true
        accepting = edited
        ours = true
        this.puts = puts
        if (change != null) paper.text!!.replace(change.first, change.second, change.third)
        if (to != null) paper.setSelection(to.coerceIn(0, paper.length()))
        ours = false
        this.puts = emptyList()
        accepting = false
        apart = true
        edits = left
        offered = null
        // Sent by itself, before anything is typed: it is the editor's, and the rest is not.
        if (edited) { ui.removeCallbacks(send); send.run() } else { Shelf.check(this, text); slips() }
        if (opened) bring(offered)
    }

    private fun take(offer: String) {
        val (now, put) = offered?.with(offer) ?: return
        val text = paper.text.toString()
        if (!text.startsWith(now.was, now.start)) return
        after = now.start + put.length
        val edited = now in edits
        val to = when {
            now.to != null -> null
            paper.hasFocus() && !opened && other == null -> Inserter.after(paper.selectionStart, now.start, now.end, put.length)
            else -> after
        }
        panel.findFocus()?.let(::quietly)       // a name was typed in it
        other = null
        more = null
        if (!edited) {
            if (now.wrong) righted += now.was to put
            // Somebody who writes is not taken elsewhere: the next one is the next on their line.
            if (now.wrong && !opened) after = -1
            opened = opened && now.wrong
        }
        val (next, left) = Finds.taken(text, now, put, edits)
        becomes(next, left, edited, to, put(text, next, now, put))
        if (!now.wrong) again()
    }

    /** What was put in when [find] was taken with [offer]. Words that were left out took a space with them, and a move is none. */
    private fun put(text: String, next: String, find: Find, offer: String): List<Put> = when {
        find.to != null -> emptyList()
        offer.isEmpty() -> listOfNotNull(Sheet.change(text, next)?.let { (from, to, put) -> Put(from, text.substring(from, to), put) })
        else -> listOf(Put(find.start, find.was, offer, slipped = find.wrong))
    }

    /** All that is sure is put right, in one step. What is not is asked about, one at a time. */
    private fun fixAll() {
        val text = paper.text.toString()
        val all = Finds.fixed(text, finds)
        if (all.words.isEmpty()) return
        righted += all.words.map { it.mine to it.right }
        hold()
        after = 0
        // With the list open the rest is read there.
        opened = tool == null
        // What is left between two that were put right has not gone: the first of it is asked about first.
        slips = Finds.after(text, all.words, slips)
        marked = all.text
        becomes(all.text, edits, false, puts = all.words)
    }

    /** Nothing is on the card any more, and what it waited for is not wanted. */
    private fun nothing() {
        turn++
        panel.findFocus()?.let(::quietly)
        other = null
        lessons = emptyList()
        offered = null
    }

    /** The keyboard goes away while there is something to choose. */
    private fun hold() {
        nothing()
        if (paper.hasFocus()) { wrote = true; quietly(paper) }
    }

    /** And comes back to whoever was writing. */
    private fun again() {
        if (!wrote) return
        wrote = false
        ours = true
        paper.requestFocus()
        ours = false
        getSystemService(InputMethodManager::class.java).showSoftInput(paper, 0)
    }

    /** The card is closed, and nothing is answered. */
    private fun shut() {
        nothing()
        resting = true
        opened = false
        after = 0
        again()
        slips()
    }

    /** The last one is answered. If several words followed the same pattern, they are shown together, once. */
    private fun over() {
        val mine = ++turn
        val text = paper.text.toString()
        Shelf.learnt(this, righted.filter { it.second in text }.distinct()) { all ->
            if (turn != mine || isFinishing) return@learnt
            if (all.isEmpty() || all == taught) return@learnt again()
            taught = all
            lessons = all
            panel.remember(all)
            slips()
        }
    }

    /** A place in the words was pressed. What is marked there opens, and gets the press; a second press is for the cursor. */
    private fun pressed(at: Int): Boolean {
        if (ink.on || seen || Recorder.hears(name) || !paper.isEnabled) return false
        val find = finds.filter { at in it.from..it.until }.minByOrNull { if (it.wrong) 0 else 1 }
        if (find == null || find == offered && opened) {
            wrote = false
            if (offered != null || lessons.isNotEmpty()) shut()
            if (find == null) { resting = true; look(at) }
            return false
        }
        hold()
        after = find.start
        offered = find
        opened = true
        untouched = false
        slips()
        return true
    }

    /** Whether there are other words for the one [at] this place. */
    private fun look(at: Int) {
        more = null
        val text = paper.text.toString()
        val word = (if (at < 0) null else Finds.word(text, at)) ?: return says()
        if (finds.any { it.wrong && it.start <= word.last && word.first < it.end }) return says()
        Shelf.others(this, text, word) { if (text == paper.text.toString()) { more = it; says() } }
    }

    private fun others() {
        val word = more ?: return
        hold()
        opened = false
        other = word
        more = null
        slips()
    }

    /** Every answer that needs no choosing is taken. The questions stay. */
    private fun takeAll() {
        var (text, left) = paper.text.toString() to edits
        val puts = mutableListOf<Put>()
        while (true) {
            val next = left.firstOrNull { it.plain } ?: break
            val offer = next.offers.firstOrNull() ?: ""
            val (now, rest) = Finds.taken(text, next, offer, left)
            puts += put(text, now, next, offer)
            text = now
            left = rest
        }
        after = 0
        opened = tool == null && left.isNotEmpty()
        becomes(text, left, true, puts = puts)
    }

    private fun keep() {
        if (failing != null) { Asks.change(this, name) { it.copy(why = "") }; return slips() }
        val now = offered ?: return shut()
        if (!now.wrong) return shut()
        after = now.end
        if (now in edits) { edits = edits - now; keepAsks() } else Shelf.keepWord(this, name, now.name(paper.text.toString()))
        offered = null
        slips()
        if (opened) bring(offered)
    }

    /** The page as it would read with [offer] taken, for as long as the finger is on it. */
    private fun tried(offer: String?) {
        val was = trying
        if (offer == null) {
            Sheet.change(paper.text.toString(), was ?: return)?.let(::put)
            trying = null
            paper.mark(finds, offered)
            return show()
        }
        val find = offered ?: return
        val text = paper.text.toString()
        if (was != null || !text.startsWith(find.was, find.start)) return
        trying = text
        val next = Finds.taken(text, find, offer, emptyList()).first
        paper.mark(emptyList(), null)
        Sheet.change(text, next)?.let { put(it); if (find.to != null) see(it.first) }
    }

    /** Through what there is to look at, from what is on the screen, or no further. */
    private fun goThrough() {
        if (offered != null && opened) return shut()
        val layout = paper.layout ?: return
        hold()
        after = if (edits.isEmpty()) layout.getLineStart(layout.getLineForVertical(scroll.scrollY)) else 0
        opened = true
        slips()
        bring(offered)
    }

    /** The suggestion that is offered is on the screen, wherever the page was. */
    private fun bring(at: Find?) { if (at != null) bring(at.start, at.end) }
    private fun bring(start: Int, end: Int) { paper.post { if (end <= paper.length()) see(start) } }

    private fun see(at: Int) {
        val layout = paper.layout ?: return
        val top = layout.getLineTop(layout.getLineForOffset(at)) + paper.totalPaddingTop
        if (top < scroll.scrollY || top > scroll.scrollY + scroll.height / 2) scroll.smoothScrollTo(0, top - scroll.height / 3)
    }

    /** Change the page without it counting as typing. */
    private fun put(change: Triple<Int, Int, String>) {
        showing = true
        paper.text!!.replace(change.first, change.second, change.third)
        showing = false
    }

    /** With the pencil it is the last mark that is taken back, and then what was said. */
    private fun back() {
        undo.isEnabled = if (ink.on) ink.strokes.isNotEmpty() || Asks.unheard(this, name) > 0 else before.isNotEmpty()
        undo.alpha = if (undo.isEnabled) 1f else .3f
        redo.visibility = if (undone.isEmpty() || ink.on) View.GONE else View.VISIBLE
    }

    private fun typed(text: String, was: String, at: Int) {
        if (trying != null) return
        if (edits.isNotEmpty() && !accepting) edits = Finds.still(was, text, edits)
        if (ink.strokes.isNotEmpty()) ink.strokes = ink.strokes.map { it.moved(was, text) }
        more = null
        other = other?.let { Finds.still(was, text, listOf(it)).firstOrNull() }
        if (showing) return
        if (!accepting && !ours) resting = false
        if (!accepting) untouched = false
        if (!accepting && !ours) { if (tool != null && tool != Tool.FIND) ui.post { open(null) }; opened = false; other = null; lessons = emptyList(); wrote = false; turn++ }
        undone.clear()
        if (settled || apart) { before.addLast(Step(was, at, accepting, puts)); if (before.size > 100) before.removeFirst() }
        settled = false
        apart = false
        back()
        Shelf.typed(this, name, shown, text, accepting)
        shown = text
        soon()
        ui.removeCallbacks(send)
        ui.postDelayed(send, SETTLED)
    }

    private fun undo() {
        if (ink.on) {
            if (ink.strokes.isNotEmpty()) { ink.strokes = ink.strokes.dropLast(1); drafted() }
            else { Asks.forget(this, name); note.hint = "Note"; back() }
            return
        }
        step(before, undone)
    }

    /** The page goes back to the last of [from] that reads otherwise, and [to] has how it reads now. */
    private fun step(from: ArrayDeque<Step>, to: ArrayDeque<Step>) {
        val was = paper.text.toString()
        val next = from.removeLastOrNull() ?: return back()
        val change = Sheet.change(was, next.text) ?: return step(from, to)
        to.addLast(Step(was, paper.selectionStart, next.taken, next.puts))
        put(change)
        paper.setSelection(next.at.coerceIn(0, paper.length()))
        val now = paper.text.toString()
        // A suggestion that is taken again is still the editor's.
        Shelf.typed(this, name, shown, now, next.taken && from === undone)
        shown = now
        settled = true
        back()
        ui.removeCallbacks(send)
        ui.post(send)
    }

    private fun press() {
        whole(false)
        open(null)
        if (Recorder.asks(name)) untouched = true
        else if (ink.on && note.text!!.isNotBlank()) return asks()
        if (!Mic.allowed(this)) { Mic.ask(this); return }
        if (ink.on) drafted()
        val at = if (paper.hasFocus()) paper.selectionStart else paper.length()
        Recorder.toggle(this, Recorder.Companion.Into(name, Marks.near(paper.text.toString(), at), ink.on))
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) press() else Mic.refused(this)
    }

    private val watch = object : Runnable {
        override fun run() {
            // With no laptop a recording is waited for only while the phone listens to it.
            val waits = unheard > 0 && (Config.ready(this@Page) || Ears.busy) || Asks.of(this@Page, name).sent != null
            val idle = Recorder.state == Recorder.Companion.State.IDLE
            val away = Shelf.trouble != null || Asks.away && waits
            if (Recorder.hears(name) != hearing) { hearing = !hearing; slips() }
            val now = Recorder.told(name)
            if (now != ended) { ended = now; now?.let(::say); show() }
            control.mood = when {
                !idle -> Widget.moodOf(Recorder.state)
                away -> Halo.Mood.GONE
                waits -> Halo.Mood.WORKING
                else -> Halo.Mood.WAITING
            }
            val about = Recorder.asks(name)
            note.listening = about
            control.sends = about
            control.loaded = ink.on && note.text!!.isNotBlank()
            if (hearing) { control.hear(Widget.level); if (about) note.hear(Widget.level) }
            control.contentDescription = if (about || idle && control.loaded) "Send" else getString(if (hearing) R.string.stop else R.string.tap)
            ui.postDelayed(this, 125)
        }
    }

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)
        paper = Paper(this).apply {
            setPadding(dp(24f), dp(8f), dp(24f), dp(136f))
            addTextChangedListener(object : TextWatcher {
                private var was = ""
                private var at = 0
                override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) { was = s.toString(); at = start + count }
                override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable) = typed(s.toString(), was, at)
            })
        }
        paper.moved = {
            if (!showing && !accepting && !ours) {
                after = -1
                if (paper.hasFocus()) { opened = false; untouched = false; other = null; lessons = emptyList() }
                // A word that is chosen can be swapped as well as one that is pressed.
                val chosen = paper.selectionStart until paper.selectionEnd
                if (!chosen.isEmpty() && paper.hasFocus() && Finds.word(paper.text.toString(), chosen.first) == chosen) look(chosen.first)
                soon()
            }
        }
        paper.pressed = ::pressed
        paper.asked = ::ask
        tools = Tools(this, ::closed).apply {
            visibility = View.GONE
            addOnLayoutChangeListener { _, _, top, _, bottom, _, wasTop, _, wasBottom -> if (bottom - top != wasBottom - wasTop) post { fit() } }
        }
        seek = Seek(this, seeks).apply { visibility = View.GONE }
        panel = Panel(this, ::take, ::tried, ::keep, { find, who, done -> Shelf.turn(this, find, who, done) }).apply { visibility = View.GONE }
        note = Note(this, ::drafted, ::asks).apply { visibility = View.GONE }
        line = Look.label(TextView(this), 14f, Look.faint(this)).apply { setPadding(dp(8f), 0, dp(8f), 0); gravity = Gravity.CENTER_VERTICAL; accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE; setOnClickListener { others() }; isClickable = false }
        val list = Look.sign(this, R.drawable.ic_docs, "Documents") { finish() }
        undo = Look.sign(this, R.drawable.ic_undo, "Undo") { undo() }
        redo = Look.sign(this, R.drawable.ic_redo, "Redo") { step(undone, before) }.apply { visibility = View.GONE }
        pencil = Look.sign(this, R.drawable.ic_pencil, "Pencil") { if (!ink.on) ink.stylus = false; pencil(!ink.on) }.apply {
            val on = intArrayOf(android.R.attr.state_selected)
            imageTintList = ColorStateList(arrayOf(on, intArrayOf()), intArrayOf(Look.onInk(context), Look.ink(context)))
            background = StateListDrawable().apply { addState(on, GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Look.ink(context)) }) }
        }
        all = Look.loud(Button(this)).apply { setOnClickListener { if (edits.isEmpty()) fixAll() else takeAll() }; minWidth = 0; minimumWidth = 0; setPadding(dp(20f), 0, dp(20f), 0); visibility = View.GONE }
        scroll = ScrollView(this).apply {
            isVerticalScrollBarEnabled = false
            isFillViewport = true
        }
        ink = Ink(this, paper, scroll).apply { begins = { pencil(true) }; drawn = ::drafted }
        if (Build.VERSION.SDK_INT >= 33) paper.isAutoHandwritingEnabled = false       // a stylus draws here
        scroll.addView(FrameLayout(this).apply {
            addView(paper, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(ink, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        val handle = Handle(this, way)
        overview = Headings(this, ::goToHeading, ::shaped).apply { visibility = View.GONE }
        whole = Look.sign(this, R.drawable.ic_outline, "Headings") { whole(!seen) }
        val more = Look.sign(this, R.drawable.ic_more, "More") { if (tool == Tool.MORE) closed() else open(Tool.MORE) }
        sheet = Pinch(this, { !ink.on }) { whole(it) }.apply {
            addView(scroll, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(handle, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(overview, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }
        scroll.setOnScrollChangeListener { _, _, _, _, _ -> paper.scrolled(); handle.invalidate() }
        scroll.addOnLayoutChangeListener { _, _, top, _, bottom, _, wasTop, _, wasBottom ->
            paper.scrolled()
            // The keyboard came or went, or the screen was turned.
            if (bottom - top != wasBottom - wasTop) offered?.let(::clear)
        }
        control = Control(this, true).apply { isClickable = true; isFocusable = true; setOnClickListener { press() } }
        number = Look.label(TextView(this), 17f, Look.ink(this)).apply {
            gravity = Gravity.CENTER
            fontFeatureSettings = "tnum"
            setOnClickListener { goThrough() }
        }
        // The number stands on the control, on one ground. The voice swells past the circle.
        pill = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = GradientDrawable().apply { cornerRadius = dp(36f).toFloat(); setColor(Look.float(context)) }
            addView(number, LinearLayout.LayoutParams(dp(72f), dp(48f)))
            addView(control, LinearLayout.LayoutParams(dp(96f), dp(96f)).apply { val out = -dp(12f); setMargins(out, out, out, out) })
            clipChildren = false
        }
        card = FrameLayout(this).apply {
            clipToPadding = false
            clipChildren = false
            addView(panel, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
            addView(note, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM))
            addOnLayoutChangeListener { _, _, top, _, bottom, _, wasTop, _, wasBottom -> if (bottom - top != wasBottom - wasTop) offered?.let(::clear) }
        }
        val row = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(12f), 0, dp(12f + 72f + 8f), 0)
            addView(undo, LinearLayout.LayoutParams(dp(48f), dp(48f)))
            addView(pencil, LinearLayout.LayoutParams(dp(48f), dp(48f)).apply { marginStart = dp(4f) })
            addView(redo, LinearLayout.LayoutParams(dp(48f), dp(48f)).apply { marginStart = dp(4f) })
            addView(line, LinearLayout.LayoutParams(0, dp(48f), 1f))
            addView(all, LinearLayout.LayoutParams(WRAP_CONTENT, dp(48f)))
        }
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(seek, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            band = FrameLayout(context).apply {
                addView(list, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.START))
                addView(whole, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.END).apply { marginEnd = dp(48f) })
                addView(more, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.END))
                setPadding(dp(12f), dp(4f), dp(12f), dp(4f))
            }
            addView(band, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(sheet, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(row, LinearLayout.LayoutParams(MATCH_PARENT, dp(88f)))
        }
        return FrameLayout(this).apply {
            setBackgroundColor(Look.page(this@Page))
            clipChildren = false
            clipToPadding = false     // the shadow of the pill goes below it
            addView(column, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(card, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply { setMargins(dp(12f), 0, dp(96f), dp(88f)) })
            addView(tools)
            addView(pill, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.END).apply { setMargins(0, 0, dp(12f), dp(8f)) })
            // What nothing else takes is a press outside.
            setOnTouchListener { _, e -> if (e.actionMasked == MotionEvent.ACTION_DOWN && (offered != null || lessons.isNotEmpty())) shut(); false }
            Look.clear(this) { up ->
                val now = up || resources.configuration.keyboard == Configuration.KEYBOARD_QWERTY
                if (now != keys) { keys = now; soon() }
            }
        }
    }
}
