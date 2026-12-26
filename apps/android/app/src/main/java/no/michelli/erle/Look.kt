package no.michelli.erle

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.widget.Button
import android.widget.TextView
import androidx.core.content.ContextCompat
import androidx.core.content.res.ResourcesCompat

/**
 * What the app is made of.
 *
 * Near monochrome, and one hue. The hue appears in exactly one circumstance:
 * the microphone is open. Nothing else is tinted, so the one thing worth
 * knowing at arm's length in daylight is the one thing that is not grey. An
 * interface where four things are coloured is an interface where colour means
 * nothing.
 *
 * Two faces, both shipped, the same as the design page's: Inter for what is read and pressed,
 * Space Grotesk for a heading. The colours are design/tokens.css, by name.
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
    fun onInk(c: Context) = ContextCompat.getColor(c, R.color.on_ink)

    // ── the voices ──────────────────────────────────────────────────────────

    /** The interface speaking. */
    fun hand(c: Context): Typeface? = ResourcesCompat.getFont(c, R.font.inter)

    /** A heading. */
    fun voice(c: Context): Typeface? = ResourcesCompat.getFont(c, R.font.space_grotesk_bold)

    fun label(t: TextView, size: Float, colour: Int): TextView = t.apply {
        textSize = size
        setTextColor(colour)
        typeface = hand(context)
    }

    fun heading(t: TextView, size: Float): TextView = t.apply {
        textSize = size
        setTextColor(ink(context))
        typeface = voice(context)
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
