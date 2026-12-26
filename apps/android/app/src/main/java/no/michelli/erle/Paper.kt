package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.text.Editable
import android.text.InputType
import android.text.Spanned
import android.text.TextWatcher
import android.text.style.*
import androidx.appcompat.widget.AppCompatEditText

/**
 * The page: the note, character for character, shown as what it says. The signs of Markdown show
 * on the line the cursor is on and nowhere else.
 */
class Paper(c: Context) : AppCompatEditText(c) {
    /** Everything this puts on the text, so that it can be told from what the keyboard puts there. */
    private interface Ours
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

    private var dressing = false
    private var rows: List<Marks.Row> = emptyList()
    private var lit = -1

    init {
        background = null
        gravity = android.view.Gravity.TOP
        typeface = Look.hand(c)
        textSize = 17f
        setTextColor(Look.ink(c))
        setLineSpacing(0f, 1.3f)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
        addTextChangedListener(object : TextWatcher {
            private var start = 0
            private var gone = ""
            private var come = 0
            override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) { this.start = start; gone = s.substring(start, start + count); come = after }
            override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable) {
                if (dressing) return
                breaks(s, start, gone, come)
                dress()
            }
        })
    }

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
    }

    override fun onFocusChanged(focused: Boolean, direction: Int, previous: android.graphics.Rect?) {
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
        for (row in changed) dress(s, next[row], row == now)
        dressing = false
    }

    private fun dress(s: Editable, row: Marks.Row, lit: Boolean) {
        val whole = minOf(row.end + 1, s.length)
        for (span in s.getSpans(row.start, whole, Ours::class.java)) if (s.getSpanStart(span) >= row.start && s.getSpanEnd(span) <= whole) s.removeSpan(span)
        fun put(span: Any, from: Int, to: Int) { if (from < to) s.setSpan(span, from, to, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) }
        fun dp(n: Float) = Look.dp(context, n)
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

    private fun sp(n: Float) = android.util.TypedValue.applyDimension(android.util.TypedValue.COMPLEX_UNIT_SP, n, resources.displayMetrics).toInt()

    /** The lines that are not on the laptop, in lighter ink. */
    fun lighter(lines: List<IntRange>) {
        val s = text ?: return
        val there = s.getSpans(0, s.length, Light::class.java)
        if (there.map { s.getSpanStart(it) until s.getSpanEnd(it) } == lines) return
        there.forEach { s.removeSpan(it) }
        for (line in lines) s.setSpan(Light(Look.faint(context)), line.first, line.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }
}
