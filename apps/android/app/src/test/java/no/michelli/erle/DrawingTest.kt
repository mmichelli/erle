package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class DrawingTest {
    private fun svg(inside: String) = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 52 40" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">$inside</svg>"""

    @Test fun `a path has what the elements around it say, and is put where they say`() {
        val whole = Drawing.of(svg("""<g transform="translate(2 3) scale(2)" stroke-width="1"><path d="M0 0h4" fill="currentColor"/></g><path d="M1 1h1"/>"""))!!
        assertEquals(52f to 40f, whole.wide to whole.high)
        assertEquals(Drawing.Line("M0 0h4", listOf(2f, 0f, 0f, 2f, 2f, 3f), "currentColor", "currentColor", 1f, false, emptyList()), whole.lines[0])
        assertEquals(Drawing.Line("M1 1h1", listOf(1f, 0f, 0f, 1f, 0f, 0f), "currentColor", "none", 2f, false, emptyList()), whole.lines[1])
    }

    @Test fun `it is turned about the point that is given`() {
        val at = Drawing.of(svg("""<path transform="rotate(90 10 10)" d="M10 0h1"/>"""))!!.lines[0].at
        fun put(x: Float, y: Float) = at[0] * x + at[2] * y + at[4] to at[1] * x + at[3] * y + at[5]
        val (x, y) = put(10f, 0f)
        assertEquals(20f, x, .001f)
        assertEquals(10f, y, .001f)
    }

    @Test fun `round things and boxes are paths too`() {
        val lines = Drawing.of(svg("""<circle cx="5" cy="6" r="2"/><ellipse cx="5" cy="6" rx="3" ry="1"/><rect x="1" y="2" width="8" height="4"/><rect x="1" y="2" width="8" height="4" rx="1"/>"""))!!.lines.map { it.path }
        assertEquals("M3.0 6.0a2.0 2.0 0 1 0 4.0 0a2.0 2.0 0 1 0 -4.0 0z", lines[0])
        assertEquals("M2.0 6.0a3.0 1.0 0 1 0 6.0 0a3.0 1.0 0 1 0 -6.0 0z", lines[1])
        assertEquals("M1.0 2.0h8.0v4.0h-8.0z", lines[2])
        assertTrue(lines[3].startsWith("M2.0 2.0h6.0a1.0 1.0 0 0 1 1.0 1.0v2.0"))
    }

    @Test fun `what it does not know it leaves alone`() {
        assertNull(Drawing.of(""))
        assertNull(Drawing.of(svg("")))
        assertNull(Drawing.of(svg("<text>a</text>")))
        assertNull(Drawing.of(svg("""<path transform="skewX(3)" d="M0 0h1"/>""")))
        assertNull(Drawing.of(svg("""<g><path d="M0 0h1"/>""")))
    }

    @Test fun `every drawing there is can be drawn`() {
        val all = File("../../../crates/writing/src/meanings.txt").readLines().map { it.split('\t') }
        assertTrue(all.size > 400)
        for (one in all) assertTrue(one[1], Drawing.of(one[4]) != null)
    }
}
