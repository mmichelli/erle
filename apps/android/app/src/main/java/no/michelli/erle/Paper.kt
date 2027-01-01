package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.text.Editable
import android.text.InputType
import android.text.Spanned
import android.text.TextWatcher
import android.text.style.BackgroundColorSpan
import android.text.style.*
import android.view.ActionMode
import android.view.Menu
import android.view.MenuItem
import android.view.MotionEvent
import android.view.ViewConfiguration
import androidx.appcompat.widget.AppCompatEditText
import kotlin.math.abs

/**
 * The page: the note, character for character, shown as what it says. The signs of Markdown show
 * on the line the cursor is on and nowhere else.
 */
class Paper(c: Context) : AppCompatEditText(c) {
    /** Everything this puts on the text, so that it can be told from what the keyboard puts there. */
    private interface Ours : Dress
    private class Big(size: Int) : AbsoluteSizeSpan(size), Ours
    private class Face(style: Int) : StyleSpan(style), Ours
    private class Struck : StrikethroughSpan(), Ours
    private class Mono : TypefaceSpan("monospace"), Ours
    private class Ink(colour: Int) : ForegroundColorSpan(colour), Ours
    private class Light(colour: Int) : ForegroundColorSpan(colour)
    private class Under : UnderlineSpan(), Ours
    private class In(first: Int, rest: Int) : LeadingMarginSpan.Standard(first, rest), Ours

    /** A sign that is not shown takes no room. */
    private class Hidden : ReplacementSpan(), Ours {
        override fun getSize(p: Paint, t: CharSequence?, s: Int, e: Int, m: Paint.FontMetricsInt?): Int { m?.let { p.getFontMetricsInt(it) }; return 0 }
        override fun draw(c: Canvas, t: CharSequence?, s: Int, e: Int, x: Float, top: Int, y: Int, bottom: Int, p: Paint) {}
    }

    /** The dash of an item, drawn as a round bullet as wide as the dash. */
    private class Bullet : ReplacementSpan(), Ours {
        override fun getSize(p: Paint, t: CharSequence?, s: Int, e: Int, m: Paint.FontMetricsInt?): Int { m?.let { p.getFontMetricsInt(it) }; return p.measureText("–").toInt() }
        override fun draw(c: Canvas, t: CharSequence?, s: Int, e: Int, x: Float, top: Int, y: Int, bottom: Int, p: Paint) {
            c.drawCircle(x + p.measureText("–") / 2, y - p.textSize * .3f, p.textSize * .16f, p)
        }
    }

    private val MANY = 20
    private var dressing = false
    private var rows: List<Marks.Row> = emptyList()
    private var lit = -1

    /** Something is to be asked about the words that are selected. */
    var asked: (IntRange) -> Unit = {}

    /** Told when the cursor has moved. */
    var moved: () -> Unit = {}

    init {
        setEditableFactory(object : Editable.Factory() { override fun newEditable(source: CharSequence) = Pages(source) })
        background = null
        gravity = android.view.Gravity.TOP
        typeface = Look.hand(c)
        textSize = 17f
        setTextColor(Look.ink(c))
        setLineSpacing(0f, 1.3f)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
        customSelectionActionModeCallback = object : ActionMode.Callback {
            override fun onCreateActionMode(mode: ActionMode, menu: Menu): Boolean { menu.add(Menu.NONE, R.id.suggest, 0, "Ask"); return true }
            override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = false
            override fun onDestroyActionMode(mode: ActionMode) {}
            override fun onActionItemClicked(mode: ActionMode, item: MenuItem): Boolean {
                if (item.itemId != R.id.suggest) return false
                asked(selectionStart until selectionEnd)
                mode.finish()
                return true
            }
        }
        addTextChangedListener(object : TextWatcher {
            private var start = 0
            private var gone = ""
            private var come = 0
            override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) { this.start = start; gone = s.substring(start, start + count); come = after }
            override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable) {
                if (dressing) return
                sought(null)
                breaks(s, start, gone, come)
                dress()
            }
        })
    }

    /** Android marks words in red and opens a menu of its own over the page. One of us is enough. */
    override fun isSuggestionsEnabled() = false

    /** Enter and its opposite, in a text where a paragraph ends with two line breaks. */
    private fun breaks(s: Editable, start: Int, gone: String, come: Int) {
        if (!hasFocus() || selectionStart != start + come) return
        val text = s.toString()
        dressing = true
        try {
            if (come == gone.length + 1 && text[start + come - 1] == '\n' && text.startsWith(gone, start)) {
                Marks.enter(text, start + come - 1)?.let { (from, to, put) -> s.replace(from, to, put); setSelection(from + put.length) }
            } else if (gone == "\n" && come == 0 && Marks.joined(text, start)) {
                s.delete(start - 1, start)
            }
        } finally { dressing = false }
    }

    override fun onSelectionChanged(start: Int, end: Int) {
        super.onSelectionChanged(start, end)
        @Suppress("SENSELESS_COMPARISON") if (rows == null) return      // called while it is being made
        if (!dressing && at() != lit) dress()
        if (!dressing) moved()
    }

    override fun onFocusChanged(focused: Boolean, direction: Int, previous: Rect?) {
        super.onFocusChanged(focused, direction, previous)
        dress()
    }

    /** The line the cursor is on, or none when nobody is writing. */
    private fun at() = if (!hasFocus()) -1 else rows.indexOfLast { it.start <= selectionStart }

    private fun dress() {
        val s = text ?: return
        val next = Marks.rows(s.toString())
        val old = rows
        rows = next
        val now = at()
        // Only the lines that are not as they were are dressed again.
        var head = 0
        while (head < minOf(old.size, next.size) && old[head].text == next[head].text && old[head].line == next[head].line) head++
        var tail = 0
        while (tail < minOf(old.size, next.size) - head && old[old.size - 1 - tail].text == next[next.size - 1 - tail].text && old[old.size - 1 - tail].line == next[next.size - 1 - tail].line) tail++
        val changed = (head until next.size - tail).toMutableSet()
        val moved = next.size - old.size
        for (row in listOf(if (lit >= old.size - tail) lit + moved else lit, now)) if (row in next.indices) changed += row
        lit = now
        dressing = true
        val all = { for (row in changed) dress(s, next[row], row == now) }
        if (changed.size > MANY && s is Pages) s.atOnce(all) else all()
        dressing = false
    }

    private fun dress(s: Editable, row: Marks.Row, lit: Boolean) {
        val whole = minOf(row.end + 1, s.length)
        for (span in s.getSpans(row.start, whole, Ours::class.java)) if (s.getSpanStart(span) >= row.start && s.getSpanEnd(span) <= whole) s.removeSpan(span)
        fun put(span: Any, from: Int, to: Int) { if (from < to) s.setSpan(span, from, to, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) }
        when (row.line) {
            Marks.Line.HEADING -> {
                put(Big(sp(floatArrayOf(28f, 21f, 17f)[row.level - 1])), row.start, row.end)
                put(Face(Typeface.BOLD), row.start, row.end)
            }
            Marks.Line.GAP -> put(Big(sp(7f)), row.start, whole)
            Marks.Line.CODE -> { put(Mono(), row.start, row.end); put(Big(sp(14f)), row.start, row.end) }
            Marks.Line.QUOTE -> put(In(dp(24f), dp(24f)), row.start, whole)
            Marks.Line.ITEM -> put(In(dp(16f) * row.level, dp(16f) * row.level + paint.measureText(row.text.substring(0, row.sign).trimStart()).toInt()), row.start, whole)
            Marks.Line.TEXT -> {}
        }
        for (bit in row.bits) {
            val (from, to) = row.start + bit.start to row.start + bit.end
            when (bit.look) {
                Marks.Look.SIGN -> put(if (lit) Ink(Look.faint(context)) else Hidden(), from, to)
                Marks.Look.BULLET -> if (!lit) put(Bullet(), from, to)
                Marks.Look.BOLD -> put(Face(Typeface.BOLD), from, to)
                Marks.Look.ITALIC -> put(Face(Typeface.ITALIC), from, to)
                Marks.Look.STRUCK -> put(Struck(), from, to)
                Marks.Look.CODE -> put(Mono(), from, to)
                Marks.Look.LINK -> put(Under(), from, to)
            }
        }
    }

    /** The heading that [place] is under, or nothing. */
    fun heading(place: Int) = rows.subList(0, rows.binarySearch { it.start.compareTo(place) }.let { if (it < 0) -it - 1 else it + 1 })
        .asReversed().firstOrNull { it.line == Marks.Line.HEADING }?.said ?: ""

    private var here: BackgroundColorSpan? = null

    /** Mark what was looked for. Typing takes the mark away. */
    fun sought(at: IntRange?) {
        here?.let { text?.removeSpan(it) }
        here = at?.let { BackgroundColorSpan(Look.rule(context)).also { mark -> text?.setSpan(mark, at.first, at.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) } }
    }

    /** A place on the page was pressed. Whoever takes it gets it instead of the cursor, and no keyboard comes. */
    var pressed: (Int) -> Boolean = { false }
    private val slop = ViewConfiguration.get(c).scaledTouchSlop
    private var downX = 0f
    private var downY = 0f

    @SuppressLint("ClickableViewAccessibility")      // the cursor and the number reach the same
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) { downX = e.x; downY = e.y }
        val tap = e.actionMasked == MotionEvent.ACTION_UP && e.eventTime - e.downTime < ViewConfiguration.getLongPressTimeout() &&
            abs(e.x - downX) < slop && abs(e.y - downY) < slop
        if (!tap || !pressed(place(e.x, e.y))) return super.onTouchEvent(e)
        val none = MotionEvent.obtain(e).apply { action = MotionEvent.ACTION_CANCEL }
        super.onTouchEvent(none)
        none.recycle()
        return true
    }

    /** The place in the words at [x], [y], or -1 beside them: somebody goes on writing there. */
    private fun place(x: Float, y: Float): Int {
        val at = getOffsetForPosition(x, y)
        val lines = layout ?: return -1
        val line = lines.getLineForOffset(at)
        val near = dp(12f)
        val (from, to) = totalPaddingLeft + lines.getLineLeft(line) - near to totalPaddingLeft + lines.getLineRight(line) + near
        return if (x in from..to && y <= totalPaddingTop + lines.getLineBottom(line) + near) at else -1
    }

    private fun sp(n: Float) = android.util.TypedValue.applyDimension(android.util.TypedValue.COMPLEX_UNIT_SP, n, resources.displayMetrics).toInt()

    private var finds: List<Find> = emptyList()
    private var offered: Find? = null
    private val pen = Paint()
    private val wave = Wave(c)
    private val seen = Rect()

    /** Words that may be wrong, and the one that is on offer. */
    fun mark(finds: List<Find>, offered: Find?) {
        if (finds == this.finds && offered == this.offered) return
        this.finds = finds
        this.offered = offered
        invalidate()
    }

    private var places: List<IntRange> = emptyList()
    private var place = -1

    /** What was looked for, all the [places] of it, and the one it is [at]. */
    fun places(places: List<IntRange>, at: Int) {
        if (places == this.places && at == place) return
        this.places = places
        place = at
        invalidate()
    }

    /** The part that is drawn: what is on the screen, and as much again above and below. */
    private val drawn = Rect()

    /** The page was scrolled. Draw again before the end of what is drawn comes into view. */
    fun scrolled() {
        if (!getLocalVisibleRect(seen)) return
        val spare = seen.height() / 2
        if (seen.top - spare < drawn.top && drawn.top > 0 || seen.bottom + spare > drawn.bottom && drawn.bottom < height) invalidate()
    }

    /** A page in a scroller is drawn whole unless it is told not to, and a book is long. */
    override fun onDraw(canvas: Canvas) {
        if (getLocalVisibleRect(seen)) drawn.set(0, maxOf(0, seen.top - seen.height()), width, minOf(height, seen.bottom + seen.height()))
        else drawn.set(0, 0, width, minOf(height, resources.displayMetrics.heightPixels))
        canvas.save()
        canvas.clipRect(drawn)
        // The words on offer have their ground under them, and every find its line.
        offered?.let { ground(canvas, it.start, it.end, Look.tint(context)) }
        near(places).forEach { ground(canvas, it.first, it.last + 1, if (it == places.getOrNull(place)) Look.tint(context) else Look.rule(context)) }
        super.onDraw(canvas)
        offered?.to?.let { place(canvas, it) }
        pen.color = Look.live(context)
        for (find in finds) lines(find.from, find.until) { from, to, _, base ->
            if (find.slip.asks) wave.draw(canvas, from, to, base + dp(6f), find.slip, find == offered)
            else canvas.drawRect(from, base + dp(4f), to, base + dp(6f), pen)
        }
        canvas.restore()
    }

    private fun dp(n: Float) = Look.dp(context, n)

    /** Those on the part that is drawn. A short word can stand in a thousand places. */
    private fun near(all: List<IntRange>): List<IntRange> {
        val lines = layout?.takeIf { all.isNotEmpty() } ?: return emptyList()
        val from = lines.getLineStart(lines.getLineForVertical(drawn.top - totalPaddingTop))
        val to = lines.getLineEnd(lines.getLineForVertical(drawn.bottom - totalPaddingTop))
        val first = all.binarySearch { it.last.compareTo(from) }.let { if (it < 0) -it - 1 else it }
        return all.subList(first, all.size).takeWhile { it.first < to }
    }

    private fun ground(canvas: Canvas, start: Int, end: Int, colour: Int) {
        pen.color = colour
        lines(start, end) { from, to, top, base -> canvas.drawRect(from, top, to, base + dp(4f), pen) }
    }

    /** Where a paragraph would go: a line between the two it would stand between. */
    private fun place(canvas: Canvas, at: Int) {
        val lines = layout ?: return
        val y = totalPaddingTop + if (at >= lines.text.trimEnd().length) lines.getLineBottom(lines.getLineForOffset(lines.text.trimEnd().length)) + dp(4f)
            else lines.getLineTop(lines.getLineForOffset(at)) - dp(4f)
        pen.color = Look.live(context)
        canvas.drawRect(totalPaddingLeft.toFloat(), y - dp(1f).toFloat(), (width - totalPaddingRight).toFloat(), y + dp(1f).toFloat(), pen)
    }

    /** Where the words from [start] to [end] are drawn: from, to, their top and the line they stand on, for each line. */
    fun lines(start: Int, end: Int, draw: (Float, Float, Float, Float) -> Unit) {
        val lines = layout ?: return
        if (end > lines.text.length) return
        val near = lines.getLineForVertical(drawn.top - totalPaddingTop)..lines.getLineForVertical(drawn.bottom - totalPaddingTop)
        for (line in lines.getLineForOffset(start)..lines.getLineForOffset(end)) {
            if (line !in near) continue
            val from = if (start > lines.getLineStart(line)) lines.getPrimaryHorizontal(start) else lines.getLineLeft(line)
            val to = if (end < lines.getLineEnd(line)) lines.getPrimaryHorizontal(end) else lines.getLineRight(line)
            val base = (totalPaddingTop + lines.getLineBaseline(line)).toFloat()
            if (to > from) draw(totalPaddingLeft + from, totalPaddingLeft + to, base + paint.fontMetrics.ascent, base)
        }
    }

    /** The lines that are not on the laptop, in lighter ink. */
    fun lighter(lines: List<IntRange>) {
        val s = text ?: return
        val there = s.getSpans(0, s.length, Light::class.java)
        if (there.map { s.getSpanStart(it) until s.getSpanEnd(it) } == lines) return
        there.forEach { s.removeSpan(it) }
        for (line in lines) s.setSpan(Light(Look.faint(context)), line.first, line.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }
}
