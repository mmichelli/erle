package no.michelli.erle

import org.junit.Assert.*
import org.junit.Test
import kotlin.random.Random

/** Steps at random on what the phone does with what is said and suggested, and what `spec/` promises looked at after each. */
class WalkTest {
    private val sayings = listOf("Plan", "the yard", "is wet", "on friday", "kari", "a", "blåbær \uD83D\uDE00", "teh")

    private fun paragraphs(dice: Random) = List(1 + dice.nextInt(4)) { List(1 + dice.nextInt(4)) { sayings.random(dice) }.joinToString(" ") }

    /** What an editor could say about [text]: other words for some of it, or that a paragraph goes elsewhere. */
    private fun suggested(text: String, dice: Random): List<Find> {
        val out = mutableListOf<Find>()
        for (word in Regex("\\S+").findAll(text)) if (dice.nextInt(5) == 0)
            out += Find(word.range.first, word.range.last + 1, word.value, List(dice.nextInt(3)) { listOf("the", "", "other words").random(dice) }.distinct(), "Why",
                slip = Slip.entries.random(dice), sure = dice.nextBoolean())
        val rows = Regex("[^\n]+").findAll(text).map { it.range }.toList()
        if (rows.size > 1 && dice.nextInt(3) == 0) {
            val row = rows.random(dice)
            val to = (rows.map { it.first } + text.length).filter { it < row.first || it > row.last + 2 }.randomOrNull(dice)
            if (to != null) {
                out.removeAll { it.start <= row.last && row.first < it.end }
                out += Find(row.first, row.last + 1, text.substring(row), listOf(), "Why", to)
            }
        }
        return out
    }

    private fun words(text: String) = text.split(Regex("\\s+")).filter { it.isNotEmpty() }.sorted()

    /** `Suggest.tla`, as far as it is kept outside the page: OnlyWhatStands, and that what is taken changes nothing else. */
    @Test fun `whatever is written and taken, what is suggested is about words that stand there`() {
        var (taken, moved, carried) = Triple(0, 0, 0)
        var fixed = 0
        for (seed in 0 until 4000) {
            val dice = Random(seed)
            var text = paragraphs(dice).joinToString("\n\n")
            var finds = suggested(text, dice)
            // What is out to be read, as it was then.
            var asked = text
            val steps = mutableListOf("\"$text\" $finds")
            fun stands() = finds.forEach {
                assertTrue("seed $seed\n${steps.joinToString("\n")}\n\"$text\" $it", it.start in 0 until it.end && text.startsWith(it.was, it.start) && it.end - it.start == it.was.length)
                // A paragraph that goes is whole, and goes to where one begins, or last.
                val to = it.to ?: return@forEach
                fun begins(at: Int) = at == 0 || text[at - 1] == '\n'
                assertTrue("seed $seed\n${steps.joinToString("\n")}\n\"$text\" $it", begins(it.start) && (it.end == text.length || text[it.end] == '\n') && to in 0..text.length && (to >= text.trimEnd('\n').length || begins(to)))
            }
            repeat(12) {
                val was = text
                when (dice.nextInt(7)) {
                    0, 1 -> {
                        val at = dice.nextInt(text.length + 1)
                        val end = if (dice.nextBoolean()) at else minOf(text.length, at + dice.nextInt(12))
                        text = text.replaceRange(at, end, listOf("", " ", "x", "\n\n", "teh ").random(dice))
                        finds = Finds.still(was, text, finds)
                        steps += "written \"$text\""
                    }
                    2, 3 -> finds.randomOrNull(dice)?.let { one ->
                        val offer = one.offers.randomOrNull(dice) ?: ""
                        steps += "take $one \"$offer\""
                        val (now, left) = Finds.taken(text, one, offer, finds)
                        if (one.to != null) {
                            assertEquals("seed $seed\n${steps.joinToString("\n")}\n\"$now\"", words(text), words(now))
                            moved++
                        } else {
                            val (before, after) = text.substring(0, one.start) to text.substring(one.end)
                            assertTrue("seed $seed\n${steps.joinToString("\n")}\n\"$now\"", if (offer.isEmpty()) words(before + "\n" + after) == words(now) || words(before + after) == words(now) else now == before + offer + after)
                            taken++
                        }
                        assertFalse("still there", one in left)
                        text = now
                        finds = left
                    }
                    4 -> asked = text
                    // All that is sure at once: nothing else is touched, and each of them can be the writer's own again.
                    5 -> {
                        val all = Finds.fixed(text, finds)
                        steps += "all: \"${all.text}\""
                        fun told() = "seed $seed\n${steps.joinToString("\n")}"
                        assertTrue(told(), all.words.all { put -> finds.any { it.certain && it.was == put.mine && it.slip != Slip.DOUBT && it.slip != Slip.WHO } })
                        assertTrue(told(), all.words.all { all.text.startsWith(it.right, it.start) })
                        assertEquals(told(), text, all.words.indices.fold(all) { now, i -> now.turned(now.words[i]) }.text)
                        fixed += all.words.size
                        finds = Finds.still(text, all.text, finds.filterNot { it.certain })
                        text = all.text
                    }
                    else -> {
                        val come = Finds.carried(asked, text, suggested(asked, dice))
                        finds = (finds.filterNot { old -> come.any { it.start < old.end && old.start < it.end } } + come).sortedBy { it.start }
                        carried += come.size
                        steps += "answer about \"$asked\": $come"
                    }
                }
                stands()
            }
        }
        assertTrue("it hardly did anything: $taken $moved $carried $fixed", taken > 2000 && moved > 200 && carried > 2000 && fixed > 1000)
    }

    /**
     * What is said into a field of another app: each recording is in the end words, or kept for the
     * day's note, or was told to be silence or too long, and one of these once.
     */
    @Test fun `whatever the laptop does, what was said is told of or kept, once and in order`() {
        val away = Heard.Trouble("away", reached = false)
        val unheard = Heard.Trouble("not now", unheard = true)
        val no = Desk.read(Laptop.Reply.Failed("no", code = 403), typed = false)
        val long = Desk.read(Laptop.Reply.Failed("too long", code = 413), typed = false)
        val ends = HashMap<String, Int>()
        for (seed in 0 until 5000) {
            val dice = Random(seed)
            var place = 0
            var works = false
            val out = ArrayDeque<() -> Unit>()
            val due = mutableListOf<Pair<Long, () -> Unit>>()
            var now = 0L
            val steps = mutableListOf<String>()
            val end = LinkedHashMap<Int, MutableList<String>>()
            val into = HashMap<Int, Int>()
            fun told() = "seed $seed\n${steps.joinToString("\n")}\n$end"
            fun ended(n: Int, how: String) { steps += "$n $how"; end.getOrPut(n) { mutableListOf() } += how }
            val spoken = Spoken<Int>(
                { voice -> if (works) Heard.Words(String(voice)) else listOf(away, away, unheard, no, long, Heard.Silence(""), Heard.Words(String(voice))).random(dice) },
                { out.addLast(it) },
                { wait, run -> due += now + wait to run },
                { ended(String(it).toInt(), "kept") },
                { place },
                { heard, said ->
                    val n = String(said.voice).toInt()
                    assertEquals(told(), into[n], said.into)
                    when {
                        heard is Heard.Words -> { assertEquals(told(), n.toString(), heard.text); ended(n, "words") }
                        heard is Heard.Silence -> ended(n, "silence")
                        heard === long -> ended(n, "too long")
                    }
                })
            fun pass(time: Long) {
                now += time
                while (true) {
                    val next = due.filter { it.first <= now }.minByOrNull { it.first } ?: return
                    due.remove(next)
                    next.second()
                }
            }
            fun answer() { out.removeFirstOrNull()?.invoke(); pass(0) }
            var n = 0
            repeat(25) {
                when (dice.nextInt(8)) {
                    0, 1 -> { into[++n] = place; steps += "say $n for $place"; spoken.say(n.toString().toByteArray()) }
                    2 -> { place++; steps += "to $place" }
                    3 -> { steps += "closed"; spoken.shelve(); assertFalse(spoken.waits) }
                    4 -> pass(dice.nextLong(4000))
                    else -> answer()
                }
                assertTrue("two at once\n${told()}", out.size <= 1)
                assertTrue(told(), end.values.all { it.size == 1 })
                assertEquals("one is neither waiting nor told of\n${told()}", spoken.waits, end.size < n)
            }
            works = true
            repeat(2 * n + 2) { pass(Spoken.AGAIN); answer() }
            assertTrue(told(), out.isEmpty() && !spoken.waits && end.size == n && end.values.all { it.size == 1 })
            assertEquals("in order\n${told()}", end.keys.sorted(), end.keys.toList())
            end.values.forEach { ends.merge(it[0], 1, Int::plus) }
        }
        assertTrue("it hardly did anything: $ends", listOf("words", "kept", "silence", "too long").all { (ends[it] ?: 0) > 500 })
    }
}
