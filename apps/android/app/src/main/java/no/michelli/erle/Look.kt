package no.michelli.erle

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.ImageButton
import android.widget.TextView
import androidx.core.content.ContextCompat
import androidx.core.content.res.ResourcesCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type

/**
 * What the app is made of.
 *
 * Near monochrome, and one hue. The hue appears in exactly one circumstance:
 * the microphone is open. Nothing else is tinted, so the one thing worth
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

    /** Working and not recording. The other hue, and the only other one. */
    fun calm(c: Context) = ContextCompat.getColor(c, R.color.calm)
    /** Nothing found. */
    fun good(c: Context) = ContextCompat.getColor(c, R.color.good)
    /** What lies over another app. */
    fun float(c: Context) = ContextCompat.getColor(c, R.color.lifted)
    fun onInk(c: Context) = ContextCompat.getColor(c, R.color.on_ink)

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

    /** A sign to press, as big as a thumb. */
    fun sign(c: Context, picture: Int, says: String, pressed: () -> Unit) = ImageButton(c).apply {
        setImageResource(picture)
        imageTintList = ColorStateList.valueOf(ink(c))
        val round = TypedValue().also { c.theme.resolveAttribute(android.R.attr.selectableItemBackgroundBorderless, it, true) }
        setBackgroundResource(round.resourceId)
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
