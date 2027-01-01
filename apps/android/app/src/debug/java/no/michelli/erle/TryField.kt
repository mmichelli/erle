package no.michelli.erle

import android.app.Activity
import android.graphics.RectF
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_LENGTH
import android.view.accessibility.AccessibilityNodeInfo.EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_START_INDEX
import android.view.accessibility.AccessibilityNodeInfo.EXTRA_DATA_TEXT_CHARACTER_LOCATION_KEY
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView

/**
 * A field of four lines that scrolls inside itself, in a build for trying only. Erle never reads
 * its own fields, so this is opened in one build of the app (Erle Try) and read by the other.
 * `adb shell am start -n no.michelli.erle.beside/no.michelli.erle.TryField`, and with
 * `--ez unscrolled true` for the second kind.
 *
 * With `unscrolled` it says where its letters would be if it had not scrolled, and leaves out
 * those that would then be out of view: a stand-in for fields that answer so.
 */
class TryField : Activity() {
    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
        val unscrolled = intent.getBooleanExtra("unscrolled", false)
        val field = object : EditText(this) {
            override fun addExtraDataToAccessibilityNodeInfo(info: AccessibilityNodeInfo, key: String, asked: Bundle?) {
                super.addExtraDataToAccessibilityNodeInfo(info, key, asked)
                val lines = layout
                if (!unscrolled || key != EXTRA_DATA_TEXT_CHARACTER_LOCATION_KEY || asked == null || lines == null) return
                val from = asked.getInt(EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_START_INDEX)
                val at = IntArray(2).also(::getLocationOnScreen)
                val all = arrayOfNulls<RectF>(asked.getInt(EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_LENGTH))
                for (i in all.indices) {
                    val letter = from + i
                    if (letter >= text.length) continue
                    val line = lines.getLineForOffset(letter)
                    val left = lines.getPrimaryHorizontal(letter)
                    val right = if (text[letter] == '\n') left else if (lines.getLineForOffset(letter + 1) == line) lines.getPrimaryHorizontal(letter + 1) else lines.getLineRight(line)
                    val top = totalPaddingTop + lines.getLineTop(line)
                    val foot = totalPaddingTop + lines.getLineBottom(line)
                    if (foot <= height) all[i] = RectF(at[0] + totalPaddingLeft + left, (at[1] + top).toFloat(), at[0] + totalPaddingLeft + right, (at[1] + foot).toFloat())
                }
                info.extras.putParcelableArray(key, all)
            }
        }.apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            minLines = 1
            maxLines = 4
            textSize = 20f
            gravity = Gravity.TOP
            hint = "Write here"
            intent.getStringExtra("text")?.let { setText(it); setSelection(it.length) }
        }
        val label = TextView(this).apply { text = if (unscrolled) "A field that says where its letters would be if it had not scrolled" else "A field of four lines"; textSize = 14f }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 420, 48, 0)
            addView(label)
            addView(field, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
            addView(TextView(context).apply { text = "What is under the field"; textSize = 14f })
        })
        field.requestFocus()
    }
}
