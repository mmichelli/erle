package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Bundle
import android.text.TextUtils
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView

/** A page seen whole: its headings. One is pressed to go there, or held and dragged to move its section. */
@SuppressLint("ViewConstructor")
class Overview(c: Context, private val go: (Int) -> Unit, private val move: (Int, Int) -> Unit) : ListView(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private var outline = Outline("")

    /** The headings in the list, by their place in the note. While one is held, those inside it are not there. */
    private var rows = emptyList<Int>()
    private val first get() = if (outline.loose == null) 0 else 1

    /** The heading that is held, how far into its row, and where the finger is. */
    private var held = -1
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
        setPadding(0, dp(8f), 0, dp(48f))
        setBackgroundColor(Look.page(c))
        adapter = list
        setOnItemClickListener { _, _, at, _ -> go(if (at < first) 0 else outline.parts[rows[at - first]].start) }
        setOnItemLongClickListener { _, row, at, _ -> at >= first && lift(rows[at - first], row) }
    }

    fun show(text: String) {
        if (held >= 0) return
        outline = Outline(text)
        rows = outline.parts.indices.toList()
        list.notifyDataSetChanged()
    }

    private fun lift(part: Int, row: View): Boolean {
        if (outline.places(part).isEmpty()) return false
        held = part
        into = finger - row.top
        rows = rows.filter { it <= part || it >= outline.after(part) }
        picture = list.getView(rows.indexOf(part) + first, null, this).apply {
            visibility = VISIBLE
            measure(MeasureSpec.makeMeasureSpec(this@Overview.width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
            layout(0, 0, measuredWidth, measuredHeight)
        }
        list.notifyDataSetChanged()
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        return true
    }

    /** The heading the held one would stand before, by the finger: the nearest place it can go. */
    private fun drag() {
        val middle = finger - into + (picture ?: return).height / 2
        val over = pointToPosition(width / 2, middle.toInt()).let { if (it == INVALID_POSITION) (if (middle < getChildAt(0).top) 0 else rows.size + first) else it } - first
        val now = rows.indexOf(held)
        val others = rows - held
        val can = (outline.places(held) + outline.after(held)).map { place -> others.indexOfFirst { it >= place }.let { if (it < 0) others.size else it } }
        val next = can.minBy { kotlin.math.abs(it - over) }
        if (next != now) {
            rows = others.toMutableList().apply { add(next, held) }
            list.notifyDataSetChanged()
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        }
        val edge = dp(56f)
        if (finger < edge) scrollListBy(-dp(8f)) else if (finger > height - edge) scrollListBy(dp(8f))
        invalidate()
    }

    private val pull = object : Runnable { override fun run() { if (held >= 0) { drag(); postOnAnimation(this) } } }

    private fun drop(done: Boolean) {
        removeCallbacks(pull)
        val part = held
        val place = rows.getOrElse(rows.indexOf(part) + 1) { outline.parts.size }
        held = -1
        picture = null
        rows = outline.parts.indices.toList()
        list.notifyDataSetChanged()
        if (done && place in outline.places(part)) move(part, place)
    }

    @SuppressLint("ClickableViewAccessibility")      // a screen reader has Move up and Move down
    override fun onTouchEvent(e: MotionEvent): Boolean {
        finger = e.y
        if (held < 0) return super.onTouchEvent(e)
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
        override fun getCount() = rows.size + first
        override fun getItem(at: Int) = at
        override fun getItemId(at: Int) = if (at < first) -1L else rows[at - first].toLong()
        override fun hasStableIds() = true
        override fun getView(at: Int, old: View?, parent: ViewGroup?): View {
            val row = old as? LinearLayout ?: LinearLayout(context).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(TextView(context).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(Look.label(TextView(context), 14f, Look.faint(context)).apply { setPadding(dp(16f), 0, 0, 0) })
                minimumHeight = dp(52f)
            }
            val part = if (at < first) null else outline.parts[rows[at - first]]
            val deep = if (part == null) 0 else part.level - outline.parts.drop(if (outline.titled) 1 else 0).minOf { it.level }
            val (words, count) = row.getChildAt(0) as TextView to row.getChildAt(1) as TextView
            Look.label(words, if (part != null && deep <= 0) 21f else 17f, if (part == null) Look.faint(context) else Look.ink(context))
            words.setTypeface(words.typeface, if (part == null) Typeface.NORMAL else Typeface.BOLD)
            words.text = part?.title?.ifEmpty { "No name" } ?: outline.loose!!.first
            val many = part?.count ?: outline.loose!!.second
            count.text = if (many == 0) "" else "$many"
            row.setPadding(dp(24f) + dp(16f) * maxOf(0, deep), 0, dp(24f), 0)
            row.visibility = if (part != null && rows[at - first] == held) INVISIBLE else VISIBLE
            row.accessibilityDelegate = if (part == null) null else Steps(rows[at - first])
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
            move(part, place)
            return true
        }
    }
}

/** Two fingers drawn together over what is in it, or apart. One finger is not its business. */
@SuppressLint("ViewConstructor")
class Pinch(c: Context, private val pinched: (together: Boolean) -> Unit) : FrameLayout(c) {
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

    override fun dispatchTouchEvent(e: MotionEvent): Boolean { two.onTouchEvent(e); return super.dispatchTouchEvent(e) }
    override fun onInterceptTouchEvent(e: MotionEvent) = e.pointerCount > 1
    @SuppressLint("ClickableViewAccessibility")      // the headings have a button too
    override fun onTouchEvent(e: MotionEvent) = true
}
