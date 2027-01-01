package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.ViewGroup
import android.view.WindowInsets
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.WindowInsetsControllerCompat
import java.io.ByteArrayInputStream
import java.io.File
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

/**
 * One note, on the page that is written in Blood: Penpal's editor with Erle's seam in it
 * (`apps/blood/web`), the same on every screen. It is all in the app, and it has no network of
 * its own: every request is answered from the app or not at all. What it wants it asks in lines,
 * and [Lines] answers them. `docs/blood.md` says why.
 *
 * [Page] is the page in Kotlin, and stays until this one does all of `spec/parity.md`.
 */
class Blood : AppCompatActivity() {
    companion object {
        private const val NAME = "name"
        private const val FIND = "find"
        private const val LINE = "line"
        /** No such address exists or can exist. */
        private const val HOME = "https://erle.invalid/"
        private const val ASSET = "page/index.html"

        /** Whether a note opens here: in the app that stands beside the real one, or when "New page" is on. Never if the app was built without the page. */
        fun chosen(c: Context) = (BuildConfig.BESIDE || Config.newPage(c)) && built(c)

        /** The app carries the page. */
        fun built(c: Context) = try { c.assets.open(ASSET).close(); true } catch (e: Exception) { false }

        /** The page for this note: this one or the one in Kotlin. Only that one opens at what was looked for. */
        fun open(c: Context, name: String, find: String? = null, line: String? = null): Intent =
            if (chosen(c)) Intent(c, Blood::class.java).putExtra(NAME, name).putExtra(FIND, find).putExtra(LINE, line) else Page.of(c, name, find, line)

        /**
         * What the page is given before it loads: a name no other page had, the note's name, and
         * the word the note was found by with the line it was shown in (empty when it was not
         * looked for). It stands in a script, so nothing in it can end one.
         */
        fun note(seed: String, name: String, find: String?, line: String?): String =
            JSONArray().put(seed).put(name).put(find ?: "").put(line ?: "").toString().replace("<", "\\u003c")
    }

    private val ui = Handler(Looper.getMainLooper())
    private lateinit var name: String
    private var find: String? = null
    private var line: String? = null
    private lateinit var page: WebView
    private lateinit var desk: Lines
    private val began = SystemClock.elapsedRealtime()
    /** The page has asked for its note's words to be checked: they are on it. */
    @Volatile private var opened = false
    @Volatile private var front = false

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        name = intent.getStringExtra(NAME)!!
        // Only the first time: a page that Android starts again is where it was left.
        find = intent.getStringExtra(FIND).takeIf { b == null }
        line = intent.getStringExtra(LINE).takeIf { b == null }
        desk = Lines(this, mic = listens()) { line -> ui.post { say(line) } }
        if (BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)
        page = WebView(this)
        page.setBackgroundColor(Look.page(this))
        page.settings.apply {
            javaScriptEnabled = true
            // The note is the shelf's. The page keeps nothing, and reaches nothing.
            domStorageEnabled = false
            blockNetworkLoads = true
            allowFileAccess = false
            allowContentAccess = false
            cacheMode = WebSettings.LOAD_NO_CACHE
            setSupportZoom(false)
        }
        page.addJavascriptInterface(Door(), "erle")
        page.webViewClient = FromTheApp()
        // The page closes itself when Back has nothing left to close.
        page.webChromeClient = object : WebChromeClient() { override fun onCloseWindow(window: WebView) = finish() }
        // The page stays clear of Android's own bars, and of the keyboard. Before Android 15 the window does that by itself.
        val room = FrameLayout(this)
        room.addView(page)
        if (Build.VERSION.SDK_INT >= 35) room.setOnApplyWindowInsetsListener { view, all ->
            val taken = all.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
            view.setPadding(taken.left, taken.top, taken.right, taken.bottom)
            WindowInsets.CONSUMED
        }
        setContentView(room)
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) { override fun handleOnBackPressed() = back() })
        Shelf.opened(this, name)
        page.loadUrl(HOME)
    }

    /** A line for the page. */
    private fun say(line: String, heard: ((String) -> Unit)? = null) {
        if (!isDestroyed) page.evaluateJavascript("window.erleSaid?(erleSaid(${JSONObject.quote(line)}),1):0", heard)
    }

    /**
     * What listens when the page's button for speaking is pressed: the recorder. Without leave to
     * use the microphone Android is asked for it, and the page is told why nothing is heard yet.
     *
     * A debug build can be told to do without a microphone, for an emulator that has none: a file
     * `stand-in` among the app's own, which reads `phone` (the phone's own speech hears one fixed
     * sentence) or `later` (nobody hears, so it is kept). All but the microphone and the recogniser
     * is then as on a phone.
     */
    private fun listens(): Listens {
        val told = if (BuildConfig.DEBUG) try { File(filesDir, "stand-in").readText().trim() } catch (e: Exception) { null } else null
        if (told != null) {
            Shelf.ears = Shelf.Hearer({ told == "phone" }, { _, _ -> "the list goes out on friday" })
            return StandIn().apply { level = 0.6f }
        }
        return object : Listens by Microphone {
            override fun cannot(c: Context) = Microphone.cannot(c).also { if (!Mic.allowed(c)) ui.post { Mic.ask(this@Blood) } }
        }
    }

    /** The microphone was allowed: the button is pressed again for whoever pressed it. Refused for good, the way to it is shown. */
    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) say("{\"key\": \"speak\"}") else Mic.refused(this)
    }

    /** Back closes what is open on the page, and then the page, which hands over what was typed first. A page that never came is closed here. */
    private fun back() = say("{\"key\": \"back\"}") { if (it != "1") finish() }

    private val told: () -> Unit = {
        // Deleted on the laptop: the page says so and stays, with what is written on it.
        desk.look()
    }

    override fun onResume() {
        super.onResume()
        front = true
        desk.shown = true
        Bubble.here(true)
        Shelf.told += told
    }

    override fun onPause() {
        front = false
        desk.shown = false
        Bubble.here(false)
        Shelf.told -= told
        Shelf.settle(this)
        Shelf.send(this)
        super.onPause()
    }

    /** Light or dark changed, or the phone was turned: the page is the same page, with its Undo. Only what is round it is coloured again. */
    override fun onConfigurationChanged(now: Configuration) {
        super.onConfigurationChanged(now)
        val ground = Look.page(this)
        page.setBackgroundColor(ground)
        window.decorView.setBackgroundColor(ground)
        @Suppress("DEPRECATION")
        window.statusBarColor = ground
        val day = resources.getBoolean(R.bool.day)
        WindowInsetsControllerCompat(window, window.decorView).apply { isAppearanceLightStatusBars = day; isAppearanceLightNavigationBars = day }
    }

    override fun onDestroy() {
        ui.removeCallbacksAndMessages(null)
        desk.close()
        (page.parent as? ViewGroup)?.removeView(page)
        page.destroy()
        super.onDestroy()
    }

    /** What the page can ask of the app: one line at a time. */
    private inner class Door {
        @JavascriptInterface fun line(line: String) {
            if (!opened && "\"check\"" in line) {
                opened = true
                if (BuildConfig.DEBUG) Log.d("Erle", "the note was on the page ${SystemClock.elapsedRealtime() - began} ms after it was opened")
            }
            desk.ask(line)
            // The last thing typed, handed over as the app goes to the back: nothing on the page will ask for it to be sent.
            if (!front && "\"write\"" in line) ui.post { Shelf.send(applicationContext) }
        }
    }

    /** The page comes from the app, and nothing comes from anywhere else. */
    private inner class FromTheApp : WebViewClient() {
        override fun shouldInterceptRequest(view: WebView, asked: WebResourceRequest): WebResourceResponse {
            if (asked.url.toString() != HOME) return WebResourceResponse("text/plain", "utf-8", 404, "Not here", null, ByteArrayInputStream(ByteArray(0)))
            // Which note it is for, and a name no other page had: what it hands over is named after it.
            val note = note(UUID.randomUUID().toString().take(13), name, find, line)
            val whole = assets.open(ASSET).use { it.readBytes() }.decodeToString()
                .replaceFirst("<meta charset=\"utf-8\">", "<meta charset=\"utf-8\">\n<script>window.erleNote=$note</script>")
            return WebResourceResponse("text/html", "utf-8", ByteArrayInputStream(whole.toByteArray()))
        }

        /** Nothing on the page leads anywhere else. */
        override fun shouldOverrideUrlLoading(view: WebView, asked: WebResourceRequest) = asked.url.toString() != HOME
    }
}
