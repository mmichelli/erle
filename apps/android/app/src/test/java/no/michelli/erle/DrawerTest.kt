package no.michelli.erle

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DrawerTest {
    private fun docs(vararg names: String) = names.mapIndexed { i, name -> Shelf.Entry(name, 1000L - i) }

    @Test fun `the longer ago, the less exactly`() {
        val today = LocalDate.of(2026, 12, 26)
        fun of(days: Long) = Drawer.whenever(today.minusDays(days), today)
        assertEquals(listOf("Today", "Today", "Yesterday", "Thursday", "Sunday", "19 Dec", "26 Nov", "November", "December", "2025"),
                     listOf(-1L, 0, 1, 2, 6, 7, 30, 31, 360, 365).map(::of))
        assertEquals("March 2025", Drawer.month(LocalDate.of(2025, 3, 4)))
    }

    @Test fun `folders come by the newest in each, and only those right here`() {
        val all = docs("Home/Rent", "Work/People/Hiring", "Plan", "Work/Pricing", "Home/Garden/List", "Workshop/Saw")
        assertEquals(listOf("Home", "Work", "Workshop"), Drawer.folders(all, ""))
        assertEquals(listOf("People"), Drawer.folders(all, "Work"))
        assertEquals(emptyList<String>(), Drawer.folders(all, "Work/People"))
        assertEquals(listOf("Work/People/Hiring", "Work/Pricing"), Drawer.inside(all, "Work").map { it.name })
        assertEquals(listOf("Work · People", "People", "", ""), listOf("" to "Work/People/Hiring", "Work" to "Work/People/Hiring", "Work" to "Work/Pricing", "" to "Plan").map { Drawer.where(it.second, it.first) })
    }

    @Test fun `a new one goes where you are, or to the top after a stroke`() {
        assertEquals(listOf("Work/Plan", "Plan", "Plan", "Work/A/B", ""), listOf("Plan" to "Work", "/Plan" to "Work", "Plan" to "", "A/B" to "Work", " " to "Work").map { Drawer.placed(it.first, it.second) })
    }

    @Test fun `the closest name answers best`() {
        fun of(typed: String, name: String) = Looking.of(typed)?.name(name)
        assertEquals(listOf(0, 0, 1, 2, 3, null, 0), listOf("plan", "work/plan", "pl", "an", "plan work", "x", "/^p.*n$/").map { of(it, "Work/Plan") })
    }

    @Test fun `words are found in any order, and an expression between slashes`() {
        fun of(typed: String, text: String) = Looking.of(typed)?.line(text)
        val text = "# Board\n\nThe price in Oslo is late.\n- Old prices\n"
        assertEquals("The price in Oslo is late.", of("oslo price", text))
        assertEquals("Old prices", of("old PRICES", text))
        assertEquals("Old prices", of("/s$/", text))
        assertNull(of("oslo bergen", text))
        assertEquals(1, Looking.of("/^pric/")!!.name("Work/Pricing"))
        assertNull(Looking.of("/^pric/")!!.name("Work/Old price"))
        assertNull(Looking.of("/(/"))
        assertNull(Looking.of(" "))
        assertEquals("…before anybody gets to the prices in April.", of("prices", "There is quite a lot to say before anybody gets to the prices in April."))
        assertEquals(listOf(0..2, 4..8), Looking.of("price old")!!.marks("Old price"))
    }

    @Test fun aFoundDocumentOpensAtTheLineThatWasShown() {
        val text = "# Price\n\nTaket må tettes.\n\nThe price is late.\n"
        fun at(typed: String, line: String) = Looking.of(typed)!!.at(text, line)
        assertEquals(text.lastIndexOf("price"), at("price", "The price is late.")!!.first)
        assertEquals("Taket må tettes.", text.substring(at("leaking roof", "Taket må tettes.")!!))
        assertEquals(2, at("price", "Changed since.")!!.first)
        assertEquals(null, at("roof", ""))
    }
}
