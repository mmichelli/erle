package android.os

/** Android's own says 0 for ever in a test. This one can be moved, so that what waits a while is tried as well. */
object SystemClock {
    @JvmStatic @Volatile var now = 0L
    @JvmStatic fun elapsedRealtime() = now
    @JvmStatic fun uptimeMillis() = now
}
