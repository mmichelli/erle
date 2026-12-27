package no.michelli.erle

import org.json.JSONObject

/**
 * A word that may be wrong, as a place in a text, and what could stand there instead. An editor
 * says [why]. One with a [to] is a paragraph that would go to stand before the letter there.
 */
data class Find(val start: Int, val end: Int, val was: String, val offers: List<String>, val why: String = "", val to: Int? = null,
                val slip: Slip = Slip.NONE, val sure: Boolean = false) {
    /** There is one answer to it, so it can be taken without choosing. */
    val plain get() = to != null || offers.size == 1
}

/** What kind of slip it is. An editor's suggestion is none. */
enum class Slip { NONE, SPELLING, GRAMMAR, MARKS }

/** A word that was put right, where it stands now: as it was written, or [right], unless it is [back]. */
data class Put(val start: Int, val mine: String, val right: String, val back: Boolean = false) {
    val now get() = if (back) mine else right
    val end get() = start + now.length
}

/** A text while it is put right: how it was [before], how it reads now, and the words that were changed. */
data class Fixed(val before: String, val text: String = before, val words: List<Put> = emptyList()) {
    /** With [offer] where [find] stands in the text as it reads now. */
    fun with(find: Find, offer: String) = Fixed(
        before, text.replaceRange(find.start, find.end, offer),
        (moved(find.end, offer.length - (find.end - find.start)) + Put(find.start, find.was, offer)).sortedBy { it.start })

    /** With one word the writer's own again, or right again. */
    fun turned(word: Put): Fixed {
        val now = word.copy(back = !word.back)
        return Fixed(before, text.replaceRange(word.start, word.end, now.now), moved(word.end, now.end - word.end).map { if (it == word) now else it })
    }

    private fun moved(from: Int, by: Int) = words.map { if (it.start >= from) it.copy(start = it.start + by) else it }
}

/** What the laptop finds in the words of a page. It is asked about each line once. */
object Finds {
    /** The lines of [text] to ask about: those with words in them. */
    fun lines(text: String): List<String> = Marks.rows(text).filter(::words).map { it.said }.distinct()

    private fun words(row: Marks.Row) = row.line != Marks.Line.CODE && row.line != Marks.Line.GAP && row.text.length > row.sign

    /** Several lines are asked about at once, as paragraphs. */
    fun asked(lines: List<String>) = lines.joinToString("\n\n")

    /** The answer about those lines, line by line. The laptop counts characters, and this counts as Kotlin does. */
    fun answer(lines: List<String>, answer: String): Map<String, List<Find>> {
        val whole = asked(lines)
        val found = JSONObject(answer).getJSONArray("found")
        val out = lines.associateWithTo(HashMap()) { mutableListOf<Find>() }
        val starts = lines.runningFold(0) { at, line -> at + line.length + 2 }
        for (i in 0 until found.length()) {
            val one = found.getJSONObject(i)
            val start = whole.offsetByCodePoints(0, one.getInt("start"))
            val end = whole.offsetByCodePoints(0, one.getInt("end"))
            val line = starts.indexOfLast { it <= start }
            if (end > starts[line] + lines[line].length) continue
            val offers = one.getJSONArray("offers").let { all -> (0 until all.length()).map { all.getString(it) } }.distinct()
            out.getValue(lines[line]) += Find(start - starts[line], end - starts[line], whole.substring(start, end), offers,
                one.optString("why"), slip = slip(one.optString("kind")), sure = one.optBoolean("sure"))
        }
        return out
    }

    private fun slip(kind: String) = when (kind) {
        "spelling", "yours" -> Slip.SPELLING
        "grammar" -> Slip.GRAMMAR
        "marks" -> Slip.MARKS
        else -> Slip.NONE
    }

    /** [text] with all of [finds] that can be taken unseen. From the last, so that no place moves. */
    fun fixed(text: String, finds: List<Find>): Fixed {
        var from = text.length + 1
        return finds.filter { it.sure && it.to == null && it.offers.isNotEmpty() }.sortedByDescending { it.start }
            .fold(Fixed(text)) { all, find -> if (find.end > from) all else { from = find.start; all.with(find, find.offers[0]) } }
    }

    /**
     * What to mark on the page. [known] is what was found in each line. Words in signs, code and
     * addresses are not prose; [kept] are the writer's; the word that ends at [typing] is not
     * finished; and a list may begin with a small letter.
     */
    fun on(text: String, known: Map<String, List<Find>>, kept: Set<String>, typing: Int = -1): List<Find> =
        Marks.rows(text).filter(::words).flatMap { row ->
            val signs = row.bits.filter { it.look == Marks.Look.SIGN || it.look == Marks.Look.CODE }
            known[row.said].orEmpty()
                .map { it.copy(start = it.start + row.sign, end = it.end + row.sign) }
                .filterNot { f -> f.was in kept || signs.any { f.start < it.end && it.start < f.end } }
                .filterNot { f -> row.line == Marks.Line.ITEM && f.start == row.sign && f.offers.any { it.equals(f.was, ignoreCase = true) } }
                .map { it.copy(start = it.start + row.start, end = it.end + row.start) }
                .filterNot { it.end == typing }
        }

    /** What the laptop's editor suggests about a whole text. */
    fun edits(text: String, answer: String): List<Find> {
        val all = JSONObject(answer).getJSONArray("suggestions")
        return (0 until all.length()).map { all.getJSONObject(it) }.map { one ->
            val start = text.offsetByCodePoints(0, one.getInt("start"))
            val end = text.offsetByCodePoints(0, one.getInt("end"))
            val offers = one.getJSONArray("offers").let { offers -> (0 until offers.length()).map { offers.getString(it) } }
            Find(start, end, text.substring(start, end), offers, one.getString("why"), if (one.isNull("to")) null else text.offsetByCodePoints(0, one.getInt("to")))
        }.sortedBy { it.start }
    }

    /** Those of [finds] that are about running text: a heading is the writer's plan, and code and quotes are not theirs to polish. */
    fun prose(text: String, finds: List<Find>): List<Find> {
        val rows = Marks.rows(text).filter { it.line == Marks.Line.TEXT || it.line == Marks.Line.ITEM }
        return finds.filter { find -> rows.any { find.start >= it.start + it.sign && find.end <= it.end } }
    }

    private fun begins(text: String, at: Int) = at == 0 || text[at - 1] == '\n'

    /** Whether [find] is about words of [text]. A paragraph that goes is whole, and goes to where a line begins, or last. */
    private fun stands(text: String, find: Find): Boolean {
        if (find.start < 0 || find.end - find.start != find.was.length || !text.startsWith(find.was, find.start)) return false
        val to = find.to ?: return true
        return find.start < find.end && begins(text, find.start) && (find.end == text.length || text[find.end] == '\n') &&
            to in 0..text.length && (begins(text, to) || to >= text.trimEnd('\n').length)
    }

    /** Those of [finds] that still stand when [from] has become [to], where they stand now. */
    fun still(from: String, to: String, finds: List<Find>): List<Find> {
        val (start, end, put) = Sheet.change(from, to) ?: return finds
        val moved = put.length - (end - start)
        fun now(at: Int) = if (at >= end) at + moved else at
        // What is written at the beginning of a paragraph is a part of it, unless it is one itself.
        fun place(at: Int) = if (at == start && !begins(to, now(at)) && now(at) < to.length) at else now(at)
        return finds.mapNotNull {
            val goes = it.to?.let(::place)
            when {
                it.to in start + 1 until end -> null
                it.end < start || it.start > end -> it.copy(start = now(it.start), end = now(it.end), to = goes)
                // A paragraph that would move can be written in meanwhile.
                it.to != null && start >= it.start && end <= it.end -> it.copy(end = it.end + moved, was = to.substring(it.start, it.end + moved), to = goes)
                else -> null
            }
        }.filter { stands(to, it) }
    }

    /** Those of [finds] about [from] that are still about something in [to], however much was written since. */
    fun carried(from: String, to: String, finds: List<Find>): List<Find> {
        val near = still(from, to, finds)
        if (near.size == finds.size) return near
        return finds.mapNotNull { find ->
            fun place(at: Int): Int? {
                val paragraph = Marked.paragraph(from, at)
                val words = from.substring(paragraph.first, paragraph.last + 1)
                val now = to.indexOf(words).takeIf { words.isNotEmpty() && it >= 0 && to.indexOf(words, it + 1) < 0 } ?: return null
                return now + at - paragraph.first
            }
            val start = place(find.start) ?: return@mapNotNull null
            if (!to.startsWith(find.was, start)) return@mapNotNull null
            val goes = find.to?.let { if (it >= from.trimEnd().length) to.length else place(it) ?: return@mapNotNull null }
            find.copy(start = start, end = start + find.was.length, to = goes)
        }.filter { stands(to, it) }
    }

    /**
     * The text when [find] is taken, with [offer] in its place or moved to where it goes, and
     * where the [others] stand then. If its words or that place are not there any more, the text stays as it is.
     */
    fun taken(text: String, find: Find, offer: String, others: List<Find>): Pair<String, List<Find>> {
        if (!stands(text, find)) return text to others.filter { it != find }
        if (find.to != null) return moved(text, find, others)
        // Words that are left out take a space with them, or their paragraph. The same as `without`
        // in crates/core/src/answer.rs.
        var (start, end) = find.start to find.end
        if (offer.isEmpty()) {
            val opens = start == 0 || text[start - 1] == '\n'
            val ends = end == text.length || text[end] == '\n'
            when {
                opens && ends -> {
                    val above = start - text.substring(0, start).trimEnd('\n').length
                    while (end < text.length && text[end] == '\n') end++
                    // The longer gap stays, or what comes after would be one paragraph with what stood above.
                    if (start > above && end < text.length && end - find.end > above) { start -= above; end = find.end }
                }
                opens || (!ends && text[start - 1] == ' ' && text[end] == ' ') -> while (end < text.length && text[end] == ' ') end++
                ends || text[end] in ".,;:!?" -> while (start > 0 && text[start - 1] == ' ') start--
            }
        }
        val now = text.replaceRange(start, end, offer)
        return now to still(text, now, others.filter { it != find && (it.to != null || it.end <= start || it.start >= end) })
    }

    private fun moved(text: String, find: Find, others: List<Find>): Pair<String, List<Find>> {
        val words = text.substring(find.start, find.end)
        var after = find.end
        while (after < text.length && text[after] == '\n') after++
        if (find.to!! in find.start..after) return text to others.filter { it != find }      // it is there
        val gap = text.substring(find.end, after)
        val last = after == text.length
        val rest = text.removeRange(find.start, after)
        val to = if (find.to >= after) find.to - (after - find.start) else find.to
        // The note ends as it did, whichever paragraph comes last.
        val before = rest.substring(0, to).trimEnd('\n')
        val behind = rest.substring(to).trimStart('\n')
        val end = if (last) gap else text.substring(text.trimEnd('\n').length)
        val lead = if (before.isEmpty()) "" else before + "\n\n"
        val now = lead + words + if (behind.isEmpty()) end else "\n\n" + behind.trimEnd('\n') + end
        fun place(at: Int) = when {
            at in find.start..find.end -> lead.length + at - find.start
            else -> {
                val left = if (at >= after) at - (after - find.start) else at
                if (left < to) left else left + (now.length - end.length) - rest.trimEnd('\n').length
            }
        }
        return now to others.filter { it != find }.map { other ->
            val start = place(other.start)
            other.copy(start = start, end = start + other.was.length, to = other.to?.let { minOf(place(it), now.length) })
        }.filter { stands(now, it) }
    }

    /** The one to offer: under the cursor, or else the last one before it on its line. */
    fun near(text: String, all: List<Find>, at: Int): Find? =
        all.firstOrNull { at in it.start..it.end } ?: all.lastOrNull { it.end < at && '\n' !in text.substring(it.end, at) }
}
