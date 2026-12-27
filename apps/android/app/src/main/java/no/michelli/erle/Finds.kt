package no.michelli.erle

import org.json.JSONObject

/** A word that may be wrong, as a place in a text, and what could stand there instead. An editor says [why]. */
data class Find(val start: Int, val end: Int, val was: String, val offers: List<String>, val why: String = "")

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
            out.getValue(lines[line]) += Find(start - starts[line], end - starts[line], whole.substring(start, end), offers)
        }
        return out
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
            Find(start, end, text.substring(start, end), offers, one.getString("why"))
        }.sortedBy { it.start }
    }

    /** Those of [finds] that are about running text: a heading is the writer's plan, and code and quotes are not theirs to polish. */
    fun prose(text: String, finds: List<Find>): List<Find> {
        val rows = Marks.rows(text).filter { it.line == Marks.Line.TEXT || it.line == Marks.Line.ITEM }
        return finds.filter { find -> rows.any { find.start >= it.start + it.sign && find.end <= it.end } }
    }

    /** Those of [finds] that still stand when [from] has become [to], where they stand now. */
    fun still(from: String, to: String, finds: List<Find>): List<Find> {
        val (start, end, put) = Sheet.change(from, to) ?: return finds
        val moved = put.length - (end - start)
        return finds.mapNotNull {
            when {
                it.end < start -> it
                it.start > end -> it.copy(start = it.start + moved, end = it.end + moved)
                else -> null
            }
        }
    }

    /** The one to offer: under the cursor, or else the last one before it on its line. */
    fun near(text: String, all: List<Find>, at: Int): Find? =
        all.firstOrNull { at in it.start..it.end } ?: all.lastOrNull { it.end < at && '\n' !in text.substring(it.end, at) }
}
