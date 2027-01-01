package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import androidx.core.graphics.PathParser
import kotlin.math.cos
import kotlin.math.sin

/**
 * The drawings of what words mean. They are SVGs of a few elements, drawn in lines, and this reads
 * those and no others: what it does not know it gives up, and the words stand alone.
 */
object Drawing {
    /** One line of it: the path in its own measure, and [at], which puts it in the drawing: x = a·x + c·y + e, y = b·x + d·y + f. */
    data class Line(val path: String, val at: List<Float>, val stroke: String, val fill: String, val wide: Float, val butt: Boolean, val dashes: List<Float>)
    data class Whole(val wide: Float, val high: Float, val lines: List<Line>)

    /** What an element hands on to those in it. */
    private data class Pen(val at: List<Float> = listOf(1f, 0f, 0f, 1f, 0f, 0f), val stroke: String = "none", val fill: String = "currentColor",
                           val wide: Float = 1f, val butt: Boolean = true, val dashes: List<Float> = emptyList())

    private val TAG = Regex("<(/?)([a-zA-Z]+)([^<>]*?)(/?)>")
    private val GIVEN = Regex("([a-zA-Z-]+)=\"([^\"]*)\"")
    private val MOVE = Regex("(\\w+)\\(([^)]*)\\)")
    private val NUMBER = Regex("-?(\\d+\\.?\\d*|\\.\\d+)")

    private fun numbers(said: String) = NUMBER.findAll(said).map { it.value.toFloat() }.toList()

    /** The drawing in [svg], or null if it can't be drawn. */
    fun of(svg: String): Whole? {
        val lines = mutableListOf<Line>()
        val pens = ArrayDeque(listOf(Pen()))
        var box: List<Float>? = null
        for (tag in TAG.findAll(svg)) {
            val (shuts, name, said, alone) = tag.destructured
            if (shuts.isNotEmpty()) { if (pens.size < 2) return null; pens.removeLast(); continue }
            val given = GIVEN.findAll(said).associate { it.groupValues[1] to it.groupValues[2] }
            fun n(key: String) = given[key]?.toFloatOrNull() ?: 0f
            val pen = pen(pens.last(), given) ?: return null
            val path = when (name) {
                "svg" -> {
                    if (box != null) return null
                    box = numbers(given["viewBox"] ?: "").takeIf { it.size == 4 && it[0] == 0f && it[1] == 0f && it[2] > 0 && it[3] > 0 } ?: return null
                    null
                }
                "g" -> null
                "path" -> given["d"] ?: return null
                "circle" -> round(n("cx"), n("cy"), n("r"), n("r"))
                "ellipse" -> round(n("cx"), n("cy"), n("rx"), n("ry"))
                "rect" -> rect(n("x"), n("y"), n("width"), n("height"), minOf(n(if ("rx" in given) "rx" else "ry"), n("width") / 2, n("height") / 2))
                else -> return null
            }
            if (path != null) lines += Line(path, pen.at, pen.stroke, pen.fill, pen.wide, pen.butt, pen.dashes)
            if (alone.isEmpty()) pens.addLast(pen)
        }
        return box?.takeIf { lines.isNotEmpty() && pens.size == 1 }?.let { Whole(it[2], it[3], lines) }
    }

    private fun pen(from: Pen, given: Map<String, String>): Pen? {
        val at = given["transform"]?.let { moved(from.at, it) ?: return null } ?: from.at
        return Pen(at, given["stroke"] ?: from.stroke, given["fill"] ?: from.fill, given["stroke-width"]?.toFloatOrNull() ?: from.wide,
            given["stroke-linecap"]?.let { it == "butt" } ?: from.butt, given["stroke-dasharray"]?.let(::numbers) ?: from.dashes)
    }

    private fun moved(from: List<Float>, said: String): List<Float>? = MOVE.findAll(said).fold(from as List<Float>?) { at, move ->
        val n = numbers(move.groupValues[2])
        val first = n.firstOrNull() ?: return null
        val second = n.getOrNull(1)
        when (move.groupValues[1]) {
            "translate" -> times(at!!, listOf(1f, 0f, 0f, 1f, first, second ?: 0f))
            "scale" -> times(at!!, listOf(first, 0f, 0f, second ?: first, 0f, 0f))
            "rotate" -> {
                val turn = Math.toRadians(first.toDouble())
                val (c, s) = cos(turn).toFloat() to sin(turn).toFloat()
                val (x, y) = (second ?: 0f) to (n.getOrNull(2) ?: 0f)
                times(at!!, listOf(c, s, -s, c, x - c * x + s * y, y - s * x - c * y))
            }
            else -> return null
        }
    }

    private fun times(m: List<Float>, n: List<Float>) = listOf(
        m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5])

    private fun round(x: Float, y: Float, wide: Float, high: Float) =
        "M${x - wide} ${y}a$wide $high 0 1 0 ${2 * wide} 0a$wide $high 0 1 0 ${-2 * wide} 0z"

    private fun rect(x: Float, y: Float, wide: Float, high: Float, r: Float) =
        if (r <= 0) "M$x ${y}h${wide}v${high}h${-wide}z"
        else "M${x + r} ${y}h${wide - 2 * r}a$r $r 0 0 1 $r ${r}v${high - 2 * r}a$r $r 0 0 1 ${-r} ${r}h${2 * r - wide}a$r $r 0 0 1 ${-r} ${-r}v${2 * r - high}a$r $r 0 0 1 $r ${-r}z"
}

/** A drawing of what a word means, in the ink of the words beside it. */
@SuppressLint("ViewConstructor")
class Picture(c: Context, private val whole: Drawing.Whole) : View(c) {
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeJoin = Paint.Join.ROUND }

    /** Null where a path can't be read: then none of it is drawn. */
    @SuppressLint("RestrictedApi")
    private val paths: List<Pair<Drawing.Line, Path>>? = try {
        whole.lines.map { it to PathParser.createPathFromPathData(it.path)!! }
    } catch (e: RuntimeException) { null }

    init { importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO }

    override fun onDraw(canvas: Canvas) {
        val scale = minOf(width / whole.wide, height / whole.high)
        for ((line, path) in paths ?: return) {
            val (a, b, c, d, e) = line.at
            canvas.save()
            canvas.scale(scale, scale)
            canvas.concat(Matrix().apply { setValues(floatArrayOf(a, c, e, b, d, line.at[5], 0f, 0f, 1f)) })
            colour(line.fill)?.let { pen.style = Paint.Style.FILL; pen.color = it; canvas.drawPath(path, pen) }
            colour(line.stroke)?.let {
                pen.style = Paint.Style.STROKE
                pen.color = it
                pen.strokeWidth = line.wide
                pen.strokeCap = if (line.butt) Paint.Cap.BUTT else Paint.Cap.ROUND
                pen.pathEffect = if (line.dashes.size > 1 && line.dashes.size % 2 == 0) DashPathEffect(line.dashes.toFloatArray(), 0f) else null
                canvas.drawPath(path, pen)
                pen.pathEffect = null
            }
            canvas.restore()
        }
    }

    /** White, or what is behind: the ground it is drawn on, which is dark at night. */
    private fun colour(said: String) = when {
        said == "none" -> null
        said == "#fff" || said == "white" || said.startsWith("var(--behind") -> Look.float(context)
        said.startsWith("#") && said.length == 7 -> said.drop(1).toIntOrNull(16)?.or(0xFF shl 24) ?: Look.ink(context)
        else -> Look.ink(context)
    }

    companion object {
        /** The picture for [card], or nothing if there is none that can be drawn. */
        fun of(c: Context, card: Card?): Picture? = card?.drawing?.takeIf { it.isNotEmpty() }?.let(Drawing::of)?.let { Picture(c, it) }?.takeIf { it.paths != null }
    }
}
