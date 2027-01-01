package no.michelli.erle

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
    private fun manifest(): File = generateSequence(File("").absoluteFile) { it.parentFile }
        .flatMap { sequenceOf(File(it, "src/main/AndroidManifest.xml"), File(it, "app/src/main/AndroidManifest.xml")) }.first { it.exists() }

    @Test fun `light and dark change, and the phone is turned, without the page starting again and losing Undo`() {
        val all = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(manifest()).getElementsByTagName("activity")
        val page = (0 until all.length).map { all.item(it).attributes }.single { it.getNamedItem("android:name").nodeValue == ".Blood" }
        val kept = page.getNamedItem("android:configChanges")?.nodeValue.orEmpty().split("|")
        for (change in listOf("uiMode", "orientation", "screenSize", "keyboard", "keyboardHidden")) assertTrue("the page starts again on $change", change in kept)
    }
}
