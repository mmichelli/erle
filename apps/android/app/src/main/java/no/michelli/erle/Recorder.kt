package no.michelli.erle

import android.annotation.SuppressLint
import android.app.*
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager

/**
 * Records while it is running, posts when it stops.
 *
 * A foreground service because the point of a widget is that the phone stays
 * in a pocket. A plain recorder stops when the screen sleeps, and a dictation
 * button that only works while you are looking at it is the thing this exists
 * to avoid.
 *
 * One recording per press. There is no chunking and no streaming: you say a
 * sentence, it goes, the laptop types it. Anything cleverer would need a
 * protocol, and this needs one POST.
 *
 * Three things here exist because it ran for a long time and then stopped
 * responding to the button. It holds a wake lock now, it will not record past
 * [LONGEST], and a press while it is sending cancels rather than being
 * ignored. See each of them below: the third was the one that made it look
 * broken rather than slow.
 */
class Recorder : Service() {

    private var mic: Mic? = null
    /**
     * The send being waited for, or null. A cancelled one can still answer, and by then there may
     * be another: an answer that is not to this one is nobody's.
     */
    @Volatile private var sending: Any? = null
    private var lock: PowerManager.WakeLock? = null
    private val ui = Handler(Looper.getMainLooper())
    private val enough = Runnable { cut("Stopped after 5 minutes") }

    companion object {
        const val START = "no.michelli.erle.START"
        const val STOP = "no.michelli.erle.STOP"
        const val CANCEL = "no.michelli.erle.CANCEL"
        private const val CHANNEL = "erle.quiet"
        private const val WORKING = 1
        private const val REPORT = 3

        /**
         * Nothing is recorded past this.
         *
         * It had no limit at all, so a press that did not register as a stop,
         * or one made by a pocket, recorded until something else gave out. Five
         * minutes is longer than anybody dictates into a widget in one go and
         * short enough that the failure is a long message rather than a device
         * slowly filling up.
         */
        private const val LONGEST = 5 * 60 * 1000L

        /**
         * And nothing sends for longer than this.
         *
         * Two ninety-second requests plus slack. If the thread is still in
         * there after that it is not coming back, and the state it left behind
         * is what the button gets stuck on.
         */
        private const val PATIENCE = 200_000L

        /** What the widget and the tile draw. */
        enum class State { IDLE, LISTENING, SENDING }

        @Volatile var state = State.IDLE
            private set

        /** What came of the last one, for the screen that is open. Kept in memory only. */
        @Volatile var said: String? = null
            private set

        /** Whether a press can record at all. If not, the setup screen is where to go. */
        fun ready(c: Context) = Config.ready(c) && Mic.allowed(c)

        /** The document this is said into, after the words [near], or [about]. */
        data class Into(val name: String, val near: String, val about: Boolean = false)

        /** Null: typed on the laptop. */
        @Volatile private var into: Into? = null

        /** What is said about a document is not sent when it ends. It is kept with the draft. */
        @Volatile private var held = false

        /** Whether the microphone is open for this document. */
        fun hears(name: String) = state == State.LISTENING && into?.name == name

        /** Whether it is open for a request about it. */
        fun asks(name: String) = hears(name) && into?.about == true

        /** What came of the last thing said into this document, if there is something to say about it. */
        fun told(name: String) = if (into?.name == name) said else null

        /** Stop listening to a request, which goes on being a draft. */
        fun hold(c: Context) { held = true; toggle(c) }

        fun toggle(c: Context, into: Into? = null) {
            if (state == State.IDLE) { this.into = into; held = false }
            val i = Intent(c, Recorder::class.java)
            // Sending used to be a state you could not press your way out of:
            // a send that never came back left the button dead for good, with
            // nothing on screen saying why. A press during a send now throws
            // the send away, which is what the press asked for.
            i.action = when (state) {
                State.LISTENING -> STOP
                State.SENDING -> CANCEL
                else -> START
            }
            c.startForegroundService(i)
        }
    }

    private val ears = { if (state == State.SENDING) channel().notify(WORKING, notice(getString(if (Ears.busy) R.string.here else R.string.sending))) }

    override fun onBind(p: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        when (intent?.action) {
            START -> start()
            STOP -> stop()
            CANCEL -> done(null)
        }
        return START_NOT_STICKY
    }

    private fun channel(): NotificationManager {
        val m = getSystemService(NotificationManager::class.java)
        // No sound and no vibration. It is on because Android requires a
        // foreground service to say so, not because anyone needs telling.
        m.createNotificationChannel(
            NotificationChannel(CHANNEL, "Erle", NotificationManager.IMPORTANCE_LOW).apply {
                // An ongoing service notice is not an unread message. The badge
                // it put on the launcher icon looked like something to go
                // and deal with, and there was nothing to deal with.
                setShowBadge(false)
            })
        return m
    }

    private fun notice(text: String): Notification =
        Notification.Builder(this, CHANNEL)
            .setContentTitle(text)
            .setSmallIcon(R.drawable.ic_wave)
            .setOngoing(true)
            .build()

    @SuppressLint("WakelockTimeout")
    private fun start() {
        if (state != State.IDLE) return
        if (!ready(this)) { stopSelf(); return }
        said = null
        channel()
        startForeground(WORKING, notice(getString(R.string.listening)))
        // Without this the processor sleeps between words with the phone in a
        // pocket, and what comes back has holes in it or nothing at all.
        lock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Erle:widget")
            .also { it.acquire(LONGEST + PATIENCE) }
        val m = Mic(this, "widget.ogg", ::cut)
        if (!m.start()) {
            // From a widget there is no screen to put a message on, so it goes
            // where the recording notification was going to be.
            done("Couldn’t start the microphone")
            return
        }
        mic = m
        Ears.told += ears
        become(State.LISTENING)
        ui.post(pulse)
        ui.postDelayed(enough, LONGEST)
    }

    /** It ended without a press: long enough, or the microphone was taken. What there is, is sent. */
    private fun cut(why: String) {
        if (state != State.LISTENING) return
        report(why)
        stop(why)
    }

    /** [why] it ended, if nobody pressed. */
    private fun stop(why: String? = null) {
        ui.removeCallbacks(enough)
        val m = mic ?: return
        mic = null
        val voice = m.stop()
        into?.let {
            keep(it, voice)
            done(why)
            return
        }
        // The service stays up while the laptop works, so the widget can say
        // so. It used to stop itself here, which meant the last thing the
        // widget showed was "tap to talk" while a request was still in the
        // air, and a failure a minute later had nowhere to appear.
        val mine = Any()
        sending = mine
        become(State.SENDING)
        channel().notify(WORKING, notice(getString(R.string.sending)))
        // If the send is still going after this, it is not coming back, and
        // what it leaves behind is the state the button gets stuck on.
        ui.postDelayed({
            if (sending === mine) done("Your laptop didn’t answer")
        }, PATIENCE)
        Thread {
            // Nothing is typed on somebody else's laptop. The words are here, to be pasted.
            val guest = Config.guest(this)
            val heard = if (guest) Desk.heard(this, voice) else Desk.typed(this, voice)
            // Not tried again: what is typed there could be typed twice. It goes into today's note,
            // where the phone turns it into words if it can, while this service keeps it awake.
            val keep = voice?.takeIf { !guest && heard is Heard.Trouble && (heard.unheard || !heard.reached) && sending === mine }
            val words = keep?.let { Shelf.hereNow(this, Shelf.today(this, it)) }
            ui.post {
                if (sending !== mine) return@post      // cancelled, or given up on
                if (guest && heard is Heard.Words) getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Erle", heard.text))
                done(when (heard) {
                    is Heard.Words -> heard.text
                    is Heard.Silence -> heard.why
                    is Heard.Trouble -> when {
                        words != null -> "In today’s note: $words"
                        keep != null -> "${heard.why}. It’s kept for today’s note"
                        else -> heard.why
                    }
                })
            }
        }.start()
    }

    /** What is said into a document is kept on the phone first, and sent when the laptop can be reached. */
    private fun keep(into: Into, voice: ByteArray?) {
        if (into.about) Asks.said(this, into.name, voice, !held)
        else if (voice != null && voice.size >= Desk.ENOUGH) Shelf.say(this, into.name, into.near, voice)
    }

    /** Put the service away, and leave a note only if there is something to say. */
    private fun done(said: String?) {
        Recorder.said = said
        sending = null
        ui.removeCallbacks(enough)
        become(State.IDLE)
        mic?.stop()
        mic = null
        stopForeground(STOP_FOREGROUND_REMOVE)
        said?.let(::report)
        stopSelf()
    }

    private fun report(what: String) =
        channel().notify(REPORT, Notification.Builder(this, CHANNEL)
            .setContentTitle(what)
            .setSmallIcon(R.drawable.ic_wave)
            .setAutoCancel(true)
            .setTimeoutAfter(30_000)
            .build())

    /**
     * Whatever else happened, the button is pressable again.
     *
     * The state was a static that outlived the service, so a service Android
     * killed left the widget showing a state nothing could leave. It is reset
     * here, which runs on the way out however the way out was arrived at.
     */
    override fun onDestroy() {
        Ears.told -= ears
        ui.removeCallbacks(enough)
        sending = null
        try { lock?.takeIf { it.isHeld }?.release() } catch (e: Exception) { }
        lock = null
        // Put away by Android while it listened.
        mic?.let { m ->
            val voice = m.stop()
            into?.let { keep(it, voice) }
        }
        mic = null
        become(State.IDLE)
        super.onDestroy()
    }

    /**
     * Redraw the widget while it is listening, so its edge moves with a voice.
     *
     * A home screen widget is RemoteViews and cannot animate itself: the only
     * way it moves is somebody pushing it a new picture. Eight a second is
     * enough to read as movement and slow enough not to matter, and it only
     * runs while the microphone is open, which is seconds at a time.
     */
    private val pulse = object : Runnable {
        override fun run() {
            val m = mic ?: return
            Widget.level = Mic.shown(m.peak())
            Widget.refresh(this@Recorder)
            if (state == State.LISTENING) ui.postDelayed(this, 125)
        }
    }

    private fun become(next: State) {
        state = next
        Middle.touched()
        if (next != State.LISTENING) {
            ui.removeCallbacks(pulse)
            Widget.forget()
        }
        Widget.refresh(this)
        Tile.refresh()
    }
}
