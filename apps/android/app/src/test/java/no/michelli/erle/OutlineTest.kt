package no.michelli.erle

import org.junit.Assert.*
import org.junit.Test

class OutlineTest {
    private val plan = "# Plan\n\n## Pricing\n\nOne.\n\n- a\n- b\n\n### Small\n\nTwo.\n\n## Go-live\n\nThree."

    @Test fun `a heading counts what is under it, and the only one of the highest level is the title`() {
        val all = Outline(plan)
        assertEquals(listOf("Plan" to 0, "Pricing" to 3, "Small" to 1, "Go-live" to 1), all.parts.map { it.title to it.count })
        assertTrue(all.titled)
        assertTrue(all.loose.isEmpty())
        assertFalse(Outline("# A\n\n# B").titled)
        assertEquals(listOf("One.", "- a"), Outline("One.\nMore.\n\n- a\n- b\n\n# A\n\n## B").loose.map { it.words.let { w -> if (w == "a") "- a" else w } })
        assertTrue(Outline("```\n# not one\n```").parts.isEmpty())
    }

    @Test fun `a section is moved with what is inside it`() {
        assertEquals("# Plan\n\n## Go-live\n\nThree.\n\n## Pricing\n\nOne.\n\n- a\n- b\n\n### Small\n\nTwo.", Outline(plan).moved(1, 4))
        assertEquals("# Plan\n\n## Go-live\n\nThree.\n\n## Pricing\n\nOne.\n\n- a\n- b\n\n### Small\n\nTwo.", Outline(plan).moved(3, 1))
        assertEquals("# Plan\n\n## Pricing\n\nOne.\n\n- a\n- b\n\n## Go-live\n\nThree.\n\n### Small\n\nTwo.", Outline(plan).moved(2, 4))
    }

    @Test fun `it goes nowhere that would change what is inside another`() {
        val all = Outline(plan)
        assertEquals(emptyList<Int>(), all.places(0))       // the title
        assertEquals(listOf(4), all.places(1))
        assertEquals(listOf(1), all.places(3))              // not between Pricing and Small
        assertEquals(plan, all.moved(3, 2))
        assertEquals(plan, all.moved(0, 4))
    }

    @Test fun `what is in no section stays on top`() =
        assertEquals("Loose.\n\n# B\n\n2\n\n# A\n\n1", Outline("Loose.\n\n# A\n\n1\n\n# B\n\n2").moved(1, 0))

    @Test fun `code that is never closed does not swallow what comes after it`() {
        val text = "# A\n\n1\n\n# B\n\n```\nx"
        assertEquals(text, Outline(text).moved(1, 0))
    }

    @Test fun `no move loses or adds anything`() {
        val random = java.util.Random(3)
        val bits = listOf("# A", "## B", "### C", "One.", "- i\n- j", "```\n# x\n```", "Æ 🙂")
        repeat(2000) {
            val text = List(1 + random.nextInt(9)) { bits[random.nextInt(bits.size)] + "\n".repeat(1 + random.nextInt(3)) }.joinToString("").trimEnd('\n')
            val all = Outline(text)
            for (part in all.parts.indices) for (place in all.places(part)) {
                val moved = all.moved(part, place)
                assertEquals(text.toList().sorted(), moved.toList().sorted())
                assertEquals(all.parts.map { it.title to it.count }.sortedBy { it.toString() }, Outline(moved).parts.map { it.title to it.count }.sortedBy { it.toString() })
                assertEquals(all.loose.map { it.words }, Outline(moved).loose.map { it.words })
            }
        }
    }

    @Test fun `a loose paragraph goes last under a heading, or before another`() {
        val text = "One.\n\n- a\n- b\n\nTwo.\n\n# A\n\n1\n\n## B\n"
        assertEquals("One.\n\nTwo.\n\n# A\n\n1\n\n- a\n- b\n\n## B\n", Outline(text).put(1, 0, null))
        assertEquals("- a\n- b\n\nTwo.\n\n# A\n\n1\n\n## B\n\nOne.\n", Outline(text).put(0, 1, null))
        assertEquals("Two.\n\nOne.\n\n- a\n- b\n\n# A\n\n1\n\n## B\n", Outline(text).put(2, null, 0))
        assertEquals("- a\n- b\n\nTwo.\n\nOne.\n\n# A\n\n1\n\n## B\n", Outline(text).put(0, null, null))
        for (stays in listOf(Outline(text).put(1, null, 1), Outline(text).put(0, null, 1), Outline(text).put(2, null, null))) assertEquals(text, stays)
    }

    @Test fun `a heading is added last, as large as the others`() {
        assertEquals("## A", Outline("").added(" A "))
        assertEquals("One.\n\n## A\n", Outline("One.\n").added("A"))
        assertEquals("# Plan\n\n## A", Outline("# Plan").added("A"))
        assertEquals("$plan\n\n## A", Outline(plan).added("A"))
        assertEquals("# A\n\n# B\n\n# C", Outline("# A\n\n# B").added("C"))
    }

    @Test fun `putting loses nothing`() {
        val random = java.util.Random(5)
        val bits = listOf("# A", "## B", "One.", "Two", "- i\n- j", "Æ 🙂")
        repeat(2000) {
            val text = List(1 + random.nextInt(8)) { bits[random.nextInt(bits.size)] }.joinToString("\n\n")
            val all = Outline(text)
            for (at in all.loose.indices) for (put in all.parts.indices.map { all.put(at, it, null) } + all.loose.indices.map { all.put(at, null, it) } + all.put(at, null, null))
                assertEquals(text.split("\n\n").sorted(), put.split("\n\n").sorted())
        }
    }
}
