package no.michelli.erle

/** A rectangle on the screen, in pixels. */
data class Box(val left: Int, val top: Int, val right: Int, val bottom: Int) {
    val width get() = right - left
    val height get() = bottom - top
    fun meets(o: Box) = left < o.right && o.left < right && top < o.bottom && o.top < bottom
}

/** Where the floating control stands when nobody has said: by the field, and in nobody's way. */
object Place {
    /**
     * The left and top of a control [size] across. [room] is the height it may grow to, upwards.
     * Above the start of the field, away from Send; in a field that fills the screen, in the
     * lower corner where lines seldom end. Higher if it would lie on a button.
     */
    fun of(field: Box, keys: Box?, screen: Box, buttons: List<Box>, size: Int, room: Int, gap: Int): Pair<Int, Int> {
        val floor = minOf(keys?.top ?: screen.bottom, screen.bottom)
        val fills = field.height > 3 * size
        val x = if (fills) screen.right - gap - size else screen.left + gap
        val lowest = floor - gap - size
        val first = (if (fills) minOf(field.bottom, floor) - gap - size else field.top - gap - size).coerceIn(screen.top, maxOf(screen.top, lowest))
        var y = first
        repeat(4) {
            val hit = buttons.filter { it.meets(Box(x, y + size - room, x + size, y + size)) }.minOfOrNull { it.top } ?: return x to y
            y = hit - gap - size
            if (y < screen.top) return x to first
        }
        return x to first
    }
}
