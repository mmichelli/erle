package no.michelli.erle

import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Bundle
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo

/**
 * Puts text into whatever field is focused, in whatever app.
 *
 * This is the piece that lets a floating button do what only a keyboard could
 * otherwise do. An app drawn over another app can be tapped, but it cannot
 * reach into the other app's views; an accessibility service can, because
 * filling in a field on someone's behalf is what accessibility services are
 * for.
 *
 * It reports no text, ever. Where the field will take a paste it reads none
 * either: the words are handed over and the app inserts them itself, which is
 * both the private way and the correct one, since only the app knows where
 * its cursor is and which of its text is a placeholder it drew. Fields that
 * refuse a paste are read and written back, and that path is the one that has
 * to guess.
 *
 * The one thing it answers about the focused view is whether it can be typed
 * into, so the button can follow the cursor instead of sitting over everything
 * all day. What is in the field stays in the field.
 */
class Inserter : AccessibilityService() {

    /** How the words can be got into the field. */
    enum class Way { PASTE, REWRITE, NONE }

    companion object {
        @Volatile private var live: Inserter? = null

        fun running() = live != null

        /** Append to the focused field. False if there is nothing focused. */
        fun insert(text: String): Boolean = live?.put(text) ?: false

        /** Is there something to type into right now? */
        @Volatile var focused = false
            private set

        /** Told when that changes, so the button can appear and go away. */
        @Volatile var onFocus: ((Boolean) -> Unit)? = null

        /**
         * What the field should hold once the words are in it.
         *
         * Appended, because someone dictating into a half-written message
         * means to add to it. The difficulty is entirely in deciding what
         * counts as already written.
         *
         * A placeholder does not. An empty box reports its hint as its text,
         * and [showingHint] is meant to say so, but apps are careless with it:
         * a text message came back beginning "Message" because that app left
         * the flag false and reported the hint anyway. Comparing the text
         * against the hint catches it without trusting anyone.
         *
         * Someone who has genuinely typed the hint word and more keeps it:
         * only an exact match is a placeholder.
         */
        fun joined(now: String, hint: String?, showingHint: Boolean, text: String): String {
            val written = if (showingHint || (hint != null && now == hint)) "" else now
            return when {
                written.isEmpty() -> text
                written.endsWith(" ") -> written + text
                else -> "$written $text"
            }
        }

        /**
         * Which way to use, given what the field says it can do.
         *
         * Pasting first, wherever it is offered. The app puts the words at the
         * cursor and clears its own placeholder, which is the whole point:
         * only the app knows which of its text is a placeholder, and asking it
         * is more reliable than any amount of guessing from out here.
         *
         * [joined] is the fallback for fields that will not take a paste, and
         * it is where "Message" got in front of a sentence.
         */
        fun way(editable: Boolean, pasteable: Boolean): Way = when {
            !editable -> Way.NONE
            pasteable -> Way.PASTE
            else -> Way.REWRITE
        }

        private fun note(now: Boolean) {
            if (now == focused) return
            focused = now
            onFocus?.invoke(now)
        }
    }

    override fun onServiceConnected() {
        live = this
        look()
        // Said even if it is no different: whether anybody is watching is itself news.
        onFocus?.invoke(focused)
    }
    override fun onDestroy() { live = null; note(false); super.onDestroy() }
    override fun onInterrupt() {}

    /**
     * The only thing this reads, and it is one boolean.
     *
     * Not the text, not the field's name, not which app it belongs to. Whether
     * the thing with focus can be typed into, which is the question the button
     * needs answered to know if it is any use here.
     */
    override fun onAccessibilityEvent(e: AccessibilityEvent?) = look()

    private fun look() {
        val node = try { findFocus(AccessibilityNodeInfo.FOCUS_INPUT) } catch (x: Exception) { null }
        note(node?.isEditable == true)
    }

    private fun put(text: String): Boolean {
        val node: AccessibilityNodeInfo =
            findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return false
        val pasteable = node.actionList.any {
            it.id == AccessibilityNodeInfo.ACTION_PASTE
        }
        return when (way(node.isEditable, pasteable)) {
            Way.NONE -> false
            Way.PASTE -> paste(node, text)
            Way.REWRITE -> rewrite(node, text)
        }
    }

    /**
     * Hand the words to the app and let it do the inserting.
     *
     * Nothing is read. The app knows where its cursor is and whether what it
     * is showing is a placeholder, so it clears the placeholder itself and
     * puts the words where the cursor was rather than at the end.
     *
     * The words are left on the clipboard afterwards rather than the previous
     * contents put back. Restoring means reading the clipboard, which an app
     * that is not in the foreground is not allowed to do, so the choice is
     * between leaving the words there and leaving nothing there. The words are
     * the more useful of the two: if the paste went somewhere unexpected, one
     * long press puts it right.
     */
    private fun paste(node: AccessibilityNodeInfo, text: String): Boolean {
        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
            .setPrimaryClip(ClipData.newPlainText("Erle", text))
        return node.performAction(AccessibilityNodeInfo.ACTION_PASTE)
    }

    /**
     * Read what is there, add to it, write it back.
     *
     * For fields that will not take a paste. This is the path that has to
     * decide what counts as already written, which is why [joined] exists.
     */
    private fun rewrite(node: AccessibilityNodeInfo, text: String): Boolean {
        val joined = joined(node.text?.toString() ?: "",
                            node.hintText?.toString(),
                            node.isShowingHintText,
                            text)
        val args = Bundle().apply {
            putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, joined)
        }
        val ok = node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
        if (ok) {
            // Cursor to the end, or the next thing typed lands in the middle.
            val end = joined.length
            node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply {
                putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, end)
                putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, end)
            })
        }
        return ok
    }
}
