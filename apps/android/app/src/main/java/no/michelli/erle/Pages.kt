package no.michelli.erle

import android.text.Editable
import android.text.SpanWatcher
import android.text.Spannable
import android.text.SpannableStringBuilder
import android.text.TextWatcher

/** What [Paper] puts on the text to show it as what it says. */
interface Dress

/**
 * The text of a page, however long.
 *
 * Android lays a text out again around every piece of dressing that moves, and a key typed at
 * the top of a long page moves all that is below it, one piece at a time. A piece that only
 * moved looks as it did, so the layout is not told. emoji2 does the same for its emoji.
 */
class Pages(text: CharSequence) : SpannableStringBuilder(text) {
    private var quiet = false

    /** Dress many lines, and have the page laid out once for all of them. */
    fun atOnce(dress: () -> Unit) {
        quiet = true
        try { dress() } finally { quiet = false }
        for (layout in super.getSpans(0, length, Layout::class.java)) layout.onTextChanged(this, 0, length, length)
    }

    /** Stands between the text and the watcher that lays it out. */
    private inner class Layout(val real: Any) : TextWatcher, SpanWatcher {
        override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) = (real as TextWatcher).beforeTextChanged(s, start, count, after)
        override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) = (real as TextWatcher).onTextChanged(s, start, before, count)
        override fun afterTextChanged(s: Editable) = (real as TextWatcher).afterTextChanged(s)
        override fun onSpanAdded(s: Spannable, what: Any, start: Int, end: Int) { if (!skip(what)) (real as SpanWatcher).onSpanAdded(s, what, start, end) }
        override fun onSpanRemoved(s: Spannable, what: Any, start: Int, end: Int) { if (!skip(what)) (real as SpanWatcher).onSpanRemoved(s, what, start, end) }
        override fun onSpanChanged(s: Spannable, what: Any, start: Int, end: Int, nowStart: Int, nowEnd: Int) {
            if (what is Dress && (quiet || end - start == nowEnd - nowStart)) return
            (real as SpanWatcher).onSpanChanged(s, what, start, end, nowStart, nowEnd)
        }

        private fun skip(what: Any) = quiet && what is Dress
    }

    // Whoever put the watcher there asks for it by itself, and finds it.

    private fun lays(kind: Class<*>?) = kind?.name == "android.text.DynamicLayout\$ChangeWatcher"
    private fun placed(what: Any?): Any? =
        if (what != null && lays(what.javaClass)) super.getSpans(0, length, Layout::class.java).firstOrNull { it.real === what } ?: what else what

    override fun setSpan(what: Any, start: Int, end: Int, flags: Int) {
        val on = placed(what)!!
        super.setSpan(if (on === what && lays(what.javaClass)) Layout(what) else on, start, end, flags)
    }

    override fun removeSpan(what: Any?) = super.removeSpan(placed(what))
    override fun getSpanStart(what: Any?) = super.getSpanStart(placed(what))
    override fun getSpanEnd(what: Any?) = super.getSpanEnd(placed(what))
    override fun getSpanFlags(what: Any?) = super.getSpanFlags(placed(what))

    @Suppress("UNCHECKED_CAST")
    override fun <T : Any?> getSpans(start: Int, end: Int, kind: Class<T>?): Array<T> {
        if (!lays(kind)) return super.getSpans(start, end, kind)
        val real = super.getSpans(start, end, Layout::class.java).map { it.real }
        val out = java.lang.reflect.Array.newInstance(kind!!, real.size) as Array<T>
        real.forEachIndexed { at, one -> java.lang.reflect.Array.set(out, at, one) }
        return out
    }

    override fun nextSpanTransition(start: Int, limit: Int, kind: Class<*>?) =
        super.nextSpanTransition(start, limit, if (lays(kind)) Layout::class.java else kind)
}
