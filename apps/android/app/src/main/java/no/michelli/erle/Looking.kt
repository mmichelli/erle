package no.michelli.erle

import java.util.regex.Pattern
import java.util.regex.PatternSyntaxException

/**
 * What somebody looks for: words, in any order, or a regular expression between slashes. The
 * same as on the laptop (`crates/core/src/find.rs`), for names, and for when it is out of reach.
 */
class Looking private constructor(private val whole: Pattern, private val words: List<Pattern>) {
    companion object {
        private const val FLAGS = Pattern.CASE_INSENSITIVE or Pattern.UNICODE_CASE or Pattern.MULTILINE
        private const val BEFORE = 30
        private const val LONG = 120

        /** What is between the slashes, if it is written as a regular expression. */
        fun pattern(typed: String): String? = typed.trim().takeIf { it.length > 2 && it.startsWith('/') && it.endsWith('/') }?.drop(1)?.dropLast(1)

        /** Null if there is nothing to look for, or the expression is not finished. */
        fun of(typed: String): Looking? = try {
            val words = typed.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }.map(Pattern::quote)
            val pattern = pattern(typed)
            when {
                pattern != null -> Looking(Pattern.compile(pattern, FLAGS), emptyList())
                words.isEmpty() -> null
                else -> Looking(Pattern.compile(words.joinToString("\\s+"), FLAGS), words.map { Pattern.compile(it, FLAGS) })
            }
        } catch (e: PatternSyntaxException) { null }
    }

    /** How well a name answers: 0 is the name itself, and null is not at all. */
    fun name(name: String): Int? {
        // Most names answer nothing, and there are thousands: that is settled first. Not for an
        // expression, which can begin where the name does and not where its folder does.
        val found = whole.matcher(name).find()
        if (words.isNotEmpty() && !found && !every(name)) return null
        val leaf = Sheet.leaf(name)
        val at = places(whole, leaf).firstOrNull()?.first
        return when {
            whole.matcher(leaf).matches() || whole.matcher(name).matches() -> 0
            at == 0 -> 1
            at != null -> 2
            found || words.isNotEmpty() -> 3
            else -> null
        }
    }

    private fun every(text: String) = words.isNotEmpty() && words.all { it.matcher(text).find() }

    private fun places(what: Pattern, text: String): List<IntRange> {
        val at = what.matcher(text)
        return generateSequence { if (at.find()) at.start() until at.end() else null }.filter { !it.isEmpty() }.toList()
    }

    /** Where it stands in [text]: as it was typed, or else each of its words. */
    fun marks(text: String): List<IntRange> = places(whole, text).ifEmpty { words.flatMap { places(it, text) }.sortedBy { it.first } }

    /**
     * Where to open a document that was found with this [line] of it shown: at the words in that
     * line, or, when it was found by what it is about, at the line.
     */
    fun at(text: String, line: String): IntRange? {
        val shown = line.trimStart('…')
        val from = if (shown.isEmpty()) -1 else text.indexOf(shown)
        if (from < 0) return marks(text).firstOrNull()
        val there = from until from + shown.length
        return marks(text).firstOrNull { it.first in there } ?: there
    }

    /** The line of [text] it is in, cut to what is around it, or null if it is not there. */
    fun line(text: String): String? {
        val at = places(whole, text).firstOrNull()?.first ?: (if (every(text)) marks(text).firstOrNull()?.first else null) ?: return null
        val from = text.lastIndexOf('\n', at - 1) + 1
        val line = text.substring(from).substringBefore('\n')
        val far = at - from
        if (far <= BEFORE) return line.drop(minOf(far, line.length - line.trimStart('#', '>', '-', '*', ' ').length)).take(LONG).trim()
        val near = line.indexOf(' ', far - BEFORE).let { if (it in 0 until far) it + 1 else far }
        return "…" + line.substring(near).take(LONG).trim()
    }
}
