package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.os.SystemClock
import android.view.View
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/** The floating control: a circle with a ring, and what the ring says. Its edge is the voice. */
class Control(c: Context) : View(c) {
    var mood = Halo.Mood.WAITING
        set(to) {
            if (to == field) return
            field = to
            if (to == Halo.Mood.LISTENING) { form = Halo.Form(Random); level = 0f; heard = 0f }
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

    fun hear(loud: Float) { heard = loud.coerceIn(0f, 1f) }

    private fun dp(n: Float) = n * resources.displayMetrics.density

    override fun onDraw(canvas: Canvas) {
        val x = width / 2f
        val y = height / 2f
        val r = dp(RADIUS)
        val now = SystemClock.uptimeMillis()
        pen.style = Paint.Style.FILL
        if (mood == Halo.Mood.LISTENING) {
            level += (heard - level) * .25f
            edge(x, y, r, (now % 1_000_000L) / 1000f)
            pen.color = Look.live(context)
            canvas.drawPath(line, pen)
            pen.color = Look.onInk(context)
            val half = dp(6f)
            canvas.drawRoundRect(x - half, y - half, x + half, y + half, dp(2f), dp(2f), pen)
            postInvalidateOnAnimation()
            return
        }
        pen.color = Look.float(context)
        canvas.drawCircle(x, y, r + dp(1f), pen)
        pen.style = Paint.Style.STROKE
        pen.strokeWidth = dp(2f)
        pen.color = when {
            mood == Halo.Mood.WORKING || mood == Halo.Mood.GONE -> Look.rule(context)
            good -> Look.good(context)
            else -> Look.ink(context)
        }
        canvas.drawCircle(x, y, r, pen)
        if (mood == Halo.Mood.WORKING) {
            pen.color = Look.ink(context)
            canvas.drawArc(x - r, y - r, x + r, y + r, now % ROUND * 360f / ROUND, 80f, false, pen)
            postInvalidateOnAnimation()
        }
        pen.color = if (mood == Halo.Mood.GONE) Look.faint(context) else Look.ink(context)
        microphone(canvas, x, y)
    }

    private fun edge(x: Float, y: Float, r: Float, time: Float) {
        line.rewind()
        for (i in 0 until STEPS) {
            val angle = i * 2 * PI.toFloat() / STEPS
            val far = r + dp(1f) + dp(SWELL) * level * (.5f + .5f * form.bend(angle, time))
            if (i == 0) line.moveTo(x, y - far) else line.lineTo(x + far * sin(angle), y - far * cos(angle))
        }
        line.close()
    }

    private fun microphone(canvas: Canvas, x: Float, y: Float) {
        val u = dp(20f / 24)
        pen.strokeWidth = 2 * u
        canvas.drawRoundRect(x - 3 * u, y - 10 * u, x + 3 * u, y + 2 * u, 3 * u, 3 * u, pen)
        canvas.drawArc(x - 7 * u, y - 8 * u, x + 7 * u, y + 6 * u, 0f, 180f, false, pen)
        canvas.drawLine(x, y + 6 * u, x, y + 10 * u, pen)
    }

    private companion object {
        const val RADIUS = 23f          // to the middle of the ring: 48 dp across with it
        const val SWELL = 7f
        const val STEPS = 120
        const val ROUND = 1400L
    }
}
