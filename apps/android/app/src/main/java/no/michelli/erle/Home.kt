package no.michelli.erle

import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.text.SpannableString
import android.text.TextUtils
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.widget.doAfterTextChanged
import java.time.LocalDate
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import kotlin.math.roundToInt

/** The documents, and one button: press, talk, press again, and it is typed on the laptop. */
class Home : AppCompatActivity() {
    private companion object {
        const val FOLDER = "folder"
        const val MOST = 50
        val namer: ExecutorService = Executors.newSingleThreadExecutor()
    }

    private val ui = Handler(Looper.getMainLooper())
    private lateinit var control: Control
    private lateinit var line: TextView
    private lateinit var list: ListView
    private lateinit var fresh: EditText
    private lateinit var above: View
    private lateinit var below: View
    private lateinit var words: LinearLayout
    private lateinit var handle: Handle
    private lateinit var update: TextView

    /** One row: a document, or what was typed as a new one. [line] is where in it the words are. */
    private data class Row(val name: String, val changed: Long, val line: String? = null, val new: Boolean = false)

    private var docs: List<Row> = emptyList()
    /** The documents [docs] is made of, the folder it shows, and what was typed. */
    private var all: List<Shelf.Entry> = ArrayList()       // not the one empty list there is: the first look at it is always new
    private var folder = ""
    @Volatile private var typed = ""
    /** The names that answer [answered], which is what is typed now or was a moment ago. */
    private var named: List<Row> = emptyList()
    private var answered = ""
    /** What the laptop found inside documents, for what is typed now. */
    private var inside: List<Row> = emptyList()
    private var away = false
    private var moving = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        folder = b?.getString(FOLDER) ?: ""
        setContentView(screen())
        onBackPressedDispatcher.addCallback(this, out)
        if (b != null) return
        // The first time. Who writes here without a laptop is not asked for one each time.
        if (!Config.ready(this) && !Shelf.has(this)) startActivity(Intent(this, Setup::class.java))
        else Shelf.last(this)?.takeIf { Shelf.has(this) && Shelf.sheet(this, it) != null }?.let { startActivity(Blood.open(this, it)) }
    }

    override fun onResume() {
        super.onResume()
        Shelf.warm(this)
        Bubble.asWanted(this)
        Bubble.here(true)
        Update.daily(this)
        Shelf.told += told
        told()
        ui.post(watch)
        ui.post(look)
        hello()
    }

    override fun onSaveInstanceState(b: Bundle) {
        super.onSaveInstanceState(b)
        b.putString(FOLDER, folder)
    }

    /** Back empties the field, and then goes out of the folder. */
    private val out = object : OnBackPressedCallback(false) {
        override fun handleOnBackPressed() = if (typed.isNotEmpty()) fresh.text.clear() else enter(Sheet.within(folder))
    }

    private val told: () -> Unit = { fill() }

    /** The list as it is now. Not under a moving finger: then it waits until that is still. */
    private fun fill(again: Boolean = false) {
        if (moving && !again) return
        val has = lists()
        val now = if (has) Shelf.list(this) else emptyList()
        val gone = Shelf.trouble != null
        if (again || now !== all || gone != away) {
            all = now
            away = gone
            if (folder.isNotEmpty() && now.none { it.name.startsWith("$folder/") }) folder = ""
            if (typed.isEmpty()) show(again) else name(again)
        }
        list.visibility = if (has) View.VISIBLE else View.GONE
        (list.parent as View).visibility = list.visibility
        fresh.visibility = list.visibility
        above.visibility = if (has) View.GONE else View.VISIBLE
        below.visibility = above.visibility
        update.visibility = if (Update.row(this) == null) View.GONE else View.VISIBLE
    }

    /** Whether there is a list. With no laptop there always is, so that a page can be begun by writing. */
    private fun lists() = !Config.ready(this) || Shelf.has(this)

    /** Lay out the rows. What stands first stays first, unless it is another list ([fromTop]). */
    private fun show(fromTop: Boolean) {
        val first = list.firstVisiblePosition
        val was = docs.getOrNull(first)?.name.takeIf { !fromTop && list.canScrollVertically(-1) }
        val high = list.getChildAt(0)?.top ?: 0
        docs = rows()
        adapter.notifyDataSetChanged()
        val at = was?.let { name -> docs.indexOfFirst { it.name == name } } ?: 0
        if (was == null) list.setSelection(0) else if (at >= 0) list.setSelectionFromTop(at, high)
        out.isEnabled = typed.isNotEmpty() || folder.isNotEmpty()
        folders()
        handle.invalidate()
    }

    /** Newest first; or the names that answer what was typed, a new one, and what is inside others. */
    private fun rows(): List<Row> {
        // Nothing is written yet: the day's page, where what is said from here goes too.
        if (typed.isEmpty() && all.isEmpty()) return listOf(Row(LocalDate.now().toString(), 0, new = true))
        if (typed.isEmpty()) return Drawer.inside(all, folder).map { Row(it.name, it.changed) }
        val there = named.mapTo(HashSet()) { it.name }
        return named + inside.filter { it.name !in there }
    }

    /** Look among the names, away from the thread that draws: there can be tens of thousands. */
    private fun name(fromTop: Boolean) {
        val (asked, among, here) = Triple(typed, all, folder)
        namer.execute {
            if (typed != asked) return@execute
            val found = names(asked, among, here)
            list.post { if (typed == asked) { named = found; answered = asked; show(fromTop) } }
        }
    }

    /** What Enter opens: the first of what answers all that is typed, also when it was typed fast. */
    private fun first(): Row? = when (typed) {
        "" -> null
        answered -> docs.firstOrNull()
        else -> names(typed, all, folder).firstOrNull()
    }

    /** The names that answer, the best first, and then a new one unless it is there. */
    private fun names(typed: String, all: List<Shelf.Entry>, folder: String): List<Row> {
        val looking = Looking.of(typed) ?: return emptyList()
        val named = all.mapNotNull { doc -> looking.name(doc.name)?.let { it to doc } }.sortedBy { it.first }
        val new = Drawer.placed(typed, folder).takeIf { it.isNotEmpty() && Looking.pattern(typed) == null && named.firstOrNull()?.first != 0 }
        return named.take(MOST).map { Row(it.second.name, it.second.changed) } + listOfNotNull(new?.let { Row(it, 0, new = true) })
    }

    /** Where you are, and the folders to go to from here. */
    private fun folders() {
        val inHere = if (typed.isEmpty()) Drawer.folders(all, folder) else emptyList()
        val path = folder.split('/').filter { it.isNotEmpty() }
        val row = words.parent as View
        row.visibility = if (typed.isEmpty() && (path.isNotEmpty() || inHere.isNotEmpty())) View.VISIBLE else View.GONE
        val now = path.indices.map { path.take(it + 1).joinToString("/") } to inHere
        if (words.tag == now) return
        words.tag = now
        words.removeAllViews()
        fun word(says: String, here: Boolean, to: String) = words.addView(Look.answer(this, says, if (here) Look.ink(this) else Look.faint(this)) { enter(to) })
        word("All", true, "")
        now.first.forEach { word(Sheet.leaf(it), true, it) }
        inHere.forEach { word(it, false, if (folder.isEmpty()) it else "$folder/$it") }
        row.scrollTo(0, 0)
    }

    private fun enter(to: String) {
        folder = to
        fill(again = true)
    }

    /** Something was typed. The names answer at once, and the laptop is asked what is inside. */
    private fun sought() {
        typed = fresh.text.toString().trim()
        inside = emptyList()
        if (typed.isEmpty()) answered = ""
        fill(again = true)
        ui.removeCallbacks(ask)
        if (typed.isNotEmpty()) ui.postDelayed(ask, 120)
    }

    private val ask = Runnable {
        val asked = typed
        Shelf.find(this, asked, { typed == asked }) { found ->
            val times = all.associate { it.name to it.changed }
            val there = inside.mapTo(HashSet()) { it.name }
            inside = inside + found.filter { it.first !in there }.map { (name, line) -> Row(name, times[name] ?: 0, line) }
            show(false)
        }
    }

    private val look = object : Runnable {
        override fun run() {
            Shelf.send(this@Home)
            ui.postDelayed(this, 5000)
        }
    }

    private fun open(row: Row) {
        val asked = typed
        fresh.text.clear()
        (fresh.parent as View).requestFocus()       // or the keyboard is up again on the way back
        if (row.new) Shelf.new(this, row.name) else Shelf.fetch(this, row.name)
        startActivity(Blood.open(this, row.name, asked.takeIf { row.line != null }, row.line))
    }

    private val adapter = object : BaseAdapter() {
        override fun getCount() = docs.size
        override fun getItem(at: Int) = docs[at]
        override fun getItemId(at: Int) = docs[at].name.hashCode().toLong()
        override fun getView(at: Int, old: View?, parent: ViewGroup): View {
            fun dp(n: Float) = Look.dp(this@Home, n)
            val row = old as? LinearLayout ?: LinearLayout(this@Home).apply {
                setPadding(dp(24f), dp(12f), dp(24f), dp(12f))
                isBaselineAligned = true
                addView(Look.label(TextView(context), 14f, Look.faint(context)).apply { maxLines = 1 }, LinearLayout.LayoutParams(dp(96f), WRAP_CONTENT))
                addView(LinearLayout(context).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(Look.label(TextView(context), 17f, Look.ink(context)))
                    addView(Look.label(TextView(context), 14f, Look.faint(context)).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
                }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            }
            val doc = docs[at]
            val (name, about) = (row.getChildAt(1) as LinearLayout).let { it.getChildAt(0) as TextView to it.getChildAt(1) as TextView }
            val looking = Looking.of(typed)
            name.text = heavier(Sheet.leaf(doc.name), if (doc.line == null && !doc.new) looking else null)
            name.setTextColor(if (away && !doc.new && !Shelf.here(this@Home, doc.name)) Look.faint(this@Home) else Look.ink(this@Home))
            about.text = if (doc.line != null) heavier(doc.line, looking) else Drawer.where(doc.name, if (typed.isEmpty()) folder else "")
            about.visibility = if (about.text.isEmpty()) View.GONE else View.VISIBLE
            return row
        }
    }

    /**
     * A date is said once for all that follow, and stays at the top while they pass. What was
     * looked for is not in order, so there every row says its own.
     */
    private fun dates() {
        for (n in 0 until list.childCount) {
            val row = list.getChildAt(n) as LinearLayout
            val at = list.firstVisiblePosition + n
            val day = said(docs.getOrNull(at) ?: return)
            val says = if (n > 0 && typed.isEmpty() && said(docs[at - 1]) == day) "" else day
            val date = row.getChildAt(0) as TextView
            if (date.text.toString() != says) date.text = says
            val room = row.height - row.paddingBottom - date.bottom
            date.translationY = if (n == 0) (-row.top).coerceIn(0, maxOf(0, room)).toFloat() else 0f
        }
    }

    private fun said(row: Row) = if (row.new) "New" else Drawer.whenever(Drawer.day(row.changed), LocalDate.now())

    /** What was looked for stands out in what was found. */
    private fun heavier(text: String, looking: Looking?): CharSequence {
        val marks = looking?.marks(text).orEmpty()
        if (marks.isEmpty()) return text
        return SpannableString(text).apply {
            for (mark in marks) {
                setSpan(StyleSpan(Typeface.BOLD), mark.first, mark.last + 1, 0)
                setSpan(ForegroundColorSpan(Look.ink(this@Home)), mark.first, mark.last + 1, 0)
            }
        }
    }

    /** The list, as the handle moves it. */
    private val way = object : Handle.Way {
        private fun most() = docs.size - list.childCount
        override fun at() = if (typed.isNotEmpty() || most() <= 1) null else (list.firstVisiblePosition / most().toFloat()).coerceIn(0f, 1f)
        override fun go(to: Float) = list.setSelection((to * most()).roundToInt())
        override fun says() = docs.getOrNull(list.firstVisiblePosition)?.let { Drawer.month(Drawer.day(it.changed)) } ?: ""
    }

    override fun onPause() {
        Bubble.here(false)
        Shelf.told -= told
        ui.removeCallbacksAndMessages(null)
        super.onPause()
    }

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)
        control = Control(this, true).apply {
            contentDescription = getString(R.string.tap)
            isClickable = true
            isFocusable = true
            setOnClickListener { press() }
        }
        line = Look.label(TextView(this), 20f, Look.ink(this)).apply {
            gravity = Gravity.CENTER
            maxLines = 10
            ellipsize = TextUtils.TruncateAt.END
            setPadding(dp(24f), dp(8f), dp(24f), 0)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        // Where they are on a page too, so that the control is at the same place.
        val bottom = FrameLayout(this).apply {
            clipChildren = false
            val settings = Look.sign(context, R.drawable.ic_settings, "Settings") { startActivity(Intent(context, Setup::class.java)) }
            addView(settings, FrameLayout.LayoutParams(dp(48f), dp(48f), Gravity.START or Gravity.CENTER_VERTICAL).apply { marginStart = dp(12f) })
            addView(control, FrameLayout.LayoutParams(dp(96f), dp(96f), Gravity.END or Gravity.CENTER_VERTICAL))
        }
        fresh = Look.label(EditText(this), 17f, Look.ink(this)).let { it as EditText }.apply {
            hint = "Find or create"
            setHintTextColor(Look.faint(context))
            background = null
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_GO
            setPadding(dp(24f), dp(16f), dp(24f), dp(16f))
            doAfterTextChanged { sought() }
            setOnEditorActionListener { _, _, _ -> first()?.let(::open); true }
        }
        // The list tells of its place as soon as it is listened to, so these are there before that.
        handle = Handle(this, way)
        list = ListView(this)
        list.apply {
            divider = null
            isVerticalScrollBarEnabled = false
            adapter = this@Home.adapter
            setOnItemClickListener { _, _, at, _ -> open(docs[at]) }
            setOnScrollListener(object : AbsListView.OnScrollListener {
                override fun onScrollStateChanged(on: AbsListView, state: Int) {
                    moving = state != AbsListView.OnScrollListener.SCROLL_STATE_IDLE
                    if (!moving) fill()
                }
                override fun onScroll(on: AbsListView, first: Int, seen: Int, all: Int) {
                    dates()
                    handle.invalidate()
                }
            })
        }
        words = LinearLayout(this)
        val row = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
            visibility = View.GONE
            setPadding(dp(12f), 0, dp(12f), 0)
            clipToPadding = false
            addView(words)
        }
        val drawer = FrameLayout(this).apply {
            addView(list, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(handle, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }
        update = Look.answer(this, "Update Erle", Look.ink(this)) { Update.press(this) }.apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(24f), 0, dp(24f), 0)
            setBackgroundResource(Look.pressed(context))
        }
        val foot = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            clipChildren = false
            addView(update, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(bottom, LinearLayout.LayoutParams(MATCH_PARENT, dp(88f)))
        }
        above = View(this)
        below = View(this)
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            clipChildren = false      // the control is larger than its row
            setBackgroundColor(Look.page(this@Home))
            isFocusableInTouchMode = true
            defaultFocusHighlightEnabled = false      // it holds the focus, and is not a thing to press
            addView(fresh, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(drawer, LinearLayout.LayoutParams(MATCH_PARENT, 0, 6f))
            addView(above, LinearLayout.LayoutParams(0, 0, 1f))
            addView(line, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(below, LinearLayout.LayoutParams(0, 0, 1f))
            addView(foot, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            Look.clear(this) { keyboard ->
                // Looking for something: the room is for what is found.
                foot.visibility = if (keyboard && lists()) View.GONE else View.VISIBLE
            }
        }
    }

    private fun press() {
        when {
            !Config.hears(this) -> startActivity(Intent(this, Setup::class.java))
            !Mic.allowed(this) -> Mic.ask(this)
            else -> Recorder.toggle(this)
        }
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) press() else Mic.refused(this)
    }

    /** Is the laptop there? Said before anything is, not after. */
    private fun hello() {
        if (!Config.ready(this)) return
        Thread {
            val heard = Desk.answers(this)
            ui.post {
                if (Recorder.state != Recorder.Companion.State.IDLE) return@post
                line.text = if (heard is Heard.Trouble) heard.why else Recorder.said ?: ""
            }
        }.start()
    }

    private var last = Recorder.Companion.State.IDLE

    private val watch = object : Runnable {
        override fun run() {
            val state = Recorder.state
            val unreachable = state == Recorder.Companion.State.IDLE && Shelf.trouble != null
            control.mood = if (unreachable) Halo.Mood.GONE else Widget.moodOf(state)
            if (state == Recorder.Companion.State.LISTENING) control.hear(Widget.level)
            if (state != last) {
                control.contentDescription = getString(when (state) {
                    Recorder.Companion.State.LISTENING -> R.string.stop
                    Recorder.Companion.State.SENDING -> R.string.cancel
                    Recorder.Companion.State.IDLE -> R.string.tap
                })
                line.text = if (state == Recorder.Companion.State.IDLE) Recorder.said ?: "" else ""
                last = state
            }
            ui.postDelayed(this, 125)
        }
    }
}
