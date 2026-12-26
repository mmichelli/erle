package no.michelli.erle

import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.text.TextUtils
import android.text.format.DateUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.BaseAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.widget.doAfterTextChanged
import java.text.DateFormat

/** The documents, and one button: press, talk, press again, and it is typed on the laptop. */
class Home : AppCompatActivity() {
    private val ui = Handler(Looper.getMainLooper())
    private lateinit var ring: Halo
    private lateinit var line: TextView
    private lateinit var list: ListView
    private lateinit var fresh: EditText
    private lateinit var above: View
    private lateinit var below: View
    private var docs: List<Shelf.Entry> = emptyList()

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        setContentView(screen())
        if (b != null) return
        if (!Config.ready(this)) startActivity(Intent(this, Setup::class.java))
        else Shelf.last(this)?.takeIf { Shelf.has(this) && Shelf.sheet(this, it) != null }?.let { startActivity(Page.of(this, it)) }
    }

    override fun onResume() {
        super.onResume()
        Shelf.warm(this)
        Bubble.asWanted(this)
        Bubble.here(true)
        Shelf.told += told
        told()
        ui.post(watch)
        ui.post(look)
        ask()
    }

    private val told: () -> Unit = {
        val has = Shelf.has(this)
        val now = if (has) found(fresh.text.toString().trim()) else emptyList()
        if (now != docs) {
            // What is new comes in above. At the top it is seen, and further down nothing moves.
            val top = !list.canScrollVertically(-1)
            docs = now
            rows.notifyDataSetChanged()
            if (top) list.setSelection(0)
        }
        list.visibility = if (has) View.VISIBLE else View.GONE
        fresh.visibility = list.visibility
        above.visibility = if (has) View.GONE else View.VISIBLE
        below.visibility = above.visibility
        val size = Look.dp(this, if (has) 88f else 168f)
        if (ring.layoutParams.width != size) ring.layoutParams = ring.layoutParams.apply { width = size; height = size }
    }

    private val look = object : Runnable {
        override fun run() {
            Shelf.send(this@Home)
            ui.postDelayed(this, 5000)
        }
    }

    /** Newest first, or the ones that answer what was typed, the closest first. */
    private fun found(typed: String): List<Shelf.Entry> {
        val all = Shelf.list(this)
        if (typed.isEmpty()) return all
        return all.mapNotNull { doc -> Sheet.answers(doc.name, typed)?.let { it to doc } }.sortedBy { it.first }.map { it.second }
    }

    /** The document that was named, or a new one. */
    private fun make() {
        val typed = Sheet.named(fresh.text.toString())
        if (typed.isEmpty()) return
        val name = docs.firstOrNull()?.name?.takeIf { Sheet.answers(it, typed) == 0 } ?: typed
        fresh.text.clear()
        (fresh.parent as View).requestFocus()       // or the keyboard is up again on the way back
        Shelf.new(this, name)
        startActivity(Page.of(this, name))
    }

    private val rows = object : BaseAdapter() {
        override fun getCount() = docs.size
        override fun getItem(at: Int) = docs[at]
        override fun getItemId(at: Int) = docs[at].name.hashCode().toLong()
        override fun getView(at: Int, old: View?, parent: ViewGroup): View {
            val row = old as? LinearLayout ?: LinearLayout(this@Home).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(Look.dp(context, 24f), Look.dp(context, 12f), Look.dp(context, 24f), Look.dp(context, 12f))
                addView(Look.label(TextView(context), 17f, Look.ink(context)))
                addView(Look.label(TextView(context), 14f, Look.faint(context)))
            }
            val doc = docs[at]
            (row.getChildAt(0) as TextView).text = Sheet.leaf(doc.name)
            val day = DateUtils.formatSameDayTime(doc.changed, System.currentTimeMillis(), DateFormat.MEDIUM, DateFormat.SHORT)
            (row.getChildAt(1) as TextView).text = listOf(Sheet.within(doc.name).replace("/", " / "), day).filter { it.isNotEmpty() }.joinToString("  ")
            return row
        }
    }

    override fun onPause() {
        Bubble.here(false)
        Shelf.told -= told
        ui.removeCallbacksAndMessages(null)
        super.onPause()
    }

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)
        ring = Halo(this).apply {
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
        val settings = Look.quiet(Button(this)).apply {
            text = "Settings"
            setOnClickListener { startActivity(Intent(this@Home, Setup::class.java)) }
        }
        fresh = Look.label(EditText(this), 17f, Look.ink(this)).let { it as EditText }.apply {
            hint = "Find or new"
            setHintTextColor(Look.faint(context))
            background = null
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_GO
            setPadding(dp(24f), dp(16f), dp(24f), dp(16f))
            doAfterTextChanged { told(); list.setSelection(0) }
            setOnEditorActionListener { _, _, _ -> make(); true }
        }
        list = ListView(this).apply {
            divider = null
            adapter = rows
            setOnItemClickListener { _, _, at, _ -> startActivity(Page.of(this@Home, docs[at].name)) }
        }
        above = View(this)
        below = View(this)
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setBackgroundColor(Look.page(this@Home))
            isFocusableInTouchMode = true
            addView(fresh, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(list, LinearLayout.LayoutParams(MATCH_PARENT, 0, 6f))
            addView(above, LinearLayout.LayoutParams(0, 0, 1f))
            addView(line, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(below, LinearLayout.LayoutParams(0, 0, 1f))
            addView(ring, LinearLayout.LayoutParams(dp(168f), dp(168f)))
            addView(settings, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                topMargin = dp(8f); bottomMargin = dp(8f)
            })
            Look.clear(this) { keyboard ->
                // Looking for something: the room is for what is found.
                val room = if (keyboard && Shelf.has(context)) View.GONE else View.VISIBLE
                ring.visibility = room
                settings.visibility = room
            }
        }
    }

    private fun press() {
        when {
            !Config.ready(this) -> startActivity(Intent(this, Setup::class.java))
            !Mic.allowed(this) -> Mic.ask(this)
            else -> Recorder.toggle(this)
        }
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) press() else Mic.refused(this)
    }

    /** Is the laptop there? Said before anything is, not after. */
    private fun ask() {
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
            ring.mood(Widget.moodOf(state))
            if (state == Recorder.Companion.State.LISTENING) ring.hear(Widget.level)
            if (state != last) {
                ring.contentDescription = getString(when (state) {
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
