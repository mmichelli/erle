package no.michelli.erle

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ShortBuffer

/** What the phone may listen to, and whether it heard all of it. */
class EarsTest {
    private val both = listOf("en-GB", "nb-NO")

    @Test fun `one language is listened to if the phone has it, from whatever country`() {
        assertEquals("en-US", Tongues.first(listOf("en-GB", "en-US"), listOf("de-DE", "en-US"), false))
        assertEquals("en_GB", Tongues.first(listOf("en-GB"), listOf("en-US", "en_GB"), false))
        assertEquals("no-NO", Tongues.first(listOf("nn-NO"), listOf("no-NO"), false))
        assertNull(Tongues.first(listOf("nb-NO"), listOf("en-US"), true))
        assertNull(Tongues.first(emptyList(), listOf("en-US"), true))
    }

    @Test fun `with two languages the phone has to tell which was spoken`() {
        assertNull(Tongues.first(both, listOf("en-US"), false))
        assertEquals("en-US", Tongues.first(both, listOf("en-US"), true))
        fun next(ready: List<String>, vararg spoken: String) = Tongues.next(both, ready, "en-US", spoken.toList())
        assertEquals(Tongues.Next.Keep, next(listOf("en-US"), "en-GB", "en-US"))
        assertEquals("it does not say", Tongues.Next.Wait, next(listOf("en-US")))
        assertEquals("Norwegian is not written as English", Tongues.Next.Wait, next(listOf("en-US"), "nb-NO"))
        assertEquals(Tongues.Next.Wait, next(listOf("en-US"), "nb-NO", "en-US"))
        assertEquals(Tongues.Next.Again("nb-NO"), next(listOf("en-US", "nb-NO"), "no"))
        assertEquals(Tongues.Next.Keep, Tongues.next(listOf("en-GB"), listOf("en-US"), "en-US", emptyList()))
    }

    @Test fun `only what was read to the end counts as heard`() {
        val sound = ShortArray(80_000) { if (it < 64_000) 9000 else 20 }
        assertFalse("nothing was read: it had the microphone open", Ears.all(65_536 / 2, sound))
        assertFalse("it stopped at a pause", Ears.all(60_000, sound))
        assertTrue("it stopped in the silence at the end", Ears.all(64_000 + 65_536 / 2, sound))
        assertFalse("a short one, and nothing read", Ears.all(65_536 / 2, ShortArray(12_000) { 9000 }))
    }

    @Test fun `sound is made plain, in pieces`() {
        val plain = Plain(48_000, 1)
        plain.add(ShortBuffer.wrap(shortArrayOf(0, 1, 2, 3)))
        plain.add(ShortBuffer.wrap(shortArrayOf(4, 5, 6, 7)))
        assertArrayEquals(shortArrayOf(0, 3, 6), plain.all())
        assertArrayEquals(shortArrayOf(2, 4), Plain(16_000, 2).apply { add(ShortBuffer.wrap(shortArrayOf(1, 3, 4, 4))) }.all())
        assertArrayEquals(shortArrayOf(0, 5, 10), Plain(8_000, 1).apply { add(ShortBuffer.wrap(shortArrayOf(0, 10))) }.all())
    }

    @Test fun `the setup screen says what there is, and offers one language`() {
        val can = Ears.Can(true, true, listOf("en-US"), emptyList(), listOf("de-DE", "nb-NO"))
        assertEquals(listOf("No: needs Android 13"), Able.lines(can, 31, both))
        assertEquals(listOf("No"), Able.lines(Ears.Can(false), 35, both))
        assertEquals(listOf("Yes, languages unknown"), Able.lines(Ears.Can(true), 35, both))
        assertEquals("Ready: English (United States)", Able.lines(can, 35, both)[1])
        assertEquals("nb-NO", Able.offer(can, both))
        assertNull(Able.offer(can, listOf("en-GB", "fr-FR")))
        assertEquals("Not here: French", Able.lines(can, 35, listOf("fr-FR")).last())
    }
}
