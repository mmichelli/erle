package no.michelli.erle

import java.io.File
import java.util.Base64
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The list of a release, on the cases that the computers are tried on as well. */
class ReleaseTest {
    @Test fun `the cases the computers are tried on too`() {
        val all = cases("updates")
        for (case in all) {
            val why = case.getString("why")
            val new = Release.newer(case.getString("list").toByteArray(), Base64.getDecoder().decode(case.getString("sig")),
                case.getString("file"), case.getString("here"), Release.TEST)
            val wanted = case.optJSONObject("new")?.let { Release.New(it.getString("version"), it.getLong("size"), it.getString("sha256")) }
            assertEquals(why, wanted, new)
            if (!case.has("got")) continue
            val file = File.createTempFile("erle", null)
            file.writeText(case.getString("got"))
            assertEquals(why, case.getBoolean("fits"), new!!.fits(file))
            file.delete()
        }
        assertTrue(all.size > 20)
    }

    @Test fun `a release with the test key does not update`() {
        assertNull(Release.key(debug = false, key = Release.TEST))
        assertEquals(Release.TEST, Release.key(debug = true, key = Release.TEST))
        assertEquals("another", Release.key(debug = false, key = "another"))
        assertEquals(Release.KEY != Release.TEST || BuildConfig.DEBUG, Release.key(BuildConfig.DEBUG) != null)
    }

    @Test fun `a key that is no key takes nothing`() {
        assertNull(Release.newer("{}".toByteArray(), ByteArray(0), "erle.apk", "0.1.2", ""))
        assertNull(Release.newer("{}".toByteArray(), ByteArray(0), "erle.apk", "0.1.2", "not a key"))
    }
}
