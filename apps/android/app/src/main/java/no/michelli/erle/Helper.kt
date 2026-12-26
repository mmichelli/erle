package no.michelli.erle

import android.content.Context
import org.json.JSONObject
import java.io.BufferedReader
import java.io.EOFException
import java.io.File

/**
 * What the phone works out itself, with the laptop's own rules: `crates/phone`, a small program
 * the app carries, starts when it is first asked, and speaks to in lines of JSON. No network.
 */
object Helper {
    private var process: Process? = null
    private var names: String? = null

    /** What may be wrong in [text], or null if the helper cannot be asked. [spelled] is the style sheet. */
    @Synchronized fun check(c: Context, text: String, spelled: String): String? {
        // Android may have ended it since the last time. Once more, and then not.
        repeat(2) {
            try {
                val helper = process?.takeIf { it.isAlive } ?: start(c)
                if (names != spelled) { ask(helper, JSONObject().put("names", spelled)); names = spelled }
                return ask(helper, JSONObject().put("check", text))
            } catch (e: Exception) {
                process?.destroy()
                process = null
            }
        }
        return null
    }

    private fun start(c: Context): Process {
        names = null
        val program = File(c.applicationInfo.nativeLibraryDir, "liberle-phone.so").path
        return ProcessBuilder(program).redirectError(File("/dev/null")).start().also { process = it }
    }

    private fun ask(helper: Process, line: JSONObject): String {
        helper.outputStream.apply { write((line.toString() + "\n").toByteArray()); flush() }
        return reader(helper).readLine() ?: throw EOFException()
    }

    private var reads: Pair<Process, BufferedReader>? = null
    private fun reader(helper: Process) =
        reads?.takeIf { it.first === helper }?.second ?: helper.inputStream.bufferedReader().also { reads = helper to it }
}
