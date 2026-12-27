package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Bundle
import android.text.TextUtils
import android.text.InputType
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView

/**
 * A page seen whole: its headings, and the paragraphs under none. One is pressed to go there, or
 * held and dragged: a section goes before another, and a loose paragraph goes under a heading.
 * [becomes] is told how the page reads then.
 */
@SuppressLint("ViewConstructor")
class Overview(c: Context, private val go: (Int) -> Unit, private val becomes: (String) -> Unit) : ListView(c) {
    /** A row: a heading, by its place among the headings, or a loose paragraph, by its place among those. */
    private data class Row(val at: Int, val loose: Boolean = false)

    private fun dp(n: Float) = Look.dp(context, n)
    private var outline = Outline("")

    /** What is in the list. While a heading is held, those inside it are not there. */
    private var rows = emptyList<Row>()
    private fun all() = outline.loose.indices.map { Row(it, true) } + outline.parts.indices.map { Row(it) }

    /** The row that is held, how far into it, and where the finger is. */
    private var held: Row? = null
    private var into = 0f
    private var finger = 0f
    private var picture: View? = null
    private val card = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Look.float(c); setShadowLayer(dp(12f).toFloat(), 0f, dp(4f).toFloat(), 0x33000000) }

    private val list = Rows()

    init {
        divider = null
        setSelector(Look.pressed(c))
        isVerticalScrollBarEnabled = false
        clipToPadding = false
        setPadding(0, dp(8f), 0, 0)
        setBackgroundColor(Look.page(c))
        adapter = list
        setOnItemClickListener { _, _, at, _ -> go(rows[at].let { if (it.loose) outline.loose[it.at].start else outline.parts[it.at].start }) }
        setOnItemLongClickListener { _, row, at, _ -> lift(rows[at], row) }
    }

    fun show(text: String) {
        if (held != null) return
        outline = Outline(text)
        rows = all()
        list.notifyDataSetChanged()
    }

    private fun lift(it: Row, row: View): Boolean {
        if (if (it.loose) rows.size == 1 else outline.places(it.at).isEmpty()) return false
        held = it
        into = finger - row.top
        if (!it.loose) rows = rows.filter { other -> other.loose || other.at <= it.at || other.at >= outline.after(it.at) }
        picture = list.getView(rows.indexOf(it), null, this).apply {
            visibility = VISIBLE
            measure(MeasureSpec.makeMeasureSpec(this@Overview.width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
            layout(0, 0, measuredWidth, measuredHeight)
        }
        list.notifyDataSetChanged()
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        return true
    }

    /** Before which of the others the held one can stand. A loose paragraph can go anywhere. */
    private fun places(held: Row, others: List<Row>): List<Int> {
        if (held.loose) return others.indices + others.size
        return (outline.places(held.at) + outline.after(held.at)).map { place -> others.indexOfFirst { !it.loose && it.at >= place }.let { if (it < 0) others.size else it } }
    }

    /** The one the held row would stand before, by the finger: the nearest place it can go. */
    private fun drag() {
        val held = held ?: return
        val middle = finger - into + (picture ?: return).height / 2
        // Its own place is not seen and still counts: asked for the row there, the list would say none.
        val over = (0 until childCount).firstOrNull { middle < getChildAt(it).bottom }?.let { firstVisiblePosition + it } ?: rows.size
        val now = rows.indexOf(held)
        val others = rows - held
        val next = places(held, others).minBy { kotlin.math.abs(it - over) }
        if (next != now) {
            rows = others.toMutableList().apply { add(next, held) }
            list.notifyDataSetChanged()
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        }
        val edge = dp(56f)
        if (finger < edge) scrollListBy(-dp(8f)) else if (finger > height - edge) scrollListBy(dp(8f))
        invalidate()
    }

    private val pull = object : Runnable { override fun run() { if (held != null) { drag(); postOnAnimation(this) } } }

    private fun drop(done: Boolean) {
        removeCallbacks(pull)
        val it = held ?: return
        val at = rows.indexOf(it)
        val (over, under) = rows.getOrNull(at - 1) to rows.getOrNull(at + 1)
        held = null
        picture = null
        rows = all()
        list.notifyDataSetChanged()
        if (!done) return
        if (it.loose) becomes(outline.put(it.at, over?.takeIf { !it.loose }?.at, under?.takeIf { it.loose }?.at))
        else becomes(outline.moved(it.at, under?.at ?: outline.parts.size))
    }

    @SuppressLint("ClickableViewAccessibility")      // a screen reader has Move up and Move down
    override fun onTouchEvent(e: MotionEvent): Boolean {
        finger = e.y
        if (held == null) return super.onTouchEvent(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_MOVE -> { removeCallbacks(pull); pull.run() }
            MotionEvent.ACTION_UP -> { drop(true); cancel(e) }
            MotionEvent.ACTION_CANCEL -> { drop(false); cancel(e) }
        }
        return true
    }

    /** The list had the finger before the section was lifted, and is still waiting for the end of it. */
    private fun cancel(e: MotionEvent) = MotionEvent.obtain(e).run { action = MotionEvent.ACTION_CANCEL; super.onTouchEvent(this); recycle() }

    override fun dispatchDraw(canvas: Canvas) {
        super.dispatchDraw(canvas)
        val row = picture ?: return
        val at = (finger - into).coerceIn(0f, maxOf(0f, height - row.height.toFloat()))
        canvas.drawRoundRect(dp(12f).toFloat(), at, width - dp(12f).toFloat(), at + row.height, dp(8f).toFloat(), dp(8f).toFloat(), card)
        canvas.save()
        canvas.translate(0f, at)
        row.draw(canvas)
        canvas.restore()
    }

    private inner class Rows : BaseAdapter() {
        override fun getCount() = rows.size
        override fun getItem(at: Int) = at
        override fun getItemId(at: Int) = rows[at].let { if (it.loose) -1L - it.at else it.at.toLong() }
        override fun hasStableIds() = true
        override fun getView(at: Int, old: View?, parent: ViewGroup?): View {
            val row = old as? LinearLayout ?: LinearLayout(context).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(TextView(context).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(Look.label(TextView(context), 14f, Look.faint(context)).apply { setPadding(dp(16f), 0, 0, 0) })
                minimumHeight = dp(52f)
            }
            val part = if (rows[at].loose) null else outline.parts[rows[at].at]
            val deep = if (part == null) 0 else part.level - outline.parts.drop(if (outline.titled) 1 else 0).minOf { it.level }
            val (words, count) = row.getChildAt(0) as TextView to row.getChildAt(1) as TextView
            Look.label(words, if (part != null && deep <= 0) 21f else 17f, Look.ink(context))
            words.setTypeface(words.typeface, if (part == null) Typeface.NORMAL else Typeface.BOLD)
            words.text = part?.title?.ifEmpty { "No name" } ?: outline.loose[rows[at].at].words
            val many = part?.count ?: 0
            count.text = if (many == 0) "" else "$many"
            row.setPadding(dp(24f) + dp(16f) * maxOf(0, deep), 0, dp(24f), 0)
            row.visibility = if (rows[at] == held) INVISIBLE else VISIBLE
            row.accessibilityDelegate = if (part == null) null else Steps(rows[at].at)
            return row
        }
    }

    /** What dragging does, for who cannot drag. */
    private inner class Steps(private val part: Int) : AccessibilityDelegate() {
        private fun up() = outline.places(part).lastOrNull { it < part }
        private fun down() = outline.places(part).firstOrNull { it > part }
        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            if (up() != null) info.addAction(AccessibilityNodeInfo.AccessibilityAction(R.id.move_up, "Move up"))
            if (down() != null) info.addAction(AccessibilityNodeInfo.AccessibilityAction(R.id.move_down, "Move down"))
        }
        override fun performAccessibilityAction(host: View, action: Int, args: Bundle?): Boolean {
            val place = when (action) { R.id.move_up -> up(); R.id.move_down -> down(); else -> return super.performAccessibilityAction(host, action, args) } ?: return false
            becomes(outline.moved(part, place))
            return true
        }
    }
}

/** The headings, and under the last of them a line to name one more. */
@SuppressLint("ViewConstructor")
class Headings(c: Context, go: (Int) -> Unit, private val becomes: (String) -> Unit) : ViewGroup(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private val rows = Overview(c, go, becomes)
    private var text = ""
    private val name = Look.label(EditText(c), 17f, Look.ink(c)).let { it as EditText }.apply {
        hint = "Heading"
        background = null
        setHintTextColor(Look.faint(c))
        setPadding(dp(24f), 0, dp(24f), 0)
        gravity = Gravity.CENTER_VERTICAL
        isSingleLine = true
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
        imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        // It goes on being written in, for the next one.
        setOnEditorActionListener { _, _, key -> if (key == null || key.action == KeyEvent.ACTION_DOWN) add(); true }
    }

    init {
        setBackgroundColor(Look.page(c))
        addView(rows)
        addView(name)
    }

    private fun add() {
        val title = name.text.trim().toString()
        if (title.isEmpty()) return
        name.text = null
        becomes(Outline(text).added(title))
        rows.post { rows.setSelection(rows.count - 1) }
    }

    fun show(text: String) { this.text = text; rows.show(text) }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val (wide, high) = MeasureSpec.getSize(widthSpec) to MeasureSpec.getSize(heightSpec)
        val across = MeasureSpec.makeMeasureSpec(wide, MeasureSpec.EXACTLY)
        name.measure(across, MeasureSpec.makeMeasureSpec(dp(52f), MeasureSpec.EXACTLY))
        rows.measure(across, MeasureSpec.makeMeasureSpec(high - name.measuredHeight, MeasureSpec.AT_MOST))
        setMeasuredDimension(wide, high)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        rows.layout(0, 0, r - l, rows.measuredHeight)
        name.layout(0, rows.measuredHeight, r - l, rows.measuredHeight + name.measuredHeight)
    }

    /** An empty place under the rows is not the page behind them. */
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent) = true
}

/** Two fingers drawn together over what is in it, or apart. One finger is not its business. */
@SuppressLint("ViewConstructor")
class Pinch(c: Context, private val able: () -> Boolean, private val pinched: (together: Boolean) -> Unit) : FrameLayout(c) {
    private var size = 1f
    private var told = false
    private val two = ScaleGestureDetector(c, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScaleBegin(d: ScaleGestureDetector): Boolean { size = 1f; told = false; return true }
        override fun onScale(d: ScaleGestureDetector): Boolean {
            size *= d.scaleFactor
            if (!told && (size < .8f || size > 1.25f)) { told = true; pinched(size < 1f) }
            return true
        }
    })

    override fun dispatchTouchEvent(e: MotionEvent): Boolean { if (able()) two.onTouchEvent(e); return super.dispatchTouchEvent(e) }
    override fun onInterceptTouchEvent(e: MotionEvent) = e.pointerCount > 1 && able()
    @SuppressLint("ClickableViewAccessibility")      // the headings have a button too
    override fun onTouchEvent(e: MotionEvent) = true
}
