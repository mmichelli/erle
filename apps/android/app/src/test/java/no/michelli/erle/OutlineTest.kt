package no.michelli.erle

import org.junit.Assert.*
import org.junit.Test

class OutlineTest {
    private val plan = "# Plan\n\n## Pricing\n\nOne.\n\n- a\n- b\n\n### Small\n\nTwo.\n\n## Go-live\n\nThree."

    @Test fun `a heading counts what is under it, and the only one of the highest level is the title`() {
        val all = Outline(plan)
        assertEquals(listOf("Plan" to 0, "Pricing" to 3, "Small" to 1, "Go-live" to 1), all.parts.map { it.title to it.count })
        assertTrue(all.titled)
        assertNull(all.loose)
        assertFalse(Outline("# A\n\n# B").titled)
        assertEquals("One." to 2, Outline("One.\n\nTwo.\n\n# A\n\n## B").loose)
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
                assertEquals(all.loose, Outline(moved).loose)
            }
        }
    }
}
