package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/**
 * The new page and what Android does to it.
 *
 * Undo lives in the page, so the page must live through what Android would start it again for:
 * light and dark changing, the phone turned, a keyboard plugged in. The manifest says so, and
 * this reads the manifest.
 */
class BloodTest {
    @Test fun `the page is given the note's name and what was looked for, as text and never as script`() {
        fun given(note: String) = org.json.JSONArray(note).let { all -> (0 until all.length()).map { all.getString(it) } }
        assertEquals(listOf("seed", "Plan", "", ""), given(Blood.note("seed", "Plan", null, null)))
        assertEquals(listOf("seed", "Work/Plan", "milk", "…we had no milk"), given(Blood.note("seed", "Work/Plan", "milk", "…we had no milk")))
        // A name or a word cannot end the script it stands in.
        val bad = Blood.note("seed", "a</script><script>alert(1)", "</script>", "")
        assertTrue(bad, "<" !in bad)
        assertEquals("a</script><script>alert(1)", given(bad)[1])
    }

    private fun manifest(): File = generateSequence(File("").absoluteFile) { it.parentFile }
        .flatMap { sequenceOf(File(it, "src/main/AndroidManifest.xml"), File(it, "app/src/main/AndroidManifest.xml")) }.first { it.exists() }

    @Test fun `light and dark change, and the phone is turned, without the page starting again and losing Undo`() {
        val all = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(manifest()).getElementsByTagName("activity")
        val page = (0 until all.length).map { all.item(it).attributes }.single { it.getNamedItem("android:name").nodeValue == ".Blood" }
        val kept = page.getNamedItem("android:configChanges")?.nodeValue.orEmpty().split("|")
        for (change in listOf("uiMode", "orientation", "screenSize", "keyboard", "keyboardHidden")) assertTrue("the page starts again on $change", change in kept)
    }
}
