package no.michelli.erle

/** Places in a text, and what stands around one of them. */
object Places {
    private const val BEFORE = 36
    private const val LONG = 110

    /** Where [what] stands in [text], with the [caps] it has or any, as a [whole] word or anywhere. */
    fun of(text: String, what: String, caps: Boolean, whole: Boolean): List<IntRange> {
        if (what.isEmpty()) return emptyList()
        fun letter(i: Int) = i in text.indices && text[i].isLetterOrDigit()
        val out = mutableListOf<IntRange>()
        var at = text.indexOf(what, 0, !caps)
        while (at >= 0) {
            val end = at + what.length
            val in_ = whole && (letter(at - 1) && letter(at) || letter(end - 1) && letter(end))
            if (!in_) out += at until end
            at = text.indexOf(what, if (in_) at + 1 else end, !caps)
        }
        return out
    }

    /** The words at all of [places] with [instead] put there, where they stand when all of it is done. */
    fun replaced(text: String, places: List<IntRange>, instead: String): Pair<String, List<Put>> {
        val out = StringBuilder()
        var from = 0
        val puts = places.map { at ->
            out.append(text, from, at.first)
            from = at.last + 1
            Put(out.length, text.substring(at.first, from), instead, slipped = false).also { out.append(instead) }
        }
        return out.append(text, from, text.length).toString() to puts
    }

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
