package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class FindsTest {
    private fun found(vararg all: Triple<Int, Int, String>) =
        """{"found":[${all.joinToString { """{"start":${it.first},"end":${it.second},"offers":["${it.third}"]}""" }}]}"""

    @Test fun `each line is asked about once, without its sign, and code not at all`() {
        assertEquals(listOf("Plan", "one", "two"), Finds.lines("# Plan\n\n- one\n- two\n- one\n\n```\nx\n```\n"))
    }

    @Test fun `an answer is put back on its line, counted past a character that is two`() {
        val lines = listOf("A \uD83D\uDE00 teh", "and becuase")
        // Characters: 'A', ' ', the face, ' ', then teh is 4..7. The next line begins at 9.
        val known = Finds.answer(lines, found(Triple(4, 7, "the"), Triple(13, 20, "because")))
        assertEquals(listOf("teh"), known.getValue(lines[0]).map { it.was })
        val text = "- A \uD83D\uDE00 teh\n- and becuase"
        val all = Finds.on(text, known, emptySet())
        assertEquals(listOf("teh", "becuase"), all.map { text.substring(it.start, it.end) })
    }

    @Test fun `what is kept, unfinished, in code or a small letter in a list is left alone`() {
        fun on(text: String, at: IntRange, offer: String, kept: Set<String> = emptySet(), typing: Int = -1): Int {
            val line = Finds.lines(text)
            return Finds.on(text, Finds.answer(line, found(Triple(at.first, at.last + 1, offer))), kept, typing).size
        }
        assertEquals(1, on("so teh", 3..5, "the"))
        assertEquals(0, on("so teh", 3..5, "the", kept = setOf("teh")))
        assertEquals(0, on("so teh", 3..5, "the", typing = 6))
        assertEquals(0, on("so `teh`", 4..6, "the"))
        assertEquals(0, on("- milk", 0..3, "Milk"))
        assertEquals(1, on("milk", 0..3, "Milk"))
    }

    @Test fun `the one at the cursor is offered, or the last one before it on the line`() {
        val text = "teh cat adn dog\nteh end"
        val all = listOf(Find(0, 3, "teh", listOf()), Find(8, 11, "adn", listOf()), Find(16, 19, "teh", listOf()))
        assertEquals(0, Finds.near(text, all, 2)?.start)
        assertEquals(8, Finds.near(text, all, 14)?.start)
        assertEquals(16, Finds.near(text, all, 23)?.start)
        assertEquals(null, Finds.near("x\ny", listOf(Find(0, 1, "x", listOf())), 3))
    }

    @Test fun `what was found stays with its words while the text around them changes`() {
        val finds = listOf(Find(0, 3, "teh", listOf("the")), Find(8, 11, "adn", listOf("and")))
        assertEquals(listOf(finds[1].copy(start = 12, end = 15)), Finds.still("teh cat adn", "the big cat adn", finds))
        assertEquals(finds, Finds.still("teh cat adn", "teh cat adn dog", finds.take(1)) + finds[1])
    }

    @Test fun `what is asked about between two that were put right is still there`() {
        val text = "Runing to the there shop becuase"
        val (one, doubt, two) = Triple(Find(0, 6, "Runing", listOf("Running"), sure = true), Find(14, 19, "there", listOf("their")), Find(25, 32, "becuase", listOf("because"), sure = true))
        val fixed = Finds.fixed(text, listOf(one, doubt, two))
        assertEquals("Running to the there shop because", fixed.text)
        assertEquals(listOf(doubt.copy(start = 15, end = 20)), Finds.after(text, fixed.words, listOf(one, doubt, two)))
    }

    @Test fun `a paragraph stays where it is when the place it would go to is gone`() {
        val text = "One.\n\nTwo.\n\nThree."
        val find = Find(0, 4, "One.", listOf(), "Why", 12)
        fun after(now: String) = Finds.still(text, now, listOf(find)).map { Finds.taken(now, it, "", emptyList()).first }
        // Written over, and grown together with what stood above it.
        assertEquals(emptyList<String>(), after("One.\n\nTwo and more"))
        assertEquals(emptyList<String>(), after("One.\n\nTwo.Three."))
        // Written in at its beginning, before it and after it.
        assertEquals(listOf("Two.\n\nOne.\n\nx Three."), after("One.\n\nTwo.\n\nx Three."))
        assertEquals(listOf("Two.\n\nNew.\n\nOne.\n\nThree."), after("One.\n\nTwo.\n\nNew.\n\nThree."))
        assertEquals(listOf("Two.\n\nOne.\n\nThree.\n\nx"), after("One.\n\nTwo.\n\nThree.\n\nx"))
        // Now a part of a longer paragraph.
        assertEquals(emptyList<Find>(), Finds.carried(text, "Three.\n\nx One. y\n\nTwo.", listOf(find)))
    }

    @Test fun `whatever a suggestion says, taking it loses nothing else and never fails`() {
        val text = "One.\n\n- a b\n- c\n\n\nTwo.\n"
        fun words(text: String) = text.split(Regex("\\s+")).filter { it.isNotEmpty() }.sorted()
        for (start in -1..text.length + 1) for (end in start..text.length + 2) {
            val was = text.substring(start.coerceIn(0, text.length), end.coerceIn(0, text.length))
            for (to in -1..text.length + 2) {
                val now = Finds.taken(text, Find(start, end, was, listOf(), "", to), "", emptyList()).first
                assertEquals("$start $end $to \"$now\"", words(text), words(now))
            }
            for (find in listOf(Find(start, end, "$was?", listOf("x")), Find(text.length - 1, text.length + 3, was, listOf("x"))))
                assertEquals(text, Finds.taken(text, find, "x", emptyList()).first)
        }
    }

    @Test fun `the editor counts characters, and gives a reason`() {
        val told = """{"suggestions": [{"sort": "query", "start": 2, "end": 5, "why": "Which?", "offers": []}]}"""
        assertEquals(listOf(Find(3, 6, "cat", emptyList(), "Which?")), Finds.edits("\uD83D\uDE00 cat", told))
    }

    @Test fun `the editor suggests about running text only`() {
        val text = "# A big plan\n\nA big river.\n\n- a big list\n\n> a big quote\n\n```\na big code\n```"
        val all = Regex("big").findAll(text).map { Find(it.range.first, it.range.last + 1, "big", listOf("wide")) }.toList()
        assertEquals(listOf("A big river.", "- a big list"), Finds.prose(text, all).map { f -> Marks.rows(text).first { f.start in it.start..it.end }.text })
    }

    @Test fun `all that is sure is put right at once, and any one of them can be the writer's again`() {
        fun find(text: String, was: String, to: String, sure: Boolean = true) = text.indexOf(was).let { Find(it, it + was.length, was, listOf(to), sure = sure) }
        val text = "I dont no wich won"
        val finds = listOf(find(text, "wich", "which"), find(text, "dont", "don't"), find(text, "no", "know"), find(text, "won", "one", sure = false))
        val all = Finds.fixed(text, finds)
        fun reads(all: Fixed) = all.words.map { all.text.substring(it.start, it.end) }
        assertEquals("I don't know which won", all.text)
        assertEquals(listOf("don't", "know", "which"), reads(all))
        val one = all.turned(all.words[1])
        assertEquals("I don't no which won", one.text)
        assertEquals(listOf("don't", "no", "which"), reads(one))
        assertEquals(all, one.turned(one.words[1]))
        // And one that was asked about.
        val more = one.with(find(one.text, "won", "one"), "one")
        assertEquals("I don't no which one", more.text)
        assertEquals(listOf("don't", "no", "which", "one"), reads(more))
        assertEquals(text, Finds.fixed(text, finds.filterNot { it.sure }).text)
    }

    private val window = """{"found":[{"start":26,"end":32,"kind":"spelling","why":"Double the n before -ing","offers":["running"],"sure":true,"lit":[3]},
        {"start":38,"end":43,"kind":"doubt","why":"Are you sure?","offers":["there"],"sure":true,"cards":[{"meaning":"in that place","example":"Over there.","drawing":"<svg/>"},null]}],
        "passives":[{"start":2,"end":14,"at":[5,13],"asks":"Who broke it?","who":[{"name":"Anna","text":"Anna broke it."},{"name":"They","text":"They broke it."}]}]}"""
    private val said = "\uD83D\uDE00 It was lost. Then I was runing over their."

    @Test fun `a find has its reason, its meanings, and who may have done it`() {
        val (who, slip, doubt) = Finds.answer(listOf(said), window).getValue(said).sortedBy { it.start }
        assertEquals("It was lost.", who.was)
        assertEquals("was lost", said.substring(who.from, who.until))
        assertEquals(listOf("Anna", "They") to listOf("Anna broke it.", "They broke it."), who.who to who.offers)
        assertEquals(listOf(3), slip.lit)
        assertEquals(listOf(Card("in that place", "Over there.", "<svg/>"), null), doubt.cards)
        assertEquals(listOf(false, true, true), listOf(who.wrong, slip.wrong, doubt.wrong))
    }

    @Test fun `a doubt and who did it are never put right with the others`() {
        val fixed = Finds.fixed(said, Finds.answer(listOf(said), window).getValue(said))
        assertEquals("\uD83D\uDE00 It was lost. Then I was running over their.", fixed.text)
        assertEquals(listOf("runing"), fixed.words.map { it.mine })
    }

    @Test fun `a doubt that is kept is kept where it stands, and a misspelt name everywhere`() {
        val text = "We sat over their. They lost their hats."
        fun at(from: Int) = Find(from, from + 5, "their", listOf("there"), slip = Slip.DOUBT)
        val known = mapOf(text to listOf(at(12), at(29)))
        assertEquals(listOf(29), Finds.on(text, known, setOf(at(12).name(text))).map { it.start })
        assertEquals("Ingrd", Find(0, 5, "Ingrd", listOf("Ingrid"), slip = Slip.SPELLING).name("Ingrd"))
    }

    @Test fun `who did it stands while something else is written, and not when its sentence changes`() {
        val who = Finds.answer(listOf(said), window).getValue(said).first { it.slip == Slip.WHO }
        val moved = Finds.still(said, "So. $said", listOf(who)).single()
        assertEquals("was lost", "So. $said".substring(moved.from, moved.from + 8))
        assertEquals(emptyList<Find>(), Finds.still(said, said.replace("lost", "los"), listOf(who)))
    }

    @Test fun `the one who is typed comes into the sentence, or it can't be turned`() {
        val find = Find(4, 17, "\uD83D\uDE00 It was lost.", emptyList())
        assertEquals("\uD83D\uDE00 Tom lost it.", Finds.turned(find, """{"start":2,"end":14,"text":"Tom lost it."}"""))
        assertEquals(null, Finds.turned(find, "{}"))
    }

    @Test fun `other words are for the word that was pressed`() {
        val text = "He's able to."
        assertEquals(listOf(0..3, 5..8, 5..8, null), listOf(2, 5, 9, 13).map { Finds.word(text, it) })
        val find = Finds.others(text, 5..8, 0, """{"senses":[{"says":"can do it","offers":["capable","fit"]},{"says":"","offers":[]}]}""")!!
        assertEquals(Triple(5, 9, "able"), Triple(find.start, find.end, find.was))
        assertEquals(listOf(Sense("can do it", listOf("capable", "fit"))), find.senses)
        assertEquals("He's fit to.", Finds.taken(text, find, "fit", emptyList()).first)
        assertEquals(null, Finds.others(text, 5..8, 0, """{"senses":[]}"""))
    }

    @Test fun `what is worth remembering has its letters`() {
        assertEquals(listOf(Lesson("Double the letter", listOf("running" to listOf(2, 3)))),
            Finds.lessons("""{"lessons":[{"name":"Double the letter","words":[{"word":"running","lit":[2,3,40]}]}]}"""))
        assertEquals(emptyList<Lesson>(), Finds.lessons("{}"))
    }

    @Test fun `a sentence that is turned takes the words in it with it`() {
        val text = "So. It was brokn. Yes teh end."
        val fixed = Fixed(text).with(Find(11, 16, "brokn", listOf("broken")), "broken").with(Find(23, 26, "teh", listOf("the")), "the")
        val turned = fixed.with(Find(4, 18, "It was broken.", listOf("Anna broke it."), slip = Slip.WHO), "Anna broke it.")
        assertEquals("So. Anna broke it. Yes the end.", turned.text)
        assertEquals(listOf("It was broken." to false, "teh" to true), turned.words.map { it.mine to it.slipped })
        assertEquals("the", turned.text.substring(turned.words[1].start, turned.words[1].end))
    }

    @Test fun `a becomes an where the other word needs it`() {
        val text = "Yes.\n\uD83D\uDE00 A big day."
        val at = text.indexOf("big")
        // Asked about the line alone, and counted in characters.
        val find = Finds.others(text, at until at + 3, 5, """{"senses":[{"says":"","offers":["huge","important"],"puts":[{"start":4,"end":7,"text":"huge"},{"start":2,"end":7,"text":"An important"}]}]}""")!!
        fun taken(offer: String) = find.with(offer).let { (now, put) -> Finds.taken(text, now, put, emptyList()).first }
        assertEquals("Yes.\n\uD83D\uDE00 A huge day.", taken("huge"))
        assertEquals("Yes.\n\uD83D\uDE00 An important day.", taken("important"))
        assertEquals("the", Find(0, 3, "teh", listOf("the")).with("the").second)
    }

    @Test fun `a paragraph that begins with a word that is kept does not keep the next one`() {
        val text = "Their going home.\n\nTheir coming back."
        fun at(from: Int) = Find(from, from + 5, "Their", listOf("They're"), slip = Slip.GRAMMAR)
        assertEquals(false, at(0).name(text) == at(19).name(text))
    }
}
