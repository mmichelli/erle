package no.michelli.erle

/** Places in a text, and what stands around one of them. */
object Places {
    private const val BEFORE = 36
    private const val LONG = 110

    /** Some words of a text with a place in them: [words], and where in those it is. */
    data class Around(val words: String, val from: Int, val to: Int)

    /** The sentence that [start] to [end] of [text] is in, or what of it stands near, on one line. */
    fun around(text: String, start: Int, end: Int): Around {
        val line = text.lastIndexOf('\n', start - 1) + 1
        val ends = text.indexOf('\n', end).let { if (it < 0) text.length else it }
        var from = (start - 1 downTo line + 1).firstOrNull { text[it] == ' ' && text[it - 1] in ".!?" }?.plus(1) ?: line
        var to = (end until ends).firstOrNull { text[it] == ' ' && text[it - 1] in ".!?" } ?: ends
        // The sign of an item or a heading is not a word.
        if (from == line) from = minOf(start, line + (Marks.rows(text.substring(line, ends)).firstOrNull()?.sign ?: 0))
        val cut = start - from > BEFORE
        if (cut) from = text.indexOf(' ', start - BEFORE).let { if (it in 0 until start) it + 1 else start }
        val more = to - from > LONG && end < to
        if (more) to = text.lastIndexOf(' ', from + LONG).let { if (it > end) it else end }
        val head = if (cut) "…" else ""
        val words = head + text.substring(from, to).replace('\n', ' ') + if (more) "…" else ""
        return Around(words, head.length + start - from, head.length + end - from)
    }
}
