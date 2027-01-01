package no.michelli.erle

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.graphics.drawable.StateListDrawable
import android.text.InputType
import android.text.SpannableString
import android.text.Spanned
import android.text.TextPaint
import android.text.style.BackgroundColorSpan
import android.text.style.CharacterStyle
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.ImageButton
import android.widget.TextView
import androidx.core.content.ContextCompat
import androidx.core.content.res.ResourcesCompat
import androidx.core.graphics.ColorUtils
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type

/**
 * What the app is made of.
 *
 * Near monochrome, and one hue. The hue says one of two things, never both at
 * once: the microphone is open, or these words are on offer for those. What is
 * offered is put away while the microphone is open. Nothing else is tinted, so the one thing worth
 * knowing at arm's length in daylight is the one thing that is not grey. An
 * interface where four things are coloured is an interface where colour means
 * nothing.
 *
 * One face, shipped: Inter. The colours are design/tokens.css, by name.
 */
object Look {

    fun dp(c: Context, n: Float): Int = TypedValue.applyDimension(
        TypedValue.COMPLEX_UNIT_DIP, n, c.resources.displayMetrics).toInt()

    // ── the surface ─────────────────────────────────────────────────────────

    fun page(c: Context) = ContextCompat.getColor(c, R.color.page)
    fun ink(c: Context) = ContextCompat.getColor(c, R.color.ink)
    fun faint(c: Context) = ContextCompat.getColor(c, R.color.faint)
    fun rule(c: Context) = ContextCompat.getColor(c, R.color.rule)
    fun live(c: Context) = ContextCompat.getColor(c, R.color.live)

    /** Under words that are on offer, and under what could stand there. */
    fun tint(c: Context) = ContextCompat.getColor(c, R.color.tint)

    /** The same for a slip: a little of its colour in what lies over the app. */
    fun tint(c: Context, slip: Slip) = if (slip.calm) tint(c) else ColorUtils.blendARGB(float(c), slip(c, slip), .14f)

    /** Working and not recording. The other hue, and the only other one. */
    fun calm(c: Context) = ContextCompat.getColor(c, R.color.calm)
    /** Nothing found. */
    fun good(c: Context) = ContextCompat.getColor(c, R.color.good)
    /** What lies over another app. */
    fun float(c: Context) = ContextCompat.getColor(c, R.color.lifted)
    fun onInk(c: Context) = ContextCompat.getColor(c, R.color.on_ink)

    /** The wave under a slip, by its kind. */
    fun slip(c: Context, slip: Slip) = when (slip) {
        Slip.SPELLING -> ContextCompat.getColor(c, R.color.spelling)
        Slip.GRAMMAR -> ContextCompat.getColor(c, R.color.grammar)
        Slip.MARKS -> ContextCompat.getColor(c, R.color.marks)
        Slip.NONE, Slip.DOUBT, Slip.WHO -> faint(c)
    }

    /** [word] with some of its letters lit: in what is on offer, or in a word worth remembering. */
    fun lit(c: Context, word: String, letters: List<Int>, slip: Slip = Slip.NONE): CharSequence {
        if (letters.isEmpty()) return word
        return SpannableString(word).apply {
            for (at in letters) setSpan(Lit(if (slip.calm) live(c) else slip(c, slip)), at, word.offsetByCodePoints(at, 1), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }

    /** Under the finger the ground has this colour, and the letter is as the others are. */
    private class Lit(private val colour: Int) : CharacterStyle() {
        override fun updateDrawState(p: TextPaint) {
            p.isFakeBoldText = true
            if (p.drawableState?.contains(android.R.attr.state_pressed) != true) p.color = colour
        }
    }

    /** [words] with some of them [marked], on the ground of words on offer. */
    fun marked(c: Context, words: String, marked: IntRange): CharSequence = SpannableString(words).apply {
        if (!marked.isEmpty()) setSpan(BackgroundColorSpan(tint(c)), marked.first, marked.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }

    /** [strong] in ink, and what goes with it after that. */
    fun both(c: Context, strong: String, rest: String): CharSequence = SpannableString(listOf(strong, rest).filter { it.isNotEmpty() }.joinToString("   ")).apply {
        setSpan(StyleSpan(Typeface.BOLD), 0, strong.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        setSpan(ForegroundColorSpan(ink(c)), 0, strong.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }

    /** What is on offer, and what it is for, above it. */
    fun title(c: Context, words: String) = label(TextView(c), 14f, faint(c)).apply { text = words }

    // ── the voices ──────────────────────────────────────────────────────────

    /** The interface speaking. */
    fun hand(c: Context): Typeface? = ResourcesCompat.getFont(c, R.font.inter)

    /** Keep a screen clear of Android's own bars and of the keyboard. */
    fun clear(v: View, keyboard: (Boolean) -> Unit = {}) = ViewCompat.setOnApplyWindowInsetsListener(v) { on, all ->
        val edge = all.getInsets(Type.systemBars() or Type.displayCutout() or Type.ime())
        on.setPadding(edge.left, edge.top, edge.right, edge.bottom)
        keyboard(all.isVisible(Type.ime()))
        WindowInsetsCompat.CONSUMED
    }

    private fun themed(c: Context, what: Int) = TypedValue().also { c.theme.resolveAttribute(what, it, true) }.resourceId

    /** What a row looks like under the finger. */
    fun pressed(c: Context) = themed(c, android.R.attr.selectableItemBackground)

    /** A sign to press, as big as a thumb. */
    fun sign(c: Context, picture: Int, says: String, pressed: () -> Unit) = ImageButton(c).apply {
        setImageResource(picture)
        imageTintList = ColorStateList.valueOf(ink(c))
        setBackgroundResource(themed(c, android.R.attr.selectableItemBackgroundBorderless))
        contentDescription = says
        setOnClickListener { pressed() }
    }

    /** One of the answers on a strip: what could stand there, or an answer to it. */
    fun answer(c: Context, words: String, colour: Int, pressed: () -> Unit) = label(TextView(c), 17f, colour).apply {
        text = words
        gravity = Gravity.CENTER
        minHeight = dp(context, 48f)
        minWidth = dp(context, 48f)
        setPadding(dp(context, 12f), 0, dp(context, 12f), 0)
        setOnClickListener { pressed() }
    }

    /** What could stand in the text, looking as the words it is offered for do. Solid under the finger. */
    fun stand(c: Context, words: CharSequence, slip: Slip = Slip.NONE, pressed: () -> Unit) = label(TextView(c), 17f, ink(c)).apply {
        val line = if (slip.calm) live(c) else slip(c, slip)
        fun ground(fill: Int) = LayerDrawable(arrayOf(ColorDrawable(line), ColorDrawable(fill))).apply { setLayerInset(1, 0, 0, 0, dp(c, 2f)) }
        val down = intArrayOf(android.R.attr.state_pressed)
        text = words
        gravity = Gravity.CENTER_VERTICAL
        minHeight = dp(c, 48f)
        minWidth = dp(c, 64f)
        setPadding(dp(c, 12f), dp(c, 8f), dp(c, 12f), dp(c, 10f))
        background = StateListDrawable().apply { addState(down, ground(line)); addState(intArrayOf(), ground(tint(c, slip))) }
        setTextColor(ColorStateList(arrayOf(down, intArrayOf()), intArrayOf(onInk(c), ink(c))))
        setOnClickListener { pressed() }
    }

    /** One of several, of which one is chosen: it has an edge, and the one that is chosen has the tint. */
    fun choice(c: Context, words: String, pressed: (View) -> Unit) = label(TextView(c), 17f, ink(c)).apply {
        fun ground(fill: Int, edge: Int) = GradientDrawable().apply { cornerRadius = dp(c, 24f).toFloat(); setColor(fill); setStroke(dp(c, 1f), edge) }
        text = words
        gravity = Gravity.CENTER
        minHeight = dp(c, 48f)
        setPadding(dp(c, 16f), 0, dp(c, 16f), 0)
        background = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_selected), ground(tint(c), live(c)))
            addState(intArrayOf(), ground(float(c), rule(c)))
        }
        setOnClickListener { pressed(it) }
    }

    /** A field: a line to write on. */
    fun field(c: Context, says: String): EditText = EditText(c).apply {
        label(this, 17f, ink(c))
        hint = says
        setHintTextColor(faint(c))
        background = LayerDrawable(arrayOf(ColorDrawable(faint(c)), ColorDrawable(0))).apply { setLayerGravity(0, Gravity.BOTTOM); setLayerHeight(0, dp(c, 1f)) }
        minHeight = dp(c, 48f)
        setPadding(0, dp(c, 8f), 0, dp(c, 8f))
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
    }

    fun label(t: TextView, size: Float, colour: Int): TextView = t.apply {
        textSize = size
        setTextColor(colour)
        typeface = hand(context)
    }

    // ── the things you can press ────────────────────────────────────────────

    /**
     * One filled control per screen, in ink rather than in colour, because
     * colour is spoken for. Maximum contrast is a stronger accent than a hue
     * and it leaves the hue meaning exactly one thing.
     */
    fun loud(b: Button): Button = b.apply {
        isAllCaps = false
        typeface = hand(context)
        background = GradientDrawable().apply {
            cornerRadius = dp(context, 24f).toFloat()
            setColor(ink(context))
        }
        setTextColor(onInk(context))
        setPadding(dp(context, 24f), dp(context, 13f), dp(context, 24f), dp(context, 13f))
    }

    fun quiet(b: Button): Button = b.apply {
        isAllCaps = false
        typeface = hand(context)
        background = GradientDrawable().apply {
            cornerRadius = dp(context, 24f).toFloat()
            setStroke(dp(context, 1f), rule(context))
        }
        setTextColor(ink(context))
        setPadding(dp(context, 20f), dp(context, 13f), dp(context, 20f), dp(context, 13f))
    }
}
