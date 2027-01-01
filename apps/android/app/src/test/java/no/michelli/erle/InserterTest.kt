package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * What ends up in the field when dictated words are put into it.
 *
 * Appended rather than replacing, because someone dictating into a
 * half-written message means to add to it. The whole difficulty is deciding
 * what counts as already written.
 *
 * A placeholder does not. An empty message box reports its hint as its text,
 * so the first dictation into one came out as "Text message One, two, three."
 * The guard for that was `isShowingHintText`, and it is not reliable: a text
 * sent from another app came back beginning "Message", because that app leaves
 * the flag false while still reporting the hint. Comparing against the hint
 * itself is the check that does not depend on an app being careful.
 */
class InserterTest {

    @Test fun `an empty field gets what was said`() {
        assertEquals("hello there",
                     Inserter.joined("", null, false, "hello there"))
    }

    @Test fun `a half written message is added to`() {
        assertEquals("I will be late hello there",
                     Inserter.joined("I will be late", null, false, "hello there"))
    }

    @Test fun `a trailing space is not doubled`() {
        assertEquals("I will be ready",
                     Inserter.joined("I will be ", null, false, "ready"))
    }

    @Test fun `a field flagged as showing its hint is empty`() {
        assertEquals("hello there",
                     Inserter.joined("Message", "Message", true, "hello there"))
    }

    /** The one that bit: the flag said false and the text was the hint anyway. */
    @Test fun `text identical to the hint is the hint, whatever the flag says`() {
        assertEquals("hello there",
                     Inserter.joined("Message", "Message", false, "hello there"))
    }

    @Test fun `someone who really typed the hint word keeps it`() {
        assertEquals("Message received hello there",
                     Inserter.joined("Message received", "Message", false, "hello there"))
    }

    @Test fun `no hint to compare against is not a problem`() {
        assertEquals("Message hello there",
                     Inserter.joined("Message", null, false, "hello there"))
    }

    /**
     * Which way the words go in.
     *
     * Pasting is the honest one: the app puts them at the cursor and clears
     * its own placeholder, because it is the only thing that knows which of
     * its text is a placeholder. Reading the field and writing it back is the
     * fallback for fields that will not accept a paste, and it is the reason
     * "Message" ever got in front of a sentence.
     */
    @Test fun `a field offering paste is pasted into`() {
        assertEquals(Inserter.Way.PASTE, Inserter.way(editable = true, pasteable = true))
    }

    @Test fun `a field that will not paste is read and written back`() {
        assertEquals(Inserter.Way.REWRITE, Inserter.way(editable = true, pasteable = false))
    }

    @Test fun `nothing goes into something that cannot be typed into`() {
        assertEquals(Inserter.Way.NONE, Inserter.way(editable = false, pasteable = true))
    }

    @Test fun `a password is one also while it is shown`() {
        assertTrue(Inserter.secret(true, 0))
        assertTrue(Inserter.secret(false, 0x91))        // text, visible password
        assertTrue(Inserter.secret(false, 0x12))        // number, password
        assertFalse(Inserter.secret(false, 0x1))
        assertFalse(Inserter.secret(false, 0x21))       // an address for mail
    }

    @Test fun `spoken words do not run into the words around them`() {
        assertEquals(" The path", Inserter.spaced("All is well.", 12, 12, "The path"))
        assertEquals("The path", Inserter.spaced("All is well. ", 13, 13, "The path"))
        assertEquals("The path ", Inserter.spaced("is quiet", 0, 0, "The path"))
        assertEquals("The path", Inserter.spaced("", -1, -1, "The path"))
    }

    @Test fun `the cursor goes after the word it was in, and else stays in its words`() {
        // "I was runing over": runing is 6..12 and becomes seven letters.
        assertEquals(listOf(3, 6, 13, 13, 18), listOf(3, 6, 8, 12, 17).map { Inserter.after(it, 6, 12, 7) })
        assertEquals(0, Inserter.after(-1, 6, 12, 7))
    }
}
