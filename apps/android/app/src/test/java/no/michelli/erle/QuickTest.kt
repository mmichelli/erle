package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class QuickTest {
    private fun find(vararg offers: String, why: String = "", slip: Slip = Slip.NONE, to: Int? = null) = Find(0, 3, "One", offers.toList(), why, to, slip)

    @Test fun `the first that has one answer to show`() {
        val one = find("One,")
        assertEquals(one, Quick.of(listOf(find("a", "b"), find(""), find("x", to = 9), one, find("two"))))
        assertNull(Quick.of(listOf(find("a", "b"))))
    }

    @Test fun `the reason is a word or two`() {
        assertEquals("Comma", Quick.reason(find("One,", why = "Comma", slip = Slip.MARKS)))
        assertEquals("Punctuation", Quick.reason(find("One,", why = "Discourse markers should be followed by a comma.", slip = Slip.MARKS)))
        assertEquals("Spelling", Quick.reason(find("one", slip = Slip.SPELLING)))
    }

    @Test fun `what can be right as it stands is not one press away`() {
        val sure = Find(0, 3, "teh", listOf("the"), slip = Slip.SPELLING, sure = true)
        val cards = listOf(Card("a", "b", ""), null)
        assertEquals(null, Quick.of(listOf(sure.copy(slip = Slip.DOUBT), sure.copy(slip = Slip.WHO), sure.copy(sure = false, cards = cards))))
        assertEquals(sure.copy(cards = cards), Quick.of(listOf(sure.copy(slip = Slip.DOUBT), sure.copy(cards = cards))))
    }
}
