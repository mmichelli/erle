package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.widget.doAfterTextChanged

/** Over the page, where its signs are: what to find in it, and what to put there instead. */
@SuppressLint("ViewConstructor")
class Seek(c: Context, private val does: Does) : LinearLayout(c) {
    interface Does {
        /** What is looked for is another now. */
        fun sought()
        /** To the next one, or the one [before]. */
        fun next(before: Boolean)
        fun replace()
        fun replaceAll()
        fun close()
    }

    private fun dp(n: Float) = Look.dp(context, n)
    private val find = Look.field(c, "Find").apply {
        imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        doAfterTextChanged { does.sought() }
        setOnEditorActionListener { _, _, _ -> does.next(false); true }
    }
    private val put = Look.field(c, "Replace with").apply {
        imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        setOnEditorActionListener { _, _, _ -> does.replace(); true }
    }
    private val many = Look.label(TextView(c), 14f, Look.faint(c)).apply {
        fontFeatureSettings = "tnum"
        gravity = Gravity.CENTER
        setPadding(dp(8f), 0, dp(4f), 0)
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
    }
    private val capitals = Look.choice(c, "Same capitals") { turn(it) }
    private val word = Look.choice(c, "Whole word") { turn(it) }
    private val one = Look.answer(c, "Replace", Look.ink(c)) { does.replace() }
    private val all = Look.answer(c, "Replace all", Look.ink(c)) { does.replaceAll() }
    private val second = LinearLayout(c)
    private val third = LinearLayout(c)

    val what get() = find.text.toString()
    val instead get() = put.text.toString()
    val caps get() = capitals.isSelected
    val whole get() = word.isSelected

    /** The cursor is in the field for what to put there. */
    val replacing get() = put.hasFocus()

    init {
        orientation = VERTICAL
        setPadding(dp(24f), dp(4f), dp(12f), dp(8f))
        addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(find, LayoutParams(0, WRAP_CONTENT, 1f))
            addView(many)
            addView(Look.sign(c, R.drawable.ic_up, "The one before") { does.next(true) }, LayoutParams(dp(48f), dp(48f)))
            addView(Look.sign(c, R.drawable.ic_down, "The next") { does.next(false) }, LayoutParams(dp(48f), dp(48f)))
            addView(Look.sign(c, R.drawable.ic_close, "Close") { does.close() }, LayoutParams(dp(48f), dp(48f)))
        })
        addView(second)
        addView(third, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(8f) })
        for (row in listOf(second, third)) row.gravity = Gravity.CENTER_VERTICAL
    }

    /** With room for it the choices stand beside the rest. */
    fun lay(wide: Boolean) {
        for (row in listOf(second, third)) row.removeAllViews()
        second.addView(put, LayoutParams(0, WRAP_CONTENT, 1f))
        second.addView(one)
        second.addView(all)
        val to = if (wide) second else third
        to.addView(capitals, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = if (wide) dp(8f) else 0 })
        to.addView(word, LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8f) })
        third.visibility = if (wide) GONE else VISIBLE
    }

    fun turnCapitals() = turn(capitals)
    fun turnWhole() = turn(word)
    private fun turn(choice: View) { choice.isSelected = !choice.isSelected; does.sought() }

    /** It is open, for [words] if there are any, and to replace them if somebody asked for that. */
    fun begin(words: String, replace: Boolean): View {
        if (words.isNotEmpty() && words != what) find.setText(words)
        find.selectAll()
        return if (replace && what.isNotEmpty()) put else find
    }

    /** Which one it is at, of how many. */
    fun says(at: Int, of: Int) {
        many.text = if (what.isEmpty()) "" else if (of == 0) "None" else "${at + 1} of $of"
        for (button in listOf(one, all)) { button.isEnabled = of > 0; button.alpha = if (of > 0) 1f else .3f }
    }
}
