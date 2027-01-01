package no.michelli.erle

import android.content.Context
import org.json.JSONObject
import java.io.BufferedReader
import java.io.EOFException
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * What the phone works out itself, with the laptop's own rules: `crates/phone`, a small program
 * the app carries, starts when it is first asked, and speaks to in lines of JSON. No network.
 */
object Helper {
    private var process: Process? = null
    private var names: String? = null

    /** What may be wrong in [text], or null if the helper cannot be asked. [spelled] is the style sheet. */
    fun check(c: Context, text: String, spelled: String) = answer(c, JSONObject().put("check", text), spelled)

    /** What the phone [heard], with names as the writer spells them and without "um". As it was heard if that cannot be done. */
    fun said(c: Context, heard: String, spelled: String, english: Boolean): String =
        answer(c, JSONObject().put("said", heard).put("english", english), spelled)?.let { Json.field(it, "text") } ?: heard

    /** Its answer to one line of JSON, as the top of `crates/phone/src/main.rs` has them. */
    @Synchronized fun answer(c: Context, line: JSONObject, spelled: String): String? {
        // Android may have ended it since the last time. Once more, and then not.
        repeat(2) {
            try {
                val helper = process?.takeIf { it.isAlive } ?: start(c)
                if (names != spelled) { ask(helper, JSONObject().put("names", spelled)); names = spelled }
                return ask(helper, line)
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
        val helper = ProcessBuilder(program).redirectError(File("/dev/null")).start().also { process = it }
        typing(c)?.let { ask(helper, JSONObject().put("typing", it.path)) }
        return helper
    }

    /** The model for typing, unpacked from the app once for each build of it. Null if the app carries none. */
    private fun typing(c: Context): File? {
        val files = c.assets.list("typing").orEmpty().ifEmpty { return null }
        val built = c.packageManager.getPackageInfo(c.packageName, 0).lastUpdateTime
        val to = File(c.noBackupFilesDir, "typing-$built")
        if (to.isDirectory) return to
        c.noBackupFilesDir.listFiles { old -> old.name.startsWith("typing-") }?.forEach { it.deleteRecursively() }
        val half = File(c.noBackupFilesDir, "typing-half").apply { mkdirs() }
        for (name in files) c.assets.open("typing/$name").use { from -> File(half, name).outputStream().use { from.copyTo(it) } }
        return to.takeIf { half.renameTo(it) }
    }

    /** One that does not answer is ended, and [answer] starts another. A long text may take longer. */
    private val ends = Executors.newSingleThreadScheduledExecutor()
    private const val WAIT = 20L

    private fun ask(helper: Process, line: JSONObject): String {
        val asked = line.toString() + "\n"
        val end = ends.schedule({ helper.destroyForcibly() }, WAIT + asked.length / 100, TimeUnit.SECONDS)
        try {
            helper.outputStream.apply { write(asked.toByteArray()); flush() }
            return reader(helper).readLine() ?: throw EOFException()
        } finally { end.cancel(false) }
    }

    private var reads: Pair<Process, BufferedReader>? = null
    private fun reader(helper: Process) =
        reads?.takeIf { it.first === helper }?.second ?: helper.inputStream.bufferedReader().also { reads = helper to it }
}
