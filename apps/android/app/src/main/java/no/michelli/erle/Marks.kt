package no.michelli.erle

/**
 * What each line of a note is, and which of its characters are signs and not words. The page
 * holds the note character for character; this only says how it looks.
 */
object Marks {
    enum class Line { TEXT, HEADING, ITEM, QUOTE, CODE, GAP }
    enum class Look { SIGN, BULLET, BOLD, ITALIC, STRUCK, CODE, LINK }

    /** Part of a line, counted from its start. */
    data class Bit(val start: Int, val end: Int, val look: Look)
    data class Row(val start: Int, val text: String, val line: Line, val level: Int, val sign: Int, val bits: List<Bit>) {
        val end get() = start + text.length
    }

    private val HEADING = Regex("^(#{1,6}) +")
    private val ITEM = Regex("^(\\s*)([-*+]|\\d+[.)]) +(\\[[ xX]] +)?")
    private val QUOTE = Regex("^> ?")
    private val PAIRS = listOf(
        Regex("`([^`]+)`") to Look.CODE,
        Regex("\\*\\*(?=\\S)(.+?)(?<=\\S)\\*\\*") to Look.BOLD,
        Regex("__(?=\\S)(.+?)(?<=\\S)__") to Look.BOLD,
        Regex("~~(?=\\S)(.+?)(?<=\\S)~~") to Look.STRUCK,
        Regex("(?<![*\\w])\\*(?=[^\\s*])([^*]+?)(?<=[^\\s*])\\*(?![*\\w])") to Look.ITALIC,
        Regex("(?<![_\\w])_(?=[^\\s_])([^_]+?)(?<=[^\\s_])_(?![_\\w])") to Look.ITALIC,
        Regex("\\[\\[(?:[^\\]|]*\\|)?([^\\]|]+)]]") to Look.LINK,
        Regex("(?<!!)\\[([^\\]]+)]\\([^)\\s]*\\)") to Look.LINK,
    )

    fun rows(text: String): List<Row> {
        val out = mutableListOf<Row>()
        var at = 0
        var code = false
        for (line in text.split('\n')) {
            val fence = line.trimStart().startsWith("```")
            out += if (code || fence) Row(at, line, Line.CODE, 0, 0, emptyList()) else row(at, line)
            if (fence) code = !code
            at += line.length + 1
        }
        return out
    }

    private fun row(at: Int, line: String): Row {
        if (line.isBlank()) return Row(at, line, Line.GAP, 0, 0, emptyList())
        HEADING.find(line)?.let { m ->
            return Row(at, line, Line.HEADING, minOf(m.groupValues[1].length, 3), m.value.length,
                       listOf(Bit(0, m.value.length, Look.SIGN)) + within(line, m.value.length))
        }
        ITEM.find(line)?.let { m ->
            val dash = m.groupValues[1].length
            val bullet = if (m.groupValues[2].length == 1) listOf(Bit(dash, dash + 1, Look.BULLET)) else emptyList()
            return Row(at, line, Line.ITEM, dash / 2, m.value.length, bullet + within(line, m.value.length))
        }
        QUOTE.find(line)?.let { m ->
            return Row(at, line, Line.QUOTE, 0, m.value.length, listOf(Bit(0, m.value.length, Look.SIGN)) + within(line, m.value.length))
        }
        return Row(at, line, Line.TEXT, 0, 0, within(line, 0))
    }

    private fun within(line: String, from: Int): List<Bit> {
        val out = mutableListOf<Bit>()
        val code = PAIRS[0].first.findAll(line, from).map { it.range }.toList()
        for ((pattern, look) in PAIRS) for (m in pattern.findAll(line, from)) {
            if (look != Look.CODE && code.any { m.range.first in it }) continue
            val words = m.groups[1]!!.range
            out += Bit(m.range.first, words.first, Look.SIGN)
            out += Bit(words.first, words.last + 1, look)
            out += Bit(words.last + 1, m.range.last + 1, Look.SIGN)
        }
        return out
    }

    /**
     * Enter was pressed and one line break stands at [at]. What should stand there instead, from
     * and until counted in [text], or null if a line break is right: in code.
     */
    fun enter(text: String, at: Int): Triple<Int, Int, String>? {
        val row = rows(text.substring(0, at)).last()
        return when (row.line) {
            Line.CODE, Line.GAP -> null
            Line.ITEM, Line.QUOTE -> when {
                row.text.length <= row.sign -> Triple(row.start, at + 1, if (row.start == 0 || text.startsWith("\n\n", row.start - 2)) "" else "\n") // an empty item ends the list
                else -> Triple(at, at + 1, "\n" + next(row.text.substring(0, row.sign)))
            }
            else -> Triple(at, at + 1, "\n\n")
        }
    }

    /** The sign of the item after this one. */
    private fun next(sign: String): String {
        val number = Regex("\\d+").find(sign) ?: return sign.replace(Regex("\\[[xX]]"), "[ ]")
        return sign.replaceRange(number.range, (number.value.toLong() + 1).toString())
    }

    /** One line break was taken away at [at]. If it was one of the two between paragraphs, so is the other. */
    fun joined(text: String, at: Int): Boolean =
        at > 0 && text[at - 1] == '\n' && at < text.length && text[at] != '\n' && !(at > 1 && text[at - 2] == '\n')

    /** The paragraph [at] is in, or the last one before it. What is said goes after it. */
    fun near(text: String, at: Int): String =
        rows(text).lastOrNull { it.start <= at && it.line != Line.GAP }?.text ?: ""
}
