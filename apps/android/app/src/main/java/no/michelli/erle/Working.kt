package no.michelli.erle

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin

/**
 * What the control shows while the laptop works: a line runs round the ring, and the microphone
 * gives way to handwriting. A wait that is long gets a wagtail, which is what Erle means.
 */
class Working(private val pen: Paint) {
    private val path = Path()

    /** How much of each is seen, [since] so many seconds. */
    data class Scene(val microphone: Float, val writing: Float, val bird: Float)

    /** The middle, around 0, 0. [u] is a dp in the app. The [ground] is what the bird stands on. */
    fun draw(canvas: Canvas, since: Float, u: Float, ink: Int, ground: Int, still: Boolean) {
        val scene = scene(since, still)
        if (scene.writing > 0) writing(canvas, if (still) WRITTEN else since % PAGE, u, ink, scene.writing)
        if (scene.bird > 0) bird(canvas, (since - LONG) % WALK, u * 1.25f, ink, ground, scene.bird)
        pen.alpha = 255
    }

    /** Three short lines, one after the other, and then a clean page. */
    private fun writing(canvas: Canvas, at: Float, u: Float, ink: Int, seen: Float) {
        pen.style = Paint.Style.STROKE
        pen.strokeWidth = 2 * u
        pen.color = ink
        pen.alpha = alpha(seen * if (at > WRITTEN) 1 - (at - WRITTEN) / (PAGE - WRITTEN) else 1f)
        for ((n, long) in LINES.withIndex()) {
            val far = long * ((at - n * .72f) / .66f).coerceIn(0f, 1f)
            if (far == 0f) continue
            path.rewind()
            var x = 0f
            while (x <= far) {
                val y = (n - 1) * 8.5f + 2.3f * sin(x * 1.02f + n * 2) * minOf(1f, x / 2, (long - x) / 2 + .2f)
                if (x == 0f) path.moveTo(-13 * u, y * u) else path.lineTo((x - 13) * u, y * u)
                x += .5f
            }
            canvas.drawPath(path, pen)
        }
    }

    /** It trots a little, stops, and wags its tail three times. */
    private fun bird(canvas: Canvas, at: Float, u: Float, ink: Int, ground: Int, seen: Float) {
        val trots = at < TROT
        val step = at * TURN * 2.6f
        val wag = when {
            trots -> .08f * sin(step)
            at < 2.3f -> .42f * sin((at - TROT) * TURN * 3.5f)
            else -> 0f
        }
        val nod = if (trots) sin(step) * .8f else 0f
        canvas.save()
        canvas.scale(u, u)
        canvas.translate(-1f, if (trots) -abs(sin(step / 2)) * .7f else 0f)
        fun colour(c: Int) { pen.color = c; pen.alpha = alpha(seen) }

        colour(ink)
        pen.style = Paint.Style.STROKE
        pen.strokeWidth = 1.9f
        canvas.save()
        canvas.translate(-3.6f, .6f)
        canvas.rotate(Math.toDegrees(-.12 - wag).toFloat())
        canvas.drawLine(0f, 0f, -10f, 1.6f, pen)
        canvas.restore()
        pen.strokeWidth = 1.3f
        canvas.drawLine(8 + nod, -5.3f, 10.6f + nod, -4.8f, pen)
        pen.strokeWidth = 1.1f
        for (leg in 0..1) {
            val swing = step + leg * PI.toFloat()
            val x = 1 + if (trots) 2.1f * sin(swing) else if (leg == 1) 1f else -.6f
            val foot = 8.4f - if (trots) max(0f, cos(swing)) else 0f
            canvas.drawLine(1f, 3.4f, x, foot, pen)
            canvas.drawLine(x, foot, x + 1.6f, foot, pen)
        }

        pen.style = Paint.Style.FILL
        path.rewind()
        path.moveTo(-5f, .6f)
        path.quadTo(-1f, -5f, 4f, -5f)
        path.quadTo(8f, -2f, 5f, 2.4f)
        path.quadTo(1f, 5.4f, -5f, .6f)
        canvas.drawPath(path, pen)
        canvas.drawCircle(5.3f + nod, -5.2f, 3.1f, pen)
        colour(ground)
        canvas.drawOval(4.4f + nod, -6.35f, 7.8f + nod, -3.65f, pen)
        colour(ink)
        canvas.drawCircle(6.4f + nod, -5.3f, .65f, pen)
        canvas.restore()
    }

    private fun alpha(seen: Float) = (seen * 255).toInt().coerceIn(0, 255)

    companion object {
        const val LONG = 2.9f                   // seconds before the bird comes: one page
        const val AROUND = 1.7f                 // seconds for the line to run round the ring
        const val ARC = 86f                     // degrees of it
        private const val COMES = .25f
        private const val PAGE = 2.9f
        private const val WRITTEN = 2.5f        // the page is full, and goes
        private const val WALK = 2.6f
        private const val TROT = 1.45f
        private const val TURN = 2 * PI.toFloat()
        private val LINES = listOf(26f, 22f, 13f)

        /** With animations off there is a written page, and nothing moves. */
        fun scene(since: Float, still: Boolean): Scene {
            if (still) return Scene(0f, 1f, 0f)
            val come = (since / COMES).coerceIn(0f, 1f)
            val bird = ((since - LONG) / COMES).coerceIn(0f, 1f)
            return Scene(1 - come, if (bird < 1) come * (1 - bird) else 0f, bird)
        }
    }
}
