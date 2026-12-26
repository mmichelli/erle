package no.michelli.erle

import android.app.*
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.PixelFormat
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.view.*
import android.widget.Toast
import kotlin.math.abs

/**
 * A button that floats over everything.
 *
 * Press to listen, press again and the words go into whatever field is
 * focused, in whatever app. Gboard stays the keyboard; this sits on top of it.
 *
 * It is a ring rather than a dot because it has four things to say and no
 * room for words: see [Halo]. The button holds the state; the ring only draws
 * it.
 *
 * Two permissions, and both are asked for in the setup screen because a
 * floating window cannot ask for anything. Drawing over other apps is what
 * makes it float. The accessibility service is what lets it put text into
 * another app's field, which nothing else on Android can do.
 *
 * Without accessibility it still works, just less well: the words go to the
 * clipboard and you paste them.
 */
class Bubble : Service() {

    private var halo: Halo? = null
    private var params: WindowManager.LayoutParams? = null
    private var mic: Mic? = null
    private var grow: android.animation.ValueAnimator? = null
    private var state = Halo.Mood.WAITING
    private val ui = Handler(Looper.getMainLooper())

    /**
     * Stop when the talking stops.
     *
     * Pressing twice for one sentence is one press too many when the phone is
     * in your hand and the other hand is holding a door.
     *
     * Five seconds. Thinking mid-sentence
     * is the point of the thing: two was tried and it is a pause, not an
     * ending, and being cut off while working out how to say something is
     * worse than waiting three seconds longer for a recording to go. No cap
     * either, because a paragraph into a text field runs past fifteen seconds.
     */
    private var detector: Detector? = null

    /** Reading the microphone often enough that the edge moves with speech. */
    private val watch = object : Runnable {
        override fun run() {
            val m = mic ?: return
            val peak = m.peak()
            halo?.hear(Mic.shown(peak))
            val since = (android.os.SystemClock.elapsedRealtime() - began) / 1000f
            if (detector?.hear(Mic.loudness(peak), since) == Detector.Cut.SHIP) {
                send()
                return
            }
            // How long this recording has been going. It is the one number
            // the button has, and at full size there is room for it.
            halo?.seconds = since.toInt()
            ui.postDelayed(this, 45)
        }
    }

    private var began = 0L

    companion object {
        /**
         * How long a pause has to be before the words go.
         *
         * Named here rather than written into the call, so the test that says
         * four seconds of thinking is safe reads the same number the button
         * uses. One that makes up its own goes on passing while the app does
         * something else, which is exactly what happened at two seconds.
         */
        const val HANG = 5f
        const val MOST = 120f

        /**
         * Whether the button belongs on screen.
         *
         * It used to be always, which is a button sitting over whatever you
         * are reading all day so that it is there for the few seconds you are
         * typing. It follows the cursor now.
         *
         * [watching] is whether the accessibility service is running, because
         * without it there is no way to know what has focus. Showing it always
         * is wrong sometimes; showing it never is wrong always.
         */
        fun wanted(focused: Boolean, mood: Halo.Mood, watching: Boolean, here: Boolean = false): Boolean = when {
            // Focus moves for all sorts of reasons and none of them are a
            // reason to take away a recording in progress.
            mood == Halo.Mood.LISTENING || mood == Halo.Mood.WORKING -> true
            // Erle's own pages have a ring of their own.
            here -> false
            !watching -> true
            else -> focused
        }

        private var here = false

        /** One of Erle's own pages came to the front, or left it. */
        fun here(on: Boolean) { here = on; Inserter.onFocus?.invoke(Inserter.focused) }

        const val CHANNEL = "erle.bubble.quiet"
        const val HIDE = "no.michelli.erle.HIDE"
        fun start(c: Context) {
            val i = Intent(c, Bubble::class.java)
            c.startForegroundService(i)
        }
        fun stop(c: Context) = c.stopService(Intent(c, Bubble::class.java))

        /**
         * Put it on screen if it was asked for and Android allows it.
         *
         * Called wherever the app comes to the front, so the button that was turned
         * on is there after a reboot without going to look for a switch.
         */
        fun asWanted(c: Context) {
            if (Config.floating(c) && Mic.allowed(c) && android.provider.Settings.canDrawOverlays(c)) start(c)
        }
    }

    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        if (i?.action == HIDE) {
            // It was dismissed, so it stays dismissed. Coming back is a
            // deliberate act, not something the next app launch decides.
            Config.saveFloating(this, false)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    override fun onCreate() {
        super.onCreate()
        startForeground(2, notice())
        show()
    }

    private fun notice(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, "Erle", NotificationManager.IMPORTANCE_LOW).apply {
                // An ongoing service notice is not an unread message. The badge
                // it put on the launcher icon looked like something to go
                // and deal with, and there was nothing to deal with.
                setShowBadge(false)
            })
        val hide = PendingIntent.getService(
            this, 0, Intent(this, Bubble::class.java).setAction(HIDE),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setContentTitle("Erle")
            .setSmallIcon(R.drawable.ic_dot)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, "Hide", hide).build())
            .build()
    }

    private fun show() {
        val wm = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        val ring = Halo(this)
        // A third of its size until it is doing something.
        //
        // At full size it sits in the way and gets pressed by accident, which
        // starts a recording nobody asked for on top of whatever was
        // actually reaching for. Small is a worse target on purpose: the only
        // press it needs to catch reliably is the deliberate one, and the
        // second press, which happens while it is already large.
        //
        // Full size is bigger than the ring at rest, because the edge swells
        // outwards when someone speaks and a window sized to the quiet state
        // would clip the loud one.
        val p = WindowManager.LayoutParams(
            small(), small(),
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            // Not focusable, so tapping it does not steal focus from the field
            // you are dictating into. If it took focus there would be nothing
            // focused to put the words in.
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT).apply {
            gravity = Gravity.TOP or Gravity.START
            x = 24; y = 400
        }

        // Drag to move, tap to toggle. A button fixed where it was put is a
        // button that eventually sits on top of the thing you need.
        var downX = 0f; var downY = 0f; var startX = 0; var startY = 0; var moved = false
        ring.setOnTouchListener { _, e ->
            when (e.action) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.rawX; downY = e.rawY; startX = p.x; startY = p.y; moved = false
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = (e.rawX - downX).toInt(); val dy = (e.rawY - downY).toInt()
                    if (abs(dx) > 12 || abs(dy) > 12) moved = true
                    p.x = startX + dx; p.y = startY + dy
                    wm.updateViewLayout(ring, p)
                }
                MotionEvent.ACTION_UP -> if (!moved) toggle()
            }
            true
        }
        wm.addView(ring, p)
        halo = ring
        params = p

        // Follow the cursor. The window stays; only what is drawn comes and
        // goes, so appearing again is instant and the state is never lost.
        Inserter.onFocus = { ui.post { follow() } }
        follow()
    }

    /** On screen when there is something to type into. See [wanted]. */
    private fun follow() {
        halo?.visibility =
            if (wanted(Inserter.focused, state, Inserter.running(), here)) View.VISIBLE
            else View.GONE
    }

    private fun full() = (104 * resources.displayMetrics.density).toInt()
    // A third of the working size, found by trying it: big enough to
    // hit on purpose and small enough not to be hit by accident.
    private fun small() = (34 * resources.displayMetrics.density).toInt()

    /**
     * Grow while it is working, shrink when it is not, about its own centre.
     *
     * About the centre because the window is positioned by its top left, and
     * resizing without correcting for that walks the button up and to the left
     * a little every time it is used.
     *
     * Over a quarter of a second, matching the ring's own move between states,
     * so the window and what is drawn in it arrive together. Snapping the
     * window while the drawing eased across read as two separate things
     * happening to the same corner of the screen.
     */
    private fun resize(big: Boolean) {
        val p = params ?: return
        val ring = halo ?: return
        val want = if (big) full() else small()
        if (p.width == want) return
        grow?.cancel()
        val from = p.width
        grow = android.animation.ValueAnimator.ofInt(from, want).apply {
            duration = 260
            interpolator = android.view.animation.DecelerateInterpolator(1.4f)
            addUpdateListener {
                val n = it.animatedValue as Int
                val was = p.width
                p.x += (was - n) / 2
                p.y += (was - n) / 2
                p.width = n
                p.height = n
                try {
                    (getSystemService(Context.WINDOW_SERVICE) as WindowManager)
                        .updateViewLayout(ring, p)
                } catch (e: Exception) {
                    // The window has gone mid-move. Nothing to resize.
                    it.cancel()
                }
            }
            start()
        }
    }

    private fun paint(next: Halo.Mood) {
        state = next
        halo?.mood(next)
        resize(next == Halo.Mood.LISTENING || next == Halo.Mood.WORKING)
        // A recording keeps it on screen whatever the focus is doing.
        follow()
    }

    private fun toggle() {
        when (state) {
            Halo.Mood.LISTENING -> send()
            // Already talking to the laptop. A second recording here would
            // race the one in flight and one of the two would be lost.
            Halo.Mood.WORKING -> { }
            // A dot means the last attempt found nothing at the far end.
            // Pressing it tries again, which is the only useful thing it can
            // do, and if the laptop is back it becomes a ring again.
            else -> listen()
        }
    }

    private fun listen() {
        if (!Recorder.ready(this)) {
            startActivity(Intent(this, Setup::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return
        }
        val m = Mic(this, "bubble.ogg")
        if (!m.start()) {
            say("The microphone did not start")
            return
        }
        mic = m
        began = android.os.SystemClock.elapsedRealtime()
        detector = Detector(hang = HANG, most = MOST)
        paint(Halo.Mood.LISTENING)
        ui.post(watch)
    }

    private fun send() {
        val m = mic ?: return
        mic = null
        detector = null
        ui.removeCallbacks(watch)
        val voice = m.stop()
        // An arc while the laptop works. It can be a minute and a half, and a
        // ring that went straight back to resting would look like a press
        // that did nothing.
        paint(Halo.Mood.WORKING)
        Thread {
            val heard = Desk.heard(this, voice)
            ui.post { place(heard) }
        }.start()
    }

    private fun place(heard: Heard) {
        // Nothing at the far end is the one failure that outlasts the press,
        // so it is the one the ring keeps showing.
        paint(if (heard is Heard.Trouble && !heard.reached) Halo.Mood.GONE
              else Halo.Mood.WAITING)
        when (heard) {
            is Heard.Silence -> say(heard.why)
            is Heard.Trouble -> say(heard.why, long = true)
            is Heard.Words -> if (!Inserter.insert(heard.text)) {
                // No accessibility service, or nothing focused. The words are
                // not lost, they just need a paste.
                (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                    .setPrimaryClip(ClipData.newPlainText("Erle", heard.text))
                say("Copied")
            }
        }
    }

    private fun say(what: String, long: Boolean = false) =
        Toast.makeText(this, what,
                       if (long) Toast.LENGTH_LONG else Toast.LENGTH_SHORT).show()

    override fun onDestroy() {
        Inserter.onFocus = null
        grow?.cancel()
        grow = null
        ui.removeCallbacks(watch)
        mic?.stop()
        try { halo?.let {
            (getSystemService(Context.WINDOW_SERVICE) as WindowManager).removeView(it) } } catch (e: Exception) {}
        halo = null
        super.onDestroy()
    }
}
