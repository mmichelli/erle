package no.michelli.erle

import android.app.*
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.graphics.Point
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.view.*
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager.LayoutParams.*
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import kotlin.math.abs

/**
 * The control that floats by the field you type in, in any app.
 *
 * Press it and speak: the words go into the field. A number on it is how many words may be
 * wrong, and beside it is the first of them put right: one press takes it. Press the number, and
 * every one that is sure is put right at once, and the field is read in the keyboard's place. A
 * word the cursor is put in is offered on a strip on the keyboard. Hold it and the laptop's editor
 * reads the field. With no mistakes a pencil stands there instead of the number, to draw on the
 * field and talk about it. Nothing else here sends it anywhere.
 *
 * Without the accessibility service it cannot see a field. Then it is always there, and what is
 * said goes to the clipboard.
 */
class Bubble : Service() {

    private val ui = Handler(Looper.getMainLooper())
    private var state = Halo.Mood.WAITING

    companion object {
        /**
         * How long a pause has to be before the words go. Thinking mid-sentence is the point of
         * the thing: two seconds was tried, and it is a pause and not an ending.
         */
        const val HANG = 5f
        const val MOST = 120f

        /** After a key: soon for the words that are finished, and later for the one being typed. */
        private const val SOON = 120L
        private const val SETTLED = 600L
        private const val UNDO = 4000L

        /** A keyboard that is away no longer than this has not been put away. */
        private const val BLINK = 400L
        private const val AGAIN = 3000L

        /** An app that makes itself again has its field back within this. */
        private const val REMADE = 1500L

        /** More than this is not checked while it is typed. */
        private const val LONG = 20_000

        /** The cursor is where a fix put it for this long, and then where the writer does. */
        private const val OWN = 700L
        private const val SOMEONE = "Someone"

        private const val ACROSS = 43f      // dp: the control
        private const val AROUND = 10f      // and the room its shadow and the voice have around it
        /** No higher, or its shadow is cut off by the end of the window, and a wider window takes presses meant for the app under it. */
        private const val ABOVE = 3f
        private const val NUMBER = 32f

        /** Whether it belongs on screen: with the keyboard. A recording is never taken away because focus moved. */
        fun wanted(focused: Boolean, mood: Halo.Mood, watching: Boolean, here: Boolean = false, hidden: Boolean = false, keys: Boolean = true): Boolean = when {
            mood == Halo.Mood.LISTENING || mood == Halo.Mood.WORKING -> true
            // Erle's own pages have a ring of their own.
            here || hidden -> false
            !watching -> true
            else -> focused && keys
        }

        private var live: Bubble? = null
        private var here = false

        /** One of Erle's own pages came to the front, or left it. */
        fun here(on: Boolean) { here = on; again() }

        fun again() { live?.draw() }

        /** The app it is hidden in, if a field of that app has the caret or had it a moment ago. */
        fun hiddenHere(): String? = live?.run {
            left?.takeIf { (field != null || SystemClock.elapsedRealtime() - leftAt < AGAIN) && Config.hidden(this, it) }
        }

        const val CHANNEL = "erle.bubble.quiet"
        const val HIDE = "no.michelli.erle.HIDE"
        fun start(c: Context) { c.startForegroundService(Intent(c, Bubble::class.java)) }
        fun stop(c: Context) = c.stopService(Intent(c, Bubble::class.java))

        private fun wanted(c: Context) = Config.floating(c) && Mic.allowed(c) && android.provider.Settings.canDrawOverlays(c)

        /** Put it on screen if it was asked for and Android allows it. */
        fun asWanted(c: Context) { if (wanted(c)) start(c) }

        /** It was there before an update, and is not there yet. */
        private var due = false

        /** Whether it could be put back after an update just now. It cannot be with the phone locked, unless the accessibility service runs. */
        fun returns(c: Context) = live == null || Inserter.running() || !c.getSystemService(KeyguardManager::class.java).isKeyguardLocked

        /**
         * Put it back after an update, with none of Erle's pages in front. Android gives a service
         * the microphone then only if something of the app can be seen, or if its accessibility
         * service runs, which begins a moment later: see [ready]. So there is a window first, with
         * nothing in it, until the button is there. [over] is told when that is done.
         */
        fun back(c: Context, over: () -> Unit) {
            if (!wanted(c)) return over()
            due = true
            val windows = c.getSystemService(WindowManager::class.java)
            val seen = View(c)
            try {
                windows.addView(seen, WindowManager.LayoutParams(1, 1, TYPE_APPLICATION_OVERLAY, FLAG_NOT_FOCUSABLE or FLAG_NOT_TOUCHABLE, PixelFormat.TRANSLUCENT))
            } catch (e: Exception) { return over() }
            seen.postDelayed({ bring(c) }, 500)
            seen.postDelayed({ windows.removeViewImmediate(seen); over() }, 1500)
        }

        /** The accessibility service runs. */
        fun ready(c: Context) { if (due) bring(c) }

        /** Not as a foreground service from the start: Android ends the app if it then may not be one. */
        private fun bring(c: Context) {
            if (live == null) try { c.startService(Intent(c, Bubble::class.java)) } catch (e: IllegalStateException) { }
        }
    }

    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        if (i?.action == HIDE) {
            Config.saveFloating(this, false)
            stopSelf()
        } else if (live === this) {
            // Each time it is asked to start Android waits for this answer, and ends the app without it, also when it has run for long.
            try { startForeground(2, notice()) } catch (e: RuntimeException) { stopSelf() }
        }
        return START_NOT_STICKY
    }

    override fun onCreate() {
        super.onCreate()
        // Android does not give it the microphone now. It is back when Erle is opened.
        try { startForeground(2, notice()) } catch (e: RuntimeException) { return stopSelf() }
        live = this
        due = false
        Shelf.warm(this)
        Shelf.told += shelf
        Inserter.onField = { now -> ui.post { told(now) } }
        Middle.watch(this) {
            state == Halo.Mood.LISTENING || state == Halo.Mood.WORKING || spoken.waits || field?.keys != null || done != null || sheet.open
        }
        draw()
    }

    /** Made for a screen that has changed since. */
    private var stale = false
    private var changed = 0L

    /** Dark or light, or turned: all of it is made again, in the colours it is now. An open sheet is finished first. */
    override fun onConfigurationChanged(now: Configuration) {
        super.onConfigurationChanged(now)
        stale = true
        changed = SystemClock.elapsedRealtime()
        if (ui.hasCallbacks(lost)) holdOn()
        draw()
    }

    private fun notice(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, "Erle", NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) })
        val hide = PendingIntent.getService(
            this, 0, Intent(this, Bubble::class.java).setAction(HIDE),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setContentTitle("Erle")
            .setSmallIcon(R.drawable.ic_wave)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, "Hide", hide).build())
            .build()
    }

    override fun onDestroy() {
        live = null
        Middle.leave(this)
        Shelf.told -= shelf
        Inserter.onField = null
        ui.removeCallbacksAndMessages(null)
        mic?.stop()
        spoken.shelve()
        if (::sheet.isInitialized) sheet.close()
        takeDown()
        super.onDestroy()
    }

    // ── the field, and what was found in it ─────────────────────────────────

    private var field: Field? = null
    private var left: String? = null
    private var leftAt = 0L

    /** What may be wrong in the field, by the rules here, and what the editor said when it was asked. */
    private var finds: List<Find> = emptyList()
    private var edits: List<Find> = emptyList()
    private var checked: String? = null
    private var typing = false

    /** Words the writer has kept, by app. In memory only: they are out of somebody's messages. */
    private val kept = HashMap<String, MutableSet<String>>()

    /** The keyboard, until it has been away for a moment. */
    private var keys: Box? = null
    private val keysGone = Runnable {
        keys = null
        field = field?.copy(keys = null)
        sheet.close()
        // Back puts the keyboard away, and what stood in its place. A screen that turns does so too, for a moment.
        if (SystemClock.elapsedRealtime() - changed > REMADE) { shut(); done = null }
        draw()
    }

    /** What is asked about is closed, and nothing is answered. */
    private fun shut() {
        pointed = null
        other = null
        fixing = false
    }

    /** An app makes itself again when the screen turns or goes dark, and its field is away for a moment. A sheet stays for that. */
    private var away: Field? = null
    private val lost = Runnable { sheet.close(); told(away) }
    private fun holdOn() {
        ui.removeCallbacks(lost)
        ui.postDelayed(lost, if (SystemClock.elapsedRealtime() - changed < REMADE) REMADE else BLINK)
    }

    private fun told(seen: Field?) {
        val was = field
        if (sheet.open && !Asking.same(was, seen)) {
            away = seen
            ui.removeCallbacks(keysGone)
            if (!ui.hasCallbacks(lost)) holdOn()
            return
        }
        ui.removeCallbacks(lost)
        if (seen?.keys != null) { ui.removeCallbacks(keysGone); keys = seen.keys }
        else if (keys != null && !ui.hasCallbacks(keysGone)) ui.postDelayed(keysGone, BLINK)
        val now = seen?.copy(keys = keys)
        field = now
        if (now?.keys != null || was?.keys != null) Middle.touched()
        if (now == null) {
            if (was != null) { forget(); leftAt = SystemClock.elapsedRealtime() }
            draw()
            return
        }
        left = now.app
        Editor.look(this) { ui.post { draw() } }
        if (was == null || was.id != now.id && !sheet.open) {
            forget()
            settle()
        } else if (was.text != now.text) {
            finds = Finds.still(was.text, now.text, finds)
            edits = asks?.takeIf { it.first == now.text }?.second ?: Finds.still(was.text, now.text, edits)
            asks = null
            // Typing on closes the strip. A fix of ours does not.
            if (now.text != mine) { shut(); undo = null; done = null; typing = true }
            ui.removeCallbacks(check)
            ui.removeCallbacks(settled)
            if (now.text == mine) check.run() else { ui.postDelayed(check, SOON); ui.postDelayed(settled, SETTLED) }
        } else if ((was.at != now.at || was.from != now.from) && !typing && done == null && SystemClock.elapsedRealtime() - fixedAt > OWN) {
            shut()
            // The cursor was put in a word that is marked, or a word was chosen that has others.
            if (now.from == now.at) pointed = marks().filter { now.at in it.from..it.until }.minByOrNull { if (it.wrong) 0 else 1 }
            else if (Finds.word(now.text, minOf(now.from, now.at)) == minOf(now.from, now.at) until maxOf(now.from, now.at)) look(now.from)
            fixing = pointed != null
        }
        draw()
    }

    /** Other words for one that is right: the strip has them until something else is pressed. */
    private var other: Find? = null

    private fun look(at: Int) {
        val now = field ?: return
        val all = done
        shut()
        val word = Finds.word(now.text, at)
        if (word == null || shown().any { it.start <= word.last && word.first < it.end }) return draw()
        Shelf.others(this, now.text, word) { found ->
            // A word pressed in the field that is read, or chosen in the field itself. Neither may be gone meanwhile.
            if (field?.id != now.id || field?.text != now.text || done != all || all == null && field?.from == field?.at) return@others
            other = found
            fixing = found != null
            draw()
        }
    }

    /** When the cursor was moved by a fix, and not by the writer. */
    private var fixedAt = 0L

    private fun forget() {
        finds = emptyList()
        edits = emptyList()
        checked = null
        asks = null
        sheet.close()
        shut()
        undo = null
        done = null
        mine = null
        ui.removeCallbacks(check)
        ui.removeCallbacks(settled)
    }

    private val settled = Runnable { settle() }
    private fun settle() { typing = false; check.run(); draw() }

    private var retried: String? = null
    private val check: Runnable = Runnable {
        val now = field ?: return@Runnable
        if (now.text == checked || now.text.length > LONG || Config.hidden(this, now.app)) return@Runnable
        Shelf.checkOnce(this, now.text) { found ->
            ui.post {
                if (field?.id != now.id || field?.text != now.text) return@post
                if (found == null) {
                    // It did not answer. Once more for this text, or one that cannot start would be started for ever.
                    if (retried != now.text) { retried = now.text; ui.removeCallbacks(check); ui.postDelayed(check, AGAIN) }
                    return@post
                }
                finds = found
                checked = now.text
                draw()
            }
        }
    }

    /** What to show: not what was kept, and not the word that is still being typed. */
    private fun marks(): List<Find> {
        val now = field ?: return emptyList()
        val all = edits.ifEmpty { finds }
        return all.filterNot { it.name(now.text) in kept[now.app].orEmpty() || typing && it.end == now.at }
    }

    /** Those of them that may be wrong. */
    private fun shown() = marks().filter { it.wrong }

    // ── the windows ─────────────────────────────────────────────────────────

    /** Over the keyboard only the accessibility service may draw, so the windows are its, when it runs. */
    private var owner: Context? = null
    private val manager get() = owner!!.getSystemService(Context.WINDOW_SERVICE) as WindowManager
    private val up = HashMap<View, WindowManager.LayoutParams>()

    private lateinit var pill: LinearLayout
    private lateinit var number: TextView
    private lateinit var pencil: ImageView
    private lateinit var control: Control
    private lateinit var strip: Strip
    private lateinit var quick: Quick
    private lateinit var review: Review
    private lateinit var sheet: Pencil
    private lateinit var waves: Waves
    private lateinit var zone: TextView

    private fun dp(n: Float) = Look.dp(this, n)

    private fun make(on: Context) {
        owner = on
        number = Look.label(TextView(this), 17f, Look.ink(this)).apply {
            gravity = Gravity.CENTER
            fontFeatureSettings = "tnum"
        }
        pencil = ImageView(this).apply {
            setImageResource(R.drawable.ic_pencil)
            imageTintList = ColorStateList.valueOf(Look.ink(context))
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            setPadding(0, dp(8f), 0, dp(4f))
            contentDescription = "Pencil"
        }
        control = Control(this)
        pill = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = GradientDrawable().apply { cornerRadius = dp(ACROSS / 2).toFloat(); setColor(Look.float(this@Bubble)) }
            for (above in listOf(number, pencil)) addView(above, LinearLayout.LayoutParams(dp(ACROSS), dp(NUMBER)))
            // The voice swells past the circle, so the circle's view is larger than the circle.
            addView(control, LinearLayout.LayoutParams(dp(ACROSS + 2 * AROUND), dp(ACROSS + 2 * AROUND)).apply {
                val out = -dp(AROUND); setMargins(out, out, out, out)
            })
            clipChildren = false
            elevation = dp(ABOVE).toFloat()
        }
        strip = Strip(this, ::take, ::keep, ::someone) { field?.let { now -> undo?.let { undone(now, it) } } }
        strip.setOnTouchListener { _, e -> (e.actionMasked == MotionEvent.ACTION_OUTSIDE).also { if (it && fixing) { shut(); draw() } } }
        quick = Quick(this, ::take, ::keep, ::number)
        learnt = null
        review = Review(this, ::take, ::keep, ::turn, { other = null; pointed = it; draw() }, ::look, ::someone, ::undoAll, ::read)
        review.setOnTouchListener { _, e -> (e.actionMasked == MotionEvent.ACTION_OUTSIDE).also { if (it) ui.postDelayed(outside, 60) } }
        if (::sheet.isInitialized) sheet.close()
        sheet = Pencil(this, ::answered)
        waves = Waves(this)
        zone = Look.label(TextView(this), 17f, Look.ink(this)).apply { text = getString(R.string.hide); gravity = Gravity.CENTER }
        touch()
    }

    /** A press beside the review closes it. One on the number does too, and not twice. */
    private val outside = Runnable { read() }

    /** The pill in a frame with room for its shadow. */
    private val frame by lazy {
        FrameLayout(this).apply {
            val room = dp(AROUND)
            setPadding(room, room, room, room)
            clipChildren = false
            clipToPadding = false
        }
    }

    private fun params(wide: Int, high: Int, touchable: Boolean) = WindowManager.LayoutParams(
        wide, high,
        if (owner is Inserter) TYPE_ACCESSIBILITY_OVERLAY else TYPE_APPLICATION_OVERLAY,
        // Never focusable, or the field would lose the caret to it.
        FLAG_NOT_FOCUSABLE or FLAG_LAYOUT_IN_SCREEN or FLAG_LAYOUT_NO_LIMITS or if (touchable) FLAG_WATCH_OUTSIDE_TOUCH else FLAG_NOT_TOUCHABLE,
        PixelFormat.TRANSLUCENT).apply {
        gravity = Gravity.TOP or Gravity.START
        // Places are counted from the corner of the screen, as the places of fields are.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) fitInsetsTypes = 0
        layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                                    else LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
    }

    private fun put(view: View, x: Int, y: Int, wide: Int, high: Int, touchable: Boolean = true) {
        val p = up[view]
        if (p == null) {
            // With a real keyboard Android would shade the first button in it, which no key can press.
            (view as? ViewGroup)?.descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
            up[view] = params(wide, high, touchable).also { it.x = x; it.y = y; manager.addView(view, it) }
        } else if (p.x != x || p.y != y || p.width != wide || p.height != high) {
            p.x = x; p.y = y; p.width = wide; p.height = high
            manager.updateViewLayout(view, p)
        }
    }

    private fun drop(view: View) {
        if (up.remove(view) != null) try { manager.removeViewImmediate(view) } catch (e: Exception) { /* its service has gone, and it with that */ }
    }

    private fun takeDown() { under.none(); up.keys.toList().forEach(::drop) }

    private val screen: Box
        get() {
            val size = Point().also { @Suppress("DEPRECATION") manager.defaultDisplay.getRealSize(it) }
            return Box(0, dp(32f), size.x, size.y - dp(24f))
        }

    private fun draw() {
        val on = Inserter.over ?: this
        if (owner !== on || stale && !sheet.open) {
            if (owner != null) takeDown()
            stale = false
            dragging = false
            make(on)
            frame.removeAllViews()
            frame.addView(pill)
        }
        val now = field
        if (!wanted(now != null, state, Inserter.running(), here, now != null && Config.hidden(this, now.app), now?.keys != null)) { takeDown(); return }
        if (now != null && sheet.open) {
            under.none()
            listOf(frame, strip, quick, review, waves).forEach(::drop)
            sheet.show(now.text)
            return cover(sheet, now)
        }
        drop(sheet)

        val marks = marks()
        val found = marks.filter { it.wrong }
        control.mood = state
        control.good = now != null && found.isEmpty() && now.text == checked && now.text.isNotBlank()
        control.contentDescription = getString(if (state == Halo.Mood.LISTENING) R.string.stop else R.string.tap)
        number.text = found.size.toString()
        number.contentDescription = resources.getQuantityString(R.plurals.found, found.size, found.size)
        val above = Asking.above(now?.text, found.size, state, Config.editor(this))
        number.visibility = if (above == Asking.Above.NUMBER) View.VISIBLE else View.GONE
        pencil.visibility = if (above == Asking.Above.PENCIL) View.VISIBLE else View.GONE

        val all = done
        val open = if (all == null) marks else marks.filterNot { find -> all.words.any { find.from < it.end && it.start < find.until } }
        // Who did it is asked about when it is pressed, and never by itself.
        val next = other ?: pointed?.takeIf { it in open } ?: open.firstOrNull { it.wrong }
        if (next == null) fixing = false
        val back = undo
        var more = 0f
        if (now != null && all != null) {
            learn(all)
            review.show(now.text, all.words, open, next)
            more = if (next != null && Sides.needs(next)) 160f else if (review.teaches) 96f else 0f
            cover(review, now, more)
        } else drop(review)
        // A high review reaches over where the control stands, which has nothing to do meanwhile.
        if (more > 0 && state != Halo.Mood.LISTENING && state != Halo.Mood.WORKING) drop(frame) else if (!dragging) stand(now)
        when {
            now == null || all != null -> drop(strip)
            fixing -> { strip.offer(next!!, back != null); lay(now) }
            back != null -> { strip.say("Undo") { undone(now, back) }; lay(now) }
            word != null -> { strip.say(word!!); lay(now) }
            else -> drop(strip)
        }
        val one = Quick.of(found).takeIf { above == Asking.Above.NUMBER && all == null && !fixing && !typing && !dragging }
        if (one == null) drop(quick) else beside(one, found.count { it.certain } > 1)
        if (more > 0) { under.none(); drop(waves) } else underline(now, if (other == null) open else open + other!!, one ?: next.takeIf { fixing || all != null })
    }

    /** Beside the number, on the side with more room, and no lower: the field is there. */
    private fun beside(find: Find, all: Boolean) {
        val at = up[frame] ?: return
        val wide = quick.offer(find, all)
        val left = at.x + dp(AROUND)
        val right = left + dp(ACROSS)
        val x = if (screen.right - right >= left) right + dp(4f) else left - dp(4f) - wide
        put(quick, x, at.y + at.height - dp(AROUND + ACROSS + Quick.HIGH), wide, dp(Quick.HIGH))
    }

    /** Where it stands: where it was dragged to in this app, or by the field. */
    private fun stand(now: Field?) {
        val size = dp(ACROSS)
        val gap = dp(8f)
        val placed = Config.place(this, now?.app ?: "")
        val (x, y) = when {
            now == null -> up[frame]?.let { it.x + dp(AROUND) to it.y + it.height - dp(AROUND) - size } ?: placed ?: (screen.right - gap - size to screen.bottom * 2 / 3)
            placed != null -> placed.first to minOf(placed.second, (now.keys?.top ?: screen.bottom) - gap - size)
            else -> Place.of(now.box, now.keys, screen, now.buttons, size, dp(ACROSS + NUMBER), gap)
        }
        place(x, y)
    }

    /** Put the circle at [x], [y]. The number or the pencil goes on top of it, and the circle stays. */
    private fun place(x: Int, y: Int) {
        val size = dp(ACROSS)
        val more = if (number.visibility == View.VISIBLE || pencil.visibility == View.VISIBLE) dp(NUMBER) else 0
        val around = dp(AROUND)
        // Before it, so that the control is dragged over it and not under.
        if (zone !in up) { zone.visibility = View.GONE; put(zone, 0, low, MATCH_PARENT, dp(96f), touchable = false) }
        put(frame, x - around, y - more - around, size + 2 * around, size + more + 2 * around)
    }

    /** On the keyboard's own row of suggestions, so that it is never over the text. */
    private fun lay(now: Field) {
        val high = dp(Strip.HIGH)
        strip.most = maxOf(dp(96f), (now.keys?.height ?: dp(272f)) - high)
        val y = now.keys?.top ?: if (now.box.bottom + high < screen.bottom) now.box.bottom else now.box.top - high
        put(strip, 0, y, screen.right, WRAP_CONTENT)
    }

    /** In the keyboard's place, or as high as one where there is none. */
    private fun cover(view: View, now: Field, more: Float = 0f) {
        val keys = now.keys?.top ?: (screen.bottom - dp(272f))
        // What takes more room has it above the keyboard: the words are read here.
        val top = maxOf(screen.top, keys - dp(more))
        review.room((now.keys?.bottom ?: screen.bottom) - top)
        put(view, 0, top, screen.right, (now.keys?.bottom ?: screen.bottom) - top)
    }

    /** Where the waves stand, and when that is asked again: never where a word was ([Underlines]). */
    private val under = Underlines(
        where = { text, finds, at, done -> Inserter.where(text, finds, at) { seen -> ui.post { done(seen) } } },
        show = { all, offered ->
            waves.show(all, offered)
            if (all.isNotEmpty() && up.isNotEmpty()) put(waves, 0, 0, MATCH_PARENT, MATCH_PARENT, touchable = false)
        },
        later = { after, what -> ui.postDelayed(what, after) },
        never = { what -> ui.removeCallbacks(what) })

    private fun underline(now: Field?, found: List<Find>, offered: Find?) {
        if (now == null || found.isEmpty()) { under.none(); drop(waves); return }
        under.want(now, found.take(40), offered, typing)
    }

    // ── pressing, holding, dragging ─────────────────────────────────────────

    private var dragging = false

    private fun touch() {
        val slop = ViewConfiguration.get(this).scaledTouchSlop
        fun on(view: View, pressed: () -> Unit, held: () -> Unit) {
            var downX = 0f; var downY = 0f; var startX = 0; var startY = 0; var over = false
            val hold = Runnable { over = true; view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS); held() }
            view.setOnClickListener { pressed() }
            view.setOnTouchListener { _, e ->
                when (e.action) {
                    MotionEvent.ACTION_DOWN -> {
                        ui.removeCallbacks(outside)
                        val p = up[frame] ?: return@setOnTouchListener false
                        over = false
                        downX = e.rawX; downY = e.rawY
                        startX = p.x + dp(AROUND); startY = p.y + p.height - dp(AROUND) - dp(ACROSS)
                        ui.postDelayed(hold, ViewConfiguration.getLongPressTimeout().toLong())
                    }
                    MotionEvent.ACTION_MOVE -> {
                        val dx = (e.rawX - downX).toInt(); val dy = (e.rawY - downY).toInt()
                        if (!dragging && !over && (abs(dx) > slop || abs(dy) > slop)) { dragging = true; ui.removeCallbacks(hold) }
                        if (dragging) { drop(quick); place(startX + dx, startY + dy); aim(e.rawY.toInt()) }
                    }
                    MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                        ui.removeCallbacks(hold)
                        when {
                            dragging -> { dragging = false; dropped(startX + (e.rawX - downX).toInt(), startY + (e.rawY - downY).toInt(), e.rawY.toInt()) }
                            !over && e.action == MotionEvent.ACTION_UP -> view.performClick()
                        }
                    }
                }
                true
            }
        }
        on(control, ::toggle, ::edit)
        on(number, ::number, ::edit)
        on(pencil, ::pencil, ::edit)
    }

    private val low get() = screen.bottom + dp(24f) - dp(96f)

    /** Dragged down to here, it is hidden in this app. The tile brings it back. */
    private fun aim(y: Int) {
        if (field == null) return
        val there = y > low
        zone.setBackgroundColor(if (there) Look.ink(this) else Look.rule(this))
        zone.setTextColor(if (there) Look.onInk(this) else Look.ink(this))
        zone.visibility = View.VISIBLE
    }

    private fun dropped(x: Int, y: Int, finger: Int) {
        zone.visibility = View.GONE
        val app = field?.app
        if (app != null && finger > low) Config.hide(this, app, true)
        else Config.savePlace(this, app ?: "", x.coerceIn(0, screen.right - dp(ACROSS)), y.coerceIn(screen.top, screen.bottom - dp(ACROSS)))
        draw()
    }

    // ── fixing ──────────────────────────────────────────────────────────────

    private var fixing = false

    /** What the field reads because of a fix here, and what it read before. */
    private var mine: String? = null
    private var undo: String? = null

    /** The word the cursor was put in, and it is offered before the first. */
    private var pointed: Find? = null

    /** The field while it is put right, in the keyboard's place. */
    private var done: Fixed? = null

    /** The number was pressed: all that is sure, at once. What is left is asked about. */
    private fun number() {
        val now = field ?: return
        undo = null
        shut()
        if (done != null) read() else put(Finds.fixed(now.text, shown()))
    }

    /** The pencil was pressed: draw on the field and talk about it, in the keyboard's place. */
    private fun pencil() {
        val now = field ?: return
        undo = null
        word = null
        done = null
        shut()
        sheet.open(now.text)
        draw()
    }

    /** What the editor asks about the field, once it reads as here. */
    private var asks: Pair<String, List<Find>>? = null

    private fun answered(all: Fixed, questions: List<Find>) {
        if (all.text == field?.text) edits = questions else asks = all.text to questions
        put(all)
    }

    /** One of them, back to how it was written, or right again. */
    private fun turn(word: Put) {
        val now = field ?: return
        val app = now.app
        val all = done ?: return
        if (word.mine == word.right) return         // it was only moved
        kept.getOrPut(app) { HashSet() }.run {
            val names = listOf(word.mine, Find.place(now.text, word.start, word.mine))
            if (word.back) removeAll(names.toSet()) else addAll(names)
        }
        put(all.turned(word))
    }

    /** Done with reading it. For a moment it can still be taken back. */
    private fun read() {
        val all = done ?: return
        done = null
        shut()
        if (all.text != all.before) { undo = all.before; briefly() }
        draw()
    }

    /** As it was before the number was pressed, and all of it found again. */
    private fun undoAll() {
        val now = field ?: return
        val all = done ?: return
        kept[now.app]?.removeAll(all.words.filter { it.back }.flatMap { listOf(it.mine, Find.place(now.text, it.start, it.mine)) }.toSet())
        undone(now, all.before)
    }

    private fun put(all: Fixed) {
        val now = field ?: return
        done = all
        if (all.text == now.text) return draw()
        mine = all.text
        Inserter.back(now.text, all.text) { text ->
            ui.post {
                if (text == null) { copy(all.text); done = null; mine = null; word = "Copied"; briefly() }
                draw()
            }
        }
    }

    /** Something to say on the strip for a moment. */
    private var word: String? = null

    /** Undo stays as long as the next one is asked about, for it is beside it. */
    private val quiet: Runnable = Runnable { word = null; if (fixing) briefly() else { undo = null; draw() } }
    private fun briefly() { ui.removeCallbacks(quiet); ui.postDelayed(quiet, UNDO) }

    private fun take(find: Find, offer: String) {
        val now = field ?: return
        val (on, put) = find.with(offer)
        if (!now.text.startsWith(on.was, on.start)) return
        done?.let { shut(); return put(it.with(on, put)) }
        put(on, put, null)
    }

    /** Who did it is somebody who is typed: they are "Someone" in the field, chosen there to be typed over. */
    private fun someone(find: Find) {
        val now = field ?: return
        Shelf.turn(this, find, SOMEONE) { offer ->
            if (offer == null || field?.text != now.text || !now.text.startsWith(find.was, find.start)) return@turn
            done = null
            put(find, offer, offer.indexOf(SOMEONE, ignoreCase = true).takeIf { it >= 0 }?.let { it until it + SOMEONE.length })
        }
    }

    private fun put(find: Find, offer: String, chosen: IntRange?) {
        val now = field ?: return
        mine = now.text.replaceRange(find.start, find.end, offer)
        // The next one is asked about, where one was asked about before it.
        fixing = fixing && find.wrong
        pointed = null
        other = null
        fixedAt = SystemClock.elapsedRealtime()
        Inserter.fix(now.text, find, offer, chosen) { text ->
            ui.post {
                if (text == null) {
                    copy(now.text.replaceRange(find.start, find.end, offer))
                    fixing = false
                    word = "Copied"
                } else { undo = now.text; fixedAt = SystemClock.elapsedRealtime() }
                briefly()
                draw()
            }
        }
    }

    private fun keep(find: Find) {
        val now = field ?: return
        if (find.wrong) kept.getOrPut(now.app) { HashSet() } += find.name(now.text)
        shut()
        draw()
    }

    /** What is worth remembering of the words that are right now. Asked once for the same words. */
    private fun learn(all: Fixed) {
        val pairs = all.words.filter { it.slipped && !it.back && it.mine != it.right }.map { it.mine to it.right }
        if (pairs == learnt) return
        learnt = pairs
        review.remember(emptyList())
        Shelf.learnt(this, pairs) { if (learnt == pairs) { review.remember(it); draw() } }
    }
    private var learnt: List<Pair<String, String>>? = null

    private fun undone(now: Field, was: String) {
        undo = null
        done = null
        shut()
        fixedAt = SystemClock.elapsedRealtime()
        mine = was
        Inserter.back(now.text, was) { ui.post { draw() } }
    }

    /** Held: the laptop's editor reads the field. */
    private fun edit() {
        val now = field ?: return
        if (state != Halo.Mood.WAITING && state != Halo.Mood.GONE || now.text.isBlank()) return
        paint(Halo.Mood.WORKING)
        Thread {
            val read = Desk.suggests(this, now.text)
            ui.post {
                val same = field?.id == now.id && !sheet.open
                if (same && read.finds != null) { edits = Finds.still(now.text, field!!.text, read.finds); if (edits.isNotEmpty()) done = Fixed(field!!.text) }
                word = read.why
                if (word != null) briefly()
                paint(if (read.reached) Halo.Mood.WAITING else Halo.Mood.GONE)
            }
        }.start()
    }

    // ── speaking ────────────────────────────────────────────────────────────

    private var mic: Mic? = null
    private var detector: Detector? = null
    private var began = 0L

    /** What was said, and the field it was said into. */
    private val spoken: Spoken<String?> = Spoken.on(this, ui, { field?.id }) { heard, said ->
        if (!heard.away) land(heard, said.into)
        if (state != Halo.Mood.LISTENING) paint(if (heard.away) Halo.Mood.GONE else if (spoken.waits) Halo.Mood.WORKING else Halo.Mood.WAITING)
    }

    private val watch = object : Runnable {
        override fun run() {
            val m = mic ?: return
            val peak = m.peak()
            control.hear(Mic.shown(peak))
            val since = (SystemClock.elapsedRealtime() - began) / 1000f
            if (detector?.hear(Mic.loudness(peak), since) == Detector.Cut.SHIP) { send(); return }
            ui.postDelayed(this, 45)
        }
    }

    private fun paint(next: Halo.Mood) { state = next; draw() }

    private fun toggle() {
        when (state) {
            Halo.Mood.LISTENING -> send()
            Halo.Mood.WORKING -> { }
            else -> listen()
        }
    }

    private fun listen() {
        if (!Recorder.ready(this)) {
            startActivity(Intent(this, Setup::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return
        }
        val m = Mic(this, "bubble.ogg") { say(it); send() }
        if (!m.start()) { say("Couldn’t start the microphone"); return }
        mic = m
        began = SystemClock.elapsedRealtime()
        detector = Detector(hang = HANG, most = MOST)
        fixing = false
        paint(Halo.Mood.LISTENING)
        ui.post(watch)
    }

    private fun send() {
        val m = mic ?: return
        mic = null
        detector = null
        ui.removeCallbacks(watch)
        val voice = m.stop()
        if (voice == null || voice.size < Desk.ENOUGH) { paint(Halo.Mood.WAITING); return }
        paint(Halo.Mood.WORKING)
        spoken.say(voice)
    }

    /** The laptop has answered somebody else here. */
    private val shelf: () -> Unit = { if (state == Halo.Mood.GONE && !spoken.waits && Shelf.trouble == null) paint(Halo.Mood.WAITING) }

    private fun land(heard: Heard, into: String?) {
        when (heard) {
            is Heard.Silence -> say(heard.why)
            is Heard.Trouble -> say(if (heard.unheard) "${heard.why}. It’s kept for today’s note" else heard.why)
            is Heard.Words -> if (field?.id != into || !Inserter.insert(heard.text)) { copy(heard.text); say("Copied") }
        }
    }

    private fun copy(text: String) =
        (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Erle", text))

    private fun say(what: String) = Toast.makeText(this, what, Toast.LENGTH_LONG).show()
}
