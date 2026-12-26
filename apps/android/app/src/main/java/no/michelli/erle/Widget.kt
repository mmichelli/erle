package no.michelli.erle

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import android.widget.RemoteViews

/**
 * The home screen button. One tap starts, one tap stops.
 *
 * It shows state because it has to: with the phone in a pocket and the words
 * landing on another machine, the dot is the only thing that says whether it
 * is listening.
 */
class Widget : AppWidgetProvider() {

    companion object {
        const val TAP = "no.michelli.erle.TAP"

        /**
         * The last stretch of microphone readings, oldest first.
         *
         * Halo builds its wave out of a rolling buffer of levels, one arc per
         * sample, which is what makes the button's edge bubble rather than
         * simply thicken. A widget throws its Halo away after every frame, so
         * that buffer has to live somewhere that survives: here. Each frame
         * replays it into a fresh ring.
         */
        private val heard = FloatArray(Halo.POINTS)
        private var at = 0

        @Volatile var level = 0f
            set(v) {
                field = v
                at = (at + 1) % Halo.POINTS
                heard[at] = v
            }

        fun forget() {
            java.util.Arrays.fill(heard, 0f)
            at = 0
            level = 0f
            Halo.roll()
        }

        fun refresh(c: Context) {
            val m = AppWidgetManager.getInstance(c)
            val ids = m.getAppWidgetIds(ComponentName(c, Widget::class.java))
            for (id in ids) draw(c, m, id)
        }

        /**
         * The same face the floating button wears.
         *
         * Three drawables lived here once, which meant two places deciding
         * what a colour means, and they drifted: the button learned that
         * resting has its own colour and this did not.
         */
        fun moodOf(state: Recorder.Companion.State) = when (state) {
            Recorder.Companion.State.LISTENING -> Halo.Mood.LISTENING
            Recorder.Companion.State.SENDING -> Halo.Mood.WORKING
            Recorder.Companion.State.IDLE -> Halo.Mood.WAITING
        }

        /**
         * [Halo], drawn once into a bitmap.
         *
         * RemoteViews cannot hold a custom view, but it can hold a picture of
         * one, and a picture of the real thing is closer than a second set of
         * drawables trying to look like it.
         */
        private fun face(c: Context, mood: Halo.Mood, side: Int): Bitmap {
            val ring = Halo(c).apply {
                // The marker at rest, the instrument while it is working, which
                // is exactly what the floating button does when it grows. The
                // bubbly edge is the instrument; the marker is a plain circle
                // and always was.
                snap = true       // a picture has no time to ease through
                solid = mood == Halo.Mood.WAITING || mood == Halo.Mood.GONE
                this.mood(mood)
                // Oldest first, so the wave arrives in the order it was heard.
                for (i in 1..Halo.POINTS) hear(heard[(at + i) % Halo.POINTS])
                measure(View.MeasureSpec.makeMeasureSpec(side, View.MeasureSpec.EXACTLY),
                        View.MeasureSpec.makeMeasureSpec(side, View.MeasureSpec.EXACTLY))
                layout(0, 0, side, side)
            }
            val bmp = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888)
            ring.draw(Canvas(bmp))
            return bmp
        }

        /**
         * The word underneath, or none.
         *
         * A home screen labels everything already, so a circle captioned "Tap
         * to talk" is the instruction the circle is giving, printed in the one
         * place nobody is reading. It says something only while it is doing
         * something, which are the two states you cannot see from the drawing
         * alone.
         */
        fun wordFor(state: Recorder.Companion.State): String? = when (state) {
            Recorder.Companion.State.LISTENING -> "Listening"
            Recorder.Companion.State.SENDING -> "Sending"
            Recorder.Companion.State.IDLE -> null
        }

        private fun draw(c: Context, m: AppWidgetManager, id: Int) {
            val v = RemoteViews(c.packageName, R.layout.widget)
            // Bigger than the floating button, which is the one difference
            // between them. The stroke is a fixed width now, so the same ring
            // at a larger size is the same ring, not a heavier one.
            //
            val side = (88 * c.resources.displayMetrics.density).toInt()
            v.setImageViewBitmap(R.id.dot, face(c, moodOf(Recorder.state), side))
            val word = wordFor(Recorder.state)
            v.setViewVisibility(R.id.word, if (word == null) View.GONE else View.VISIBLE)
            if (word != null) v.setTextViewText(R.id.word, word)
            val tap = Intent(c, Widget::class.java).setAction(TAP)
            v.setOnClickPendingIntent(R.id.root, PendingIntent.getBroadcast(
                c, 0, tap, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE))
            m.updateAppWidget(id, v)
        }
    }

    override fun onUpdate(c: Context, m: AppWidgetManager, ids: IntArray) {
        for (id in ids) draw(c, m, id)
    }

    override fun onReceive(c: Context, intent: Intent) {
        super.onReceive(c, intent)
        if (intent.action == TAP) {
            if (Recorder.ready(c)) Recorder.toggle(c)
            else c.startActivity(Intent(c, Setup::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }
}
