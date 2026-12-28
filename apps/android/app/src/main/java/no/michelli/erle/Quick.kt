package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.TextView

/** Beside the number: one fix, as it will read. One press and it is in the field, with the keyboard still there. */
@SuppressLint("ViewConstructor")
class Quick(c: Context, take: (Find, String) -> Unit, keep: (Find) -> Unit) : LinearLayout(c) {
    private val why = Look.label(TextView(c), 13f, Look.faint(c))
    private val words = Look.label(TextView(c), 17f, Look.ink(c))
    private val answer = LinearLayout(c)
    private var on: Find? = null

    init {
        fun dp(n: Float) = Look.dp(c, n)
        gravity = Gravity.CENTER_VERTICAL
        background = GradientDrawable().apply { cornerRadius = dp(HIGH / 2).toFloat(); setColor(Look.float(c)); setStroke(dp(1f), Look.rule(c)) }
        for (line in listOf(why, words)) {
            line.isSingleLine = true
            line.includeFontPadding = false
            line.ellipsize = TextUtils.TruncateAt.END
            line.maxWidth = dp(200f)
            answer.addView(line)
        }
        answer.orientation = VERTICAL
        answer.gravity = Gravity.CENTER_VERTICAL
        answer.minimumWidth = dp(64f)
        answer.setPadding(dp(20f), 0, dp(4f), 0)
        answer.setOnClickListener { on?.let { take(it, it.offers[0]) } }
        addView(answer, LayoutParams(WRAP_CONTENT, dp(HIGH)))
        addView(Look.sign(c, R.drawable.ic_close, "Dismiss") { on?.let(keep) }.apply { imageTintList = ColorStateList.valueOf(Look.faint(c)) },
            LayoutParams(dp(HIGH), dp(HIGH)))
    }

    /** How wide it is with [find] in it. */
    fun offer(find: Find): Int {
        on = find
        why.text = reason(find)
        words.text = find.offers[0]
        answer.contentDescription = "Fix: ${find.offers[0]}"
        measure(MeasureSpec.UNSPECIFIED, MeasureSpec.UNSPECIFIED)
        return measuredWidth
    }

    companion object {
        const val HIGH = 48f

        /** The first with one answer to it. One with several is chosen on the strip, and a word to leave out has nothing to show. */
        fun of(finds: List<Find>): Find? = finds.firstOrNull { it.to == null && it.offers.size == 1 && it.offers[0].isNotBlank() }

        /** A word or two. The rules explain themselves in sentences. */
        fun reason(find: Find) = when {
            find.why.length in 1..Strip.SHORT -> find.why
            find.slip == Slip.SPELLING -> "Spelling"
            find.slip == Slip.GRAMMAR -> "Grammar"
            find.slip == Slip.MARKS -> "Punctuation"
            else -> "Editor"
        }
    }
}
