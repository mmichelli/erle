package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.os.SystemClock
import android.provider.Settings
import android.view.View
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/** The control: a circle with a ring, and what the ring says. Its edge is the voice. On a page it is larger. */
class Control(c: Context, private val large: Boolean = false) : View(c) {
    /** What is said or written is sent when it is pressed, and not put into the page. */
    var sends = false
        set(to) { if (to != field) { field = to; invalidate() } }

    /** There is something written to send. */
    var loaded = false
        set(to) { if (to != field) { field = to; invalidate() } }

    /** What was drawn or said is sent when it is pressed, and the microphone is off. */
    var held = false
        set(to) { if (to != field) { field = to; invalidate() } }

    var mood = Halo.Mood.WAITING
        set(to) {
            if (to == field) return
            field = to
            if (to == Halo.Mood.LISTENING) { form = Halo.Form(Random); level = 0f; heard = 0f }
            if (to == Halo.Mood.WORKING) since = SystemClock.uptimeMillis()
            invalidate()
        }

    /** The field was checked, and nothing was found. */
    var good = false
        set(to) { if (to != field) { field = to; invalidate() } }

    private var form = Halo.Form(Random)
    private var heard = 0f
    private var level = 0f
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND }
    private val line = Path()
    private val working = Working(pen)
    private var since = 0L
    private val still by lazy { Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }

    fun hear(loud: Float) { heard = loud.coerceIn(0f, 1f) }

    private val ears = { since = SystemClock.uptimeMillis(); invalidate() }
    override fun onAttachedToWindow() { super.onAttachedToWindow(); Ears.told += ears }
    override fun onDetachedFromWindow() { Ears.told -= ears; super.onDetachedFromWindow() }

    private fun dp(n: Float) = n * resources.displayMetrics.density

    override fun onDraw(canvas: Canvas) {
        val x = width / 2f
        val y = height / 2f
        val r = dp(if (large) LARGE else RADIUS)
        val thick = dp(if (large) 3f else 2f)
        val time = (SystemClock.uptimeMillis() % 1_000_000L) / 1000f
        pen.style = Paint.Style.FILL
        // The phone is at work with the laptop away: that is not a control out of reach.
        val mood = if (Ears.busy && mood == Halo.Mood.GONE) Halo.Mood.WORKING else mood
        if (mood == Halo.Mood.LISTENING) {
            level += (heard - level) * .25f
            edge(x, y, r, dp(SWELL) * level, time)
            pen.color = Look.live(context)
            canvas.drawPath(line, pen)
            pen.color = Look.onInk(context)
            if (sends) arrow(canvas, x, y) else square(canvas, x, y)
            if (!still) postInvalidateOnAnimation()
            return
        }
        if (loaded || held && mood != Halo.Mood.WORKING) {
            pen.color = Look.ink(context)
            canvas.drawCircle(x, y, r + thick / 2, pen)
            pen.color = Look.onInk(context)
            return if (loaded) arrow(canvas, x, y) else square(canvas, x, y)
        }
        pen.color = Look.float(context)
        canvas.drawCircle(x, y, r + thick / 2, pen)
        pen.style = Paint.Style.STROKE
        pen.strokeWidth = thick
        pen.color = when {
            mood == Halo.Mood.GONE || mood == Halo.Mood.WORKING -> Look.rule(context)
            good -> Look.good(context)
            else -> Look.ink(context)
        }
        canvas.drawCircle(x, y, r, pen)
        if (mood == Halo.Mood.WORKING) return work(canvas, x, y, r)
        pen.color = if (mood == Halo.Mood.GONE) Look.faint(context) else Look.ink(context)
        microphone(canvas, x, y)
    }

    /** A line round the ring, and what is seen in the middle meanwhile. */
    private fun work(canvas: Canvas, x: Float, y: Float, r: Float) {
        val gone = (SystemClock.uptimeMillis() - since) / 1000f
        pen.color = Look.ink(context)
        canvas.drawArc(x - r, y - r, x + r, y + r, if (still) -90f else gone / Working.AROUND * 360 % 360 - 90, Working.ARC, false, pen)
        if (Ears.busy) {
            canvas.save()
            canvas.translate(x, y)
            Ears.sign(canvas, pen, dp((if (large) 26f else 18f) / 24))
            canvas.restore()
            if (!still) postInvalidateOnAnimation()
            return
        }
        val microphone = Working.scene(gone, still).microphone
        if (microphone > 0) {
            pen.alpha = (microphone * 255).toInt()
            microphone(canvas, x, y)
        }
        canvas.save()
        canvas.translate(x, y)
        working.draw(canvas, gone, dp(if (large) 1f else 18f / 26), Look.ink(context), Look.float(context), still)
        canvas.restore()
        if (!still) postInvalidateOnAnimation()
    }

    /** The circle, bent outward by as much as [swell]. */
    private fun edge(x: Float, y: Float, r: Float, swell: Float, time: Float) {
        line.rewind()
        for (i in 0 until STEPS) {
            val angle = i * 2 * PI.toFloat() / STEPS
            val far = r + dp(1f) + swell * (.5f + .5f * form.bend(angle, time))
            if (i == 0) line.moveTo(x, y - far) else line.lineTo(x + far * sin(angle), y - far * cos(angle))
        }
        line.close()
    }

    private fun square(canvas: Canvas, x: Float, y: Float) {
        val half = dp(if (large) 8f else 6f)
        canvas.drawRoundRect(x - half, y - half, x + half, y + half, dp(2f), dp(2f), pen)
    }

    private fun arrow(canvas: Canvas, x: Float, y: Float) {
        val u = dp(if (large) 1.2f else .85f)
        pen.style = Paint.Style.STROKE
        pen.strokeWidth = 2.4f * u
        canvas.drawLine(x, y + 9 * u, x, y - 9 * u, pen)
        canvas.drawLine(x, y - 9 * u, x - 7 * u, y - 2 * u, pen)
        canvas.drawLine(x, y - 9 * u, x + 7 * u, y - 2 * u, pen)
    }

    private fun microphone(canvas: Canvas, x: Float, y: Float) {
        val u = dp((if (large) 26f else 18f) / 24)
        pen.strokeWidth = 2 * u
        canvas.drawRoundRect(x - 3 * u, y - 10 * u, x + 3 * u, y + 2 * u, 3 * u, 3 * u, pen)
        canvas.drawArc(x - 7 * u, y - 8 * u, x + 7 * u, y + 6 * u, 0f, 180f, false, pen)
        canvas.drawLine(x, y + 6 * u, x, y + 10 * u, pen)
    }

    private companion object {
        const val RADIUS = 20.5f        // to the middle of the ring: 43 dp across with it
        const val LARGE = 34.5f         // 72 dp across
        const val SWELL = 7f
        const val STEPS = 120
    }
}
