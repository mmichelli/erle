package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * One string out of a small JSON object, without a JSON library.
 *
 * There was a regex here. Greedy, it ran to the last quote in the body, so
 * a reply with a second field returned the words and the rest of the object
 * with them. Non-greedy, it stopped at the first escaped quote inside the
 * words. Neither is fixable by adjusting the pattern, because a quote inside
 * a string and a quote ending it look the same to a regex.
 */
class JsonTest {

    @Test fun `the one field`() {
        assertEquals("hello", Json.field("""{"text":"hello"}""", "text"))
    }

    @Test fun `a field that is not the last one`() {
        assertEquals("Added to pricing.md.",
            Json.field("""{"said": "Added to pricing.md.", "changed": false}""", "said"))
    }

    @Test fun `a quote inside the words does not end them`() {
        assertEquals("""she said "no" twice""",
            Json.field("""{"text": "she said \"no\" twice", "ms": 12}""", "text"))
    }

    @Test fun `escapes come back as the characters they stand for`() {
        assertEquals("one\ntwo\ta\\b",
            Json.field("""{"text": "one\ntwo\ta\\b"}""", "text"))
    }

    @Test fun `a trailing backslash before the closing quote`() {
        assertEquals("""ends with \""", Json.field("""{"text": "ends with \\"}""", "text"))
    }

    @Test fun `nothing said`() {
        assertEquals("", Json.field("""{"text":""}""", "text"))
    }

    @Test fun `no such field`() {
        assertNull(Json.field("""{"error":"key"}""", "text"))
    }

    @Test fun `not json at all`() {
        assertNull(Json.field("<html>404 not found</html>", "text"))
    }

    /** A field whose name is a prefix of another must not be picked up. */
    @Test fun `the field asked for, not one containing it`() {
        assertEquals("yes", Json.field("""{"textual":"no","text":"yes"}""", "text"))
    }
}
