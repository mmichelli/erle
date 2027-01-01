package no.michelli.erle

import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Rect
import android.graphics.RectF
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.text.InputType
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.*
import android.view.accessibility.AccessibilityWindowInfo

/** The field somebody is typing in, in any app. [at] is the cursor, [keys] the keyboard if it is up. */
data class Field(val app: String, val id: String, val box: Box, val text: String, val at: Int, val keys: Box?, val buttons: List<Box>,
                 /** Where what is selected begins, or the cursor. */
                 val from: Int = at,
                 /** How often something has scrolled. A field that scrolls inside itself reads the same, and its letters stand elsewhere. */
                 val moved: Int = 0)

/**
 * Reads the field with the caret, and writes in it, in whatever app.
 *
 * An app drawn over another app cannot reach into it; an accessibility service can. It reads
 * that one field and only while the floating control is on. Never one that holds a password, and
 * never Erle's own. What it reads is checked on this phone and kept nowhere.
 */
class Inserter : AccessibilityService() {

    /** How the words can be got into the field. */
    enum class Way { PASTE, REWRITE, NONE }

    companion object {
        @Volatile private var live: Inserter? = null

        fun running() = live != null

        /** What may draw over the keyboard, which an app may not. */
        val over: Context? get() = live

        /** Told of the field whenever it or its text changes, off the main thread. Nothing is read without it. */
        @Volatile var onField: ((Field?) -> Unit)? = null
            set(to) { field = to; live?.soon() }

        /** At the cursor of the focused field. False if there is none that takes it. */
        fun insert(text: String): Boolean = live?.put(text) ?: false

        /**
         * Put [offer] where [find] stands, if the field still reads [text]. [done] is told what it reads then, or null.
         * The letters of it that are [chosen] are selected, to be typed over.
         */
        fun fix(text: String, find: Find, offer: String, chosen: IntRange? = null, done: (String?) -> Unit) = write(text, find.start, find.end, offer, done, chosen)

        /** Make a field that reads [text] read [was] again. */
        fun back(text: String, was: String, done: (String?) -> Unit) {
            val (from, to, put) = Sheet.change(text, was) ?: return done(null)
            write(text, from, to, put, done)
        }

        private fun write(text: String, from: Int, to: Int, put: String, done: (String?) -> Unit, chosen: IntRange? = null) {
            val on = live ?: return done(null)
            on.eyes.post { done(on.write(text, from, to, put, chosen)) }
        }

        /** Where the cursor goes when what stood from [from] to [to] has become [long] letters: after the word it was in, and else it stays in its words. */
        fun after(at: Int, from: Int, to: Int, long: Int) = if (at >= to) at + long - (to - from) else if (at > from) from + long else at.coerceAtLeast(0)

        /** Where the words of [finds] stand on the screen in the field that reads [text], with the cursor at [at]. Null if it does not say. */
        fun where(text: String, finds: List<Find>, at: Int, done: (Underlines.Seen?) -> Unit) {
            val on = live ?: return done(null)
            on.eyes.post { done(on.where(text, finds, at)) }
        }

        /**
         * What is written in a field, which is not its placeholder. An empty box reports its hint
         * as its text, and apps are careless about saying so.
         */
        fun written(now: String, hint: String?, showingHint: Boolean) = if (showingHint || now == hint) "" else now

        /** What a field that takes no paste should hold once the words are in it. */
        fun joined(now: String, hint: String?, showingHint: Boolean, text: String): String {
            val written = written(now, hint, showingHint)
            return when {
                written.isEmpty() -> text
                written.endsWith(" ") -> written + text
                else -> "$written $text"
            }
        }

        /** [text] with a space before or after it where it would run into the words at the cursor. */
        fun spaced(now: String, from: Int, to: Int, text: String): String {
            val before = now.getOrNull(minOf(from, to) - 1)?.takeUnless { it.isWhitespace() || it in "([\"'“‘" }
            val after = now.getOrNull(maxOf(from, to))?.takeIf { it.isLetterOrDigit() }
            return (if (before != null) " " else "") + text + (if (after != null) " " else "")
        }

        /** Pasting first: only the app knows where its cursor is and which of its text is a placeholder. */
        fun way(editable: Boolean, pasteable: Boolean): Way = when {
            !editable -> Way.NONE
            pasteable -> Way.PASTE
            else -> Way.REWRITE
        }

        /** Whether it holds a password. One that is being shown says so only in its [type]. */
        fun secret(password: Boolean, type: Int): Boolean {
            val variation = type and InputType.TYPE_MASK_VARIATION
            return password || when (type and InputType.TYPE_MASK_CLASS) {
                InputType.TYPE_CLASS_TEXT -> variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                    variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
                InputType.TYPE_CLASS_NUMBER -> variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD
                else -> false
            }
        }

        private const val SEEN = 400        // views looked through for buttons
        private const val PAGE = 2000       // and in a page, for the field
        private const val WIDE = 200f       // dp: what is wider is a row of a list, not a button
    }

    /** Asking another app takes as long as it takes, so it is not done where the screen is drawn. */
    private val thread = HandlerThread("field").apply { start() }
    private val eyes = Handler(thread.looper)
    private val looking = Runnable { look() }
    private var last: Field? = null

    /** The field with the caret in a web page, where Android's own answer is the page and not the field. */
    @Volatile private var inPage: AccessibilityNodeInfo? = null
    private var asked = 0

    override fun onServiceConnected() { live = this; soon(); Bubble.ready(this) }
    override fun onDestroy() { live = null; onField?.invoke(null); thread.quitSafely(); super.onDestroy() }
    override fun onInterrupt() {}
    override fun onAccessibilityEvent(e: AccessibilityEvent?) {
        if (e?.eventType == AccessibilityEvent.TYPE_VIEW_SCROLLED) moved++
        soon()
    }

    /** How often something has scrolled: the letters of a field may stand elsewhere after it. */
    @Volatile private var moved = 0

    private fun soon() { eyes.removeCallbacks(looking); eyes.post(looking) }

    private fun focused(): AccessibilityNodeInfo? = try {
        val told = findFocus(FOCUS_INPUT)
        (if (page(told)) within(told!!) else told)
            ?.takeIf { it.isEditable && it.packageName != packageName && !secret(it.isPassword, it.inputType) }
    } catch (e: Exception) { null }

    private fun page(node: AccessibilityNodeInfo?) = node?.className == "android.webkit.WebView"

    private fun within(page: AccessibilityNodeInfo): AccessibilityNodeInfo? {
        inPage?.takeIf { it.windowId == page.windowId && it.refresh() && it.isFocused }?.let { return it }
        inPage = through(page, PAGE).firstOrNull { it.isFocused && it.isEditable }
        return inPage
    }

    /** What is in [root], the nearest first, and no more than [most] of it. */
    private fun through(root: AccessibilityNodeInfo?, most: Int) = sequence {
        val next = ArrayDeque(listOfNotNull(root))
        var seen = 0
        while (next.isNotEmpty() && seen++ < most) {
            val node = next.removeFirst()
            if (!node.isVisibleToUser) continue
            yield(node)
            for (i in 0 until node.childCount) node.getChild(i)?.let { next += it }
        }
    }

    private fun read(node: AccessibilityNodeInfo) = written(node.text?.toString() ?: "", node.hintText?.toString(), node.isShowingHintText)

    private fun look() {
        val told = onField ?: return
        val node = focused()
        // A browser begins to tell what is in a page when it is first asked, and not at once.
        if (node != null) asked = 0 else if (page(findFocus(FOCUS_INPUT)) && asked++ < 4) eyes.postDelayed(looking, 300)
        last = node?.let {
            val app = it.packageName?.toString() ?: ""
            val box = box(it)
            val id = "$app ${it.windowId} ${it.viewIdResourceName ?: it.hashCode()}"
            val was = last?.takeIf { old -> old.id == id && old.box == box }
            Field(app, id, box, read(it), it.textSelectionEnd, keyboard(), was?.buttons ?: buttons(it), it.textSelectionStart, moved)
        }
        told(last)
    }

    private fun box(node: AccessibilityNodeInfo) = Rect().also { node.getBoundsInScreen(it) }.box()
    private fun Rect.box() = Box(left, top, right, bottom)

    private fun keyboard(): Box? = windows.firstOrNull { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }
        ?.let { window -> Rect().also { window.getBoundsInScreen(it) }.box().takeIf { it.height > 0 } }

    private fun buttons(field: AccessibilityNodeInfo): List<Box> {
        val wide = Look.dp(this, WIDE)
        return through(field.window?.root, SEEN).filter { it.isClickable && !it.isEditable }.map(::box).filter { it.width < wide }.toList()
    }

    private fun where(text: String, finds: List<Find>, at: Int): Underlines.Seen? {
        val node = focused()?.takeIf { read(it) == text && EXTRA_DATA_TEXT_CHARACTER_LOCATION_KEY in it.availableExtraData } ?: return null
        val field = box(node)
        /** Where each of these letters stands, or null for one the field says is not in view. */
        fun letters(from: Int, long: Int): List<Box?> {
            val asked = Bundle().apply {
                putInt(EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_START_INDEX, from)
                putInt(EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_LENGTH, long)
            }
            if (long <= 0 || !node.refreshWithExtraData(EXTRA_DATA_TEXT_CHARACTER_LOCATION_KEY, asked)) return emptyList()
            @Suppress("DEPRECATION") val all = node.extras.getParcelableArray(EXTRA_DATA_TEXT_CHARACTER_LOCATION_KEY).orEmpty()
            return all.map { (it as? RectF)?.let { r -> Box(r.left.toInt(), r.top.toInt(), r.right.toInt(), r.bottom.toInt()) } }
        }
        val words = finds.flatMap { find -> Underlines.lines(letters(find.from, find.until - find.from).filterNotNull(), field).map { find to it } }
        fun inView(place: Int) = Underlines.inView(text, place, field) { letters(it, 1).firstOrNull() }
        return Underlines.Seen(field, words, inView(at), inView(text.length))
    }

    private fun put(text: String): Boolean {
        val node = focused() ?: return false
        val pasteable = node.actionList.any { it.id == ACTION_PASTE }
        return when (way(node.isEditable, pasteable)) {
            Way.NONE -> false
            Way.PASTE -> paste(node, spaced(read(node), node.textSelectionStart, node.textSelectionEnd, text))
            Way.REWRITE -> joined(node.text?.toString() ?: "", node.hintText?.toString(), node.isShowingHintText, text)
                .let { set(node, it, it.length) }
        }
    }

    /**
     * Hand the words to the app and let it do the inserting. They are left on the clipboard: what
     * was there cannot be read from the background, so it cannot be put back.
     */
    private fun paste(node: AccessibilityNodeInfo, text: String): Boolean {
        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Erle", text))
        return node.performAction(ACTION_PASTE)
    }

    private fun set(node: AccessibilityNodeInfo, text: String, at: Int): Boolean {
        val said = Bundle().apply { putCharSequence(ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text) }
        return node.performAction(ACTION_SET_TEXT, said).also { if (it) select(node, at, at) }
    }

    private fun select(node: AccessibilityNodeInfo, from: Int, to: Int) = node.performAction(ACTION_SET_SELECTION, Bundle().apply {
        putInt(ACTION_ARGUMENT_SELECTION_START_INT, from)
        putInt(ACTION_ARGUMENT_SELECTION_END_INT, to)
    })

    /** Change one stretch of the field, and leave the cursor in its words. What it reads then, or null if it would not. */
    private fun write(text: String, from: Int, to: Int, put: String, chosen: IntRange?): String? {
        val node = focused()?.takeIf { read(it) == text } ?: return null
        val want = text.replaceRange(from, to, put)
        val at = node.textSelectionEnd
        set(node, want, after(at, from, to, put.length))
        if (reads(node, want)) {
            if (chosen != null) select(node, from + chosen.first, from + chosen.last + 1)
            return want
        }
        // It takes no whole text. It may take a paste over the word.
        if (read(node) != text || put.isEmpty() || !select(node, from, to)) return null
        paste(node, put)
        return want.takeIf { reads(node, want) }
    }

    /** Some apps answer yes and do nothing, and some do it a moment later. */
    private fun reads(node: AccessibilityNodeInfo, want: String): Boolean {
        repeat(6) {
            if (node.refresh() && read(node) == want) return true
            Thread.sleep(30)
        }
        return false
    }
}
