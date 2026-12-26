package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.provider.Settings
import android.util.AttributeSet
import android.view.View
import kotlin.math.min

/**
 * The ring: whether it is listening, and whether it hears you, without a word to read.
 *
 * Its thickness is the microphone and the pattern travels, so it moves while you speak and is a
 * plain circle when you do not. Blue while the microphone is open and never otherwise; an arc
 * going round while the laptop works; a dot when nothing answered.
 */
class Halo @JvmOverloads constructor(c: Context, attrs: AttributeSet? = null)
    : View(c, attrs) {

    enum class Mood { WAITING, LISTENING, WORKING, GONE }

    companion object {

        const val POINTS = 96
        const val RIM = 0xFFF4F2ED.toInt()       // the edge, over anybody's app
        const val RESTING = 0.42f
        const val SETTLE = 700f                  // ms from finished to resting
        const val MOVE = 260f                    // ms from one state to the next
        const val ROUND = 2600f                  // ms for the working arc to go round

        fun clock(s: Int) = "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
    }

    private val LIVE get() = Look.live(context)
    private val COLD get() = Look.faint(context)
    private val CALM get() = Look.calm(context)
    private val INK get() = Look.ink(context)
    // Working is not coloured. Colour means the microphone is open.
    private val BUSY get() = Look.faint(context)

    private var mood = Mood.WAITING
    private val levels = FloatArray(POINTS)
    private var head = 0
    private var phase = 0f
    private var settled = 0f
    private var last = 0L
    private var was = Mood.WAITING       // where the current move came from
    private var shift = 1f               // and how far through it is

    /** How long the recording has been going. Drawn in the middle, if anybody says. */
    var seconds: Int? = null

    /** Wear the marker face whatever the size, rather than deciding by it. */
    var solid = false

    /**
     * Arrive at the state being drawn instead of easing into it.
     *
     * For the home screen widget, which is not a view on a screen but a
     * picture taken of one. It builds a new Halo for every frame it pushes, so
     * a change that eases over a quarter second was permanently on its first
     * frame: every picture showed the colour it was moving away from, and the
     * widget never once looked like it was listening.
     *
     * A still picture has no time to move through. It starts where the
     * animation would have ended.
     */
    var snap = false

    /** Too small for a number to be readable, so none is drawn. */
    private val terse get() = min(width, height) < Look.dp(context, 92f)

    /**
     * Too small to be an instrument at all, so it is a marker instead.
     *
     * The floating button at rest is a third of its working size. A ring at
     * that size is a hairline at forty per cent over somebody else's app,
     * which is a rumour rather than a control. Below this it is a filled disc
     * you can find and hit; above it, it is the ring.
     *
     * Set at fifty six rather than the ninety two above, because the button
     * while listening is eighty eight and that has to be the wave.
     */
    private val tiny get() = min(width, height) < Look.dp(context, 56f)

    private val ink = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val type = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val box = RectF()

    private val still: Boolean by lazy {
        Settings.Global.getFloat(
            context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }

    /**
     * Change state, over a quarter of a second rather than between frames.
     *
     * Every one of these was a hard cut: grey to blue with nothing in
     * between, and on the floating button the window snapping from a third of
     * its size to full at the same instant the drawing changed shape. A cut
     * reads as a redraw. A move reads as the same object doing something else,
     * which is what it is.
     */
    fun mood(next: Mood) {
        if (next == mood) return
        if (next == Mood.WAITING && mood != Mood.GONE) settled = 1f
        was = mood
        mood = next
        // A picture cannot ease. See [snap].
        shift = if (snap) 1f else 0f
        if (snap) was = next
        if (next == Mood.GONE) java.util.Arrays.fill(levels, 0f)
        if (next == Mood.LISTENING) { java.util.Arrays.fill(levels, 0f); head = 0 }
        last = 0L
        invalidate()
    }

    /** The colour a state is drawn in, so a change can be moved through. */
    private fun hueOf(m: Mood) = when (m) {
        Mood.WORKING -> BUSY
        Mood.GONE -> COLD
        Mood.LISTENING -> LIVE
        // Its own colour, and it does not cool back through the live one.
        // The afterglow meant that for a few seconds after every recording
        // the ring sat there in the live colour, and that has to mean the microphone is
        // open or it means nothing at all.
        Mood.WAITING -> CALM
    }

    /** Slow at both ends, so it starts and stops rather than jerking. */
    private fun eased(t: Float) = t * t * (3f - 2f * t)

    /** How loud it is right now, nought to one, read from the recorder. */
    fun hear(level: Float) {
        if (mood != Mood.LISTENING) return
        head = (head + 1) % POINTS
        levels[head] = level.coerceIn(0f, 1f)
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val now = android.os.SystemClock.uptimeMillis()
        val step = if (last == 0L) 16f else (now - last).coerceAtMost(64L).toFloat()
        last = now

        val cx = width / 2f
        val cy = height / 2f
        val span = min(width, height) / 2f

        if (shift < 1f) shift = (shift + step / MOVE).coerceAtMost(1f)
        val moved = eased(shift)
        val colour = blend(hueOf(was), hueOf(mood), moved)

        // A band rather than a line. The floating button grows from a third of
        // its size to full over the same quarter second, so a hard threshold
        // means the drawing changes shape partway through the movement, which
        // is the pop this is here to remove.
        //
        // [solid] forces it, whatever the size. That is how the home screen
        // widget wears the same face as the button rather than a bare ring:
        // the fill, the white edge and the weight are the marker, and a plain
        // hairline at any size is a different object.
        val markerish = if (solid) 1f else
            ((Look.dp(context, 68f) - min(width, height)).toFloat() /
             Look.dp(context, 24f)).coerceIn(0f, 1f)
        if (markerish > 0f) marker(canvas, cx, cy, span, markerish, colour)
        if (markerish >= 1f) {
            if (!still) postInvalidateOnAnimation()
            return
        }
        val showing = 1f - markerish

        if (mood == Mood.GONE) {
            fill.color = COLD
            fill.alpha = (255 * RESTING).toInt()
            canvas.drawCircle(cx, cy, span * 0.20f, fill)
            if (!terse) {
                type.color = COLD
                type.textSize = span * 0.115f
                canvas.drawText("no answer", cx, cy + span * 0.55f, type)
            }
            return
        }

        // Working is a state it is in, not one it is fading
        // out of, so the ring keeps its colour. Only waiting cools to grey.
        val heat = (if (mood == Mood.WAITING) settled else 1f) * showing

        ring(canvas, cx, cy, span, colour, heat)
        wait(canvas, cx, cy, span, step)
        val secs = seconds
        if (!terse && secs != null) middle(canvas, cx, cy, span, secs)

        if (settled > 0f) settled = (settled - step / SETTLE).coerceAtLeast(0f)
        val moving = mood == Mood.WORKING || settled > 0f || shift < 1f ||
            levels.any { it > 0.01f }
        if (moving && !still) postInvalidateOnAnimation()
    }

    /**
     * The mark, when there is no room for the instrument.
     *
     * A ring and not a dot. The ring is what the app is; a dot is any button
     * on any phone, and at a third of its size this is the only place it has
     * to say which app it belongs to.
     *
     * Visible, though, which the first ring was not. A hairline at forty per
     * cent over somebody else's app is a rumour. This is a fifth of the radius
     * in stroke, nearly opaque, over a wash of the same colour so the middle
     * is painted too, with the ground colour just outside it so the edge has
     * something to be an edge against on white and on black alike.
     *
     * Only ever resting or unreachable: listening and working grow the window
     * past this size, so those are the instrument.
     */
    private fun marker(canvas: Canvas, cx: Float, cy: Float, span: Float,
                       showing: Float, colour: Int) {
        val gone = mood == Mood.GONE
        val r = span * 0.72f

        // The middle, painted. Semi-opaque, so what is behind still shows and
        // it does not read as a lump sitting on top of the app.
        fill.color = colour
        fill.alpha = ((if (gone) 55 else 85) * showing).toInt()
        canvas.drawCircle(cx, cy, r, fill)

        ink.strokeCap = Paint.Cap.ROUND
        // White, and not the page colour. Out here the page colour is whatever
        // this app's theme happens to be, which in the dark is a black line on
        // a dark background: an edge that is not an edge.
        ink.color = RIM
        ink.alpha = (200 * showing).toInt()
        ink.strokeWidth = span * 0.09f
        canvas.drawCircle(cx, cy, r + span * 0.14f, ink)

        ink.color = colour
        ink.alpha = ((if (gone) 150 else 235) * showing).toInt()
        // Thickening with the voice, so this face moves too. Without it the
        // widget was a still picture while the button beside it breathed.
        val loud = levels.max()
        ink.strokeWidth = span * (0.20f + 0.16f * loud)
        canvas.drawCircle(cx, cy, r, ink)
    }

    /** The sound: one circle whose thickness is the microphone. */
    private fun ring(canvas: Canvas, cx: Float, cy: Float, span: Float,
                     colour: Int, heat: Float) {
        if (mood != Mood.LISTENING || still) for (i in levels.indices) levels[i] *= 0.86f
        // Small enough that nothing else is drawn means small enough that the
        // swell has nowhere to go, so the ring uses the room instead of
        // leaving headroom for a wave it will not show. The area you can press
        // is the window either way, so this costs no accuracy and buys the
        // resting button back most of its size.
        val r = span * (if (terse) 0.70f else 0.56f)
        box.set(cx - r, cy - r, cx + r, cy + r)
        // A floor, or a third-size button on a low-density screen is a
        // hairline nobody can find against a bright app behind it.
        val thin = maxOf(span * 0.045f, Look.dp(context, 1.25f).toFloat())
        // A third of the radius at full voice. It was a fifth, and the
        // difference between quiet and talking was a ring that got slightly
        // thicker, which is not something anyone sees out of the corner of an
        // eye.
        val fat = span * 0.34f
        ink.strokeCap = Paint.Cap.ROUND
        ink.color = colour
        ink.alpha = (255 * (RESTING + (1f - RESTING) * heat)).toInt()
        val arc = 360f / POINTS
        for (i in 0 until POINTS) {
            val at = (head + i) % POINTS
            // Barely smoothed. Averaging three samples evenly took the tops
            // off exactly the peaks that make it look like speech.
            val loud = (levels[(at + POINTS - 1) % POINTS] +
                        4f * levels[at] + levels[(at + 1) % POINTS]) / 6f
            ink.strokeWidth = thin + (fat - thin) * loud
            canvas.drawArc(box, i * arc - 90f - arc * 0.25f, arc * 1.5f, false, ink)
        }
    }

    /** While the laptop works: one arc going round. */
    private fun wait(canvas: Canvas, cx: Float, cy: Float, span: Float, step: Float) {
        if (mood != Mood.WORKING) return
        val r = span * 0.78f
        box.set(cx - r, cy - r, cx + r, cy + r)
        ink.strokeWidth = span * 0.045f
        ink.color = BUSY
        ink.strokeCap = Paint.Cap.BUTT
        ink.alpha = (255 * 0.18f).toInt()
        canvas.drawArc(box, 0f, 360f, false, ink)
        ink.alpha = 255
        phase = (phase + step / ROUND) % 1f
        ink.strokeCap = Paint.Cap.ROUND
        canvas.drawArc(box, phase * 360f - 90f, 58f, false, ink)
    }

    /** How long it has been listening, or that it is busy when it looks idle. */
    private fun middle(canvas: Canvas, cx: Float, cy: Float, span: Float, secs: Int) {
        val working = mood == Mood.WORKING
        type.color = INK
        type.textSize = span * 0.34f
        canvas.drawText(if (working) "·  ·  ·" else clock(secs), cx, cy + span * 0.10f, type)
        if (!working) return
        type.color = COLD
        type.textSize = span * 0.115f
        canvas.drawText("writing", cx, cy + span * 0.30f, type)
    }

    private fun blend(from: Int, to: Int, t: Float): Int {
        val k = t.coerceIn(0f, 1f)
        fun mix(shift: Int): Int {
            val a = (from shr shift) and 0xFF
            val b = (to shr shift) and 0xFF
            return (a + (b - a) * k).toInt() and 0xFF
        }
        return (0xFF shl 24) or (mix(16) shl 16) or (mix(8) shl 8) or mix(0)
    }
}
