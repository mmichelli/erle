package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.widget.ScrollView
import android.widget.TextView
import no.michelli.erle.Marked.Dot
import kotlin.math.abs
import kotlin.math.hypot

/**
 * What is drawn on the page, over its words. With the pencil [on] a finger draws and two scroll.
 * A stylus always draws, and what it only touches or holds is the page's own business.
 */
@SuppressLint("ViewConstructor")
class Ink(c: Context, private val paper: TextView, private val scroll: ScrollView) : View(c) {
    private enum class Mode { DRAW, WAIT, PAGE, SCROLL, NONE }

    /** The pencil is on. What was drawn is pale without it. */
    var on = false
        set(to) { field = to; if (!to) line = null; invalidate() }

    var strokes: List<Stroke> = emptyList()
        set(to) { if (to != field) { field = to; invalidate() } }

    /** A stylus draws here, so a finger only scrolls, until the pencil is pressed again. */
    var stylus = false

    /** A stylus begins to draw, and the pencil may be off. */
    var begins: () -> Unit = {}

    /** There is one stroke more. */
    var drawn: () -> Unit = {}

    private val dp = resources.displayMetrics.density
    private val slop = ViewConfiguration.get(c).scaledTouchSlop
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND; strokeWidth = 2.5f * dp }
    private val path = Path()

    /** Of the paper it was made for, which stays as it is when the phone goes dark. */
    private val dark = Look.ink(c)
    private val pale = Look.faint(c) and 0x00FFFFFF or (0x80 shl 24)

    /** The stroke that is being drawn, in pixels of this view. */
    private var line: ArrayList<Dot>? = null
    private var mode = Mode.NONE
    private var finger = 0
    private var kept = ArrayList<MotionEvent>()
    private var last = 0f
    private var speed: VelocityTracker? = null
    private val hold = Runnable { if (mode == Mode.WAIT) pass() }

    init { importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO }

    private fun top(at: Int) = paper.layout?.let { paper.totalPaddingTop + it.getLineTop(it.getLineForOffset(at.coerceIn(0, it.text.length))) } ?: 0

    override fun onDraw(canvas: Canvas) {
        pen.color = if (on) dark else pale
        for (stroke in strokes) top(stroke.at).let { top -> draw(canvas, stroke.dots.map { Dot(it.x * dp, it.y * dp + top) }) }
        line?.let { draw(canvas, it) }
    }

    private fun draw(canvas: Canvas, dots: List<Dot>) {
        path.rewind()
        path.moveTo(dots[0].x, dots[0].y)
        for ((a, b) in dots.zipWithNext()) path.quadTo(a.x, a.y, (a.x + b.x) / 2, (a.y + b.y) / 2)
        path.lineTo(dots.last().x, dots.last().y)
        canvas.drawPath(path, pen)
    }

    /** What the strokes are about in [text], which is on the page. */
    fun marks(text: String): List<Mark> {
        val placed = strokes.map { one -> top(one.at).let { top -> one.dots.map { Dot(it.x, it.y + top / dp) } } }
        if (placed.isEmpty()) return emptyList()
        val dots = placed.flatten()
        return Marked.of(text, placed, paper.words(text, dots.minOf { it.y } * dp, dots.maxOf { it.y } * dp))
    }

    /** A line under these words, as if it was drawn. */
    fun under(from: Int, to: Int) {
        val lines = ArrayList<Stroke>()
        (paper as? Paper)?.lines(from, to) { left, right, _, base ->
            val at = paper.layout.getLineStart(paper.layout.getLineForVertical(base.toInt() - paper.totalPaddingTop))
            lines += Stroke(at, (0..8).map { Dot((left + (right - left) * it / 8) / dp, (base + 5 * dp - top(at)) / dp) })
        }
        strokes = strokes + lines
    }

    private fun end() {
        val dots = line ?: return
        line = null
        invalidate()
        if (hypot(dots.maxOf { it.x } - dots.minOf { it.x }, dots.maxOf { it.y } - dots.minOf { it.y }) < 8 * dp) return
        val layout = paper.layout ?: return
        val at = layout.getLineStart(layout.getLineForVertical((dots.minOf { it.y }).toInt() - paper.totalPaddingTop))
        val top = top(at)
        strokes = strokes + Stroke(at, dots.map { Dot(it.x / dp, (it.y - top) / dp) })
        drawn()
    }

    // ── fingers and the stylus ──────────────────────────────────────────────

    private fun MotionEvent.pen(i: Int) = getToolType(i) == MotionEvent.TOOL_TYPE_STYLUS
    private fun MotionEvent.high() = (0 until pointerCount).map { getRawY(it) }.average().toFloat()

    private fun begin(e: MotionEvent, i: Int) { mode = Mode.DRAW; finger = e.getPointerId(i); line = arrayListOf(Dot(e.getX(i), e.getY(i))) }

    /** It was a touch and no stroke: the page gets it, from its beginning. */
    private fun pass() {
        removeCallbacks(hold)
        mode = Mode.PAGE
        parent.requestDisallowInterceptTouchEvent(false)
        kept.forEach { paper.dispatchTouchEvent(it); it.recycle() }
        kept.clear()
    }

    private fun scrolls(e: MotionEvent) {
        line = null
        invalidate()
        mode = Mode.SCROLL
        last = e.high()
        speed = speed ?: VelocityTracker.obtain()
    }

    @SuppressLint("ClickableViewAccessibility")      // selecting words and "Ask" does the same without drawing
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val i = e.actionIndex
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (!on && !e.pen(0)) return false
                parent.requestDisallowInterceptTouchEvent(true)
                when {
                    e.pen(0) && !on -> { mode = Mode.WAIT; kept += MotionEvent.obtain(e); postDelayed(hold, ViewConfiguration.getLongPressTimeout().toLong()) }
                    !e.pen(0) && stylus -> scrolls(e)
                    else -> { if (e.pen(0)) stylus = true; begin(e, 0) }
                }
            }
            MotionEvent.ACTION_POINTER_DOWN -> when {
                mode == Mode.PAGE -> paper.dispatchTouchEvent(e)
                e.pen(i) -> { stylus = true; begin(e, i) }                                  // the hand was there first
                mode == Mode.DRAW && !e.pen(maxOf(0, e.findPointerIndex(finger))) -> scrolls(e)
                mode == Mode.SCROLL -> last = e.high()
            }
            MotionEvent.ACTION_MOVE -> move(e)
            MotionEvent.ACTION_POINTER_UP -> when (mode) {
                Mode.PAGE -> paper.dispatchTouchEvent(e)
                Mode.DRAW -> if (e.getPointerId(i) == finger) { end(); mode = Mode.NONE }
                Mode.SCROLL -> last = (0 until e.pointerCount).filter { it != i }.map { e.getRawY(it) }.average().toFloat()
                else -> {}
            }
            MotionEvent.ACTION_UP -> {
                if (mode == Mode.WAIT) pass()
                when (mode) {
                    Mode.PAGE -> paper.dispatchTouchEvent(e)
                    Mode.DRAW -> end()
                    Mode.SCROLL -> speed?.let { it.computeCurrentVelocity(1000); scroll.fling(-it.yVelocity.toInt()) }
                    else -> {}
                }
                over()
            }
            MotionEvent.ACTION_CANCEL -> { if (mode == Mode.PAGE) paper.dispatchTouchEvent(e); line = null; invalidate(); over() }
        }
        return true
    }

    private fun move(e: MotionEvent) {
        when (mode) {
            Mode.PAGE -> paper.dispatchTouchEvent(e)
            Mode.WAIT -> {
                val from = kept[0]
                kept += MotionEvent.obtain(e)
                if (hypot(e.x - from.x, e.y - from.y) < slop) return
                removeCallbacks(hold)
                stylus = true
                begins()
                begin(from, 0)
                kept.forEach { it.recycle() }
                kept.clear()
                add(e, 0)
            }
            Mode.DRAW -> e.findPointerIndex(finger).let { if (it >= 0) add(e, it) }
            Mode.SCROLL -> {
                val now = e.high()
                speed?.addMovement(MotionEvent.obtain(e).apply { setLocation(e.rawX, e.rawY) })
                scroll.scrollBy(0, (last - now).toInt())
                last = now
            }
            Mode.NONE -> {}
        }
    }

    private fun add(e: MotionEvent, i: Int) {
        val dots = line ?: return
        fun dot(x: Float, y: Float) { if (abs(dots.last().x - x) + abs(dots.last().y - y) > dp) dots += Dot(x, y) }
        for (h in 0 until e.historySize) dot(e.getHistoricalX(i, h), e.getHistoricalY(i, h))
        dot(e.getX(i), e.getY(i))
        invalidate()
    }

    private fun over() {
        mode = Mode.NONE
        removeCallbacks(hold)
        kept.forEach { it.recycle() }
        kept.clear()
        speed?.recycle()
        speed = null
    }
}

/** The words with their places on the page, in dp, from the line at [top] to the paragraph after [bottom]. */
fun TextView.words(text: String, top: Float, bottom: Float): List<Marked.Word> {
    val lines = layout ?: return emptyList()
    val dp = resources.displayMetrics.density
    val from = lines.getLineStart(maxOf(0, lines.getLineForVertical(top.toInt() - totalPaddingTop) - 2))
    val last = lines.getLineEnd(minOf(lines.lineCount - 1, lines.getLineForVertical(bottom.toInt() - totalPaddingTop) + 1))
    val next = text.indexOf("\n\n", last).let { if (it < 0) text.length else it + 2 }
    val end = text.indexOf('\n', next).let { if (it < 0) text.length else it }
    return Regex("\\S+").findAll(text.substring(from, end)).map { word ->
        val (start, over) = from + word.range.first to from + word.range.last + 1
        val line = lines.getLineForOffset(start)
        val base = totalPaddingTop + lines.getLineBaseline(line)
        val right = if (over < lines.getLineEnd(line)) lines.getPrimaryHorizontal(over) else lines.getLineRight(line)
        Marked.Word(start, over, (totalPaddingLeft + lines.getPrimaryHorizontal(start)) / dp, (base + lines.getLineAscent(line)) / dp, (totalPaddingLeft + right) / dp, (base + paint.fontMetrics.descent) / dp)
    }.toList()
}
