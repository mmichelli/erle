package no.michelli.erle

import android.app.Activity
import android.app.Application
import android.os.Bundle
import android.os.SystemClock

/**
 * Whether the writer is in the middle of something, so that an update waits. It waits too for a
 * while after the last thing that was touched. All of it is on the main thread.
 */
object Middle {
    const val STILL = 10 * 60_000L

    private val parts = HashMap<Any, () -> Boolean>()
    private var windows = 0
    private var last: Long? = null

    /** A part of Erle that can be in use, and how to ask it, until it [leaves][leave]. */
    fun watch(part: Any, busy: () -> Boolean) { parts[part] = busy }
    fun leave(part: Any) { parts.remove(part) }

    /** Something was begun or ended. What was handed to Android is taken back, if it still can be. */
    fun touched(now: Long = SystemClock.elapsedRealtime()) {
        last = now
        Update.recall()
    }

    /** One of Erle's own pages is on the screen, or went from it. */
    fun window(on: Boolean, now: Long = SystemClock.elapsedRealtime()) {
        windows += if (on) 1 else -1
        touched(now)
    }

    fun busy(now: Long = SystemClock.elapsedRealtime()) =
        windows > 0 || Recorder.state != Recorder.Companion.State.IDLE || parts.values.any { it() } || last?.let { now - it < STILL } == true
}

/** Knows when one of its pages is on the screen. */
class Erle : Application(), Application.ActivityLifecycleCallbacks {
    override fun onCreate() {
        super.onCreate()
        registerActivityLifecycleCallbacks(this)
    }

    override fun onActivityStarted(a: Activity) = Middle.window(true)
    override fun onActivityStopped(a: Activity) = Middle.window(false)
    override fun onActivityCreated(a: Activity, b: Bundle?) {}
    override fun onActivityResumed(a: Activity) {}
    override fun onActivityPaused(a: Activity) {}
    override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
    override fun onActivityDestroyed(a: Activity) {}
}
