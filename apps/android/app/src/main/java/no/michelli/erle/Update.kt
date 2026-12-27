package no.michelli.erle

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.FutureTask

/**
 * Erle keeps itself up to date, and nobody is asked: docs/updates.md, and what it promises is in
 * spec/Update.tla. It looks once a day, downloads where the network is not metered, and is put in
 * when nothing is in the [Middle]. Each of the three is a job of Android's, which waits for the
 * right moment by itself and goes on after a restart.
 */
class Update : JobService() {
    /** The jobs that Android wants back. */
    private val stopped = HashSet<Int>()

    override fun onStartJob(p: JobParameters): Boolean {
        synchronized(stopped) { stopped.remove(p.jobId) }
        line.execute {
            val done = try {
                when (p.jobId) {
                    GET -> get(this) { synchronized(stopped) { p.jobId in stopped } }
                    PUT -> put(this)
                    else -> look(this)
                }
            } catch (e: Exception) { false }
            Shelf.tell()
            jobFinished(p, !done)
        }
        return true
    }

    override fun onStopJob(p: JobParameters): Boolean {
        synchronized(stopped) { stopped.add(p.jobId) }
        return true
    }

    /** What the row in [Home] does. */
    enum class Row { ALLOW, ASK, DOWNLOAD }

    companion object {
        private const val FROM = "https://github.com/mmichelli/erle/releases/latest/download/"
        private const val NAME = "erle.apk"

        private const val LOOK = 2
        private const val NOW = 3
        private const val GET = 4
        private const val PUT = 5

        const val DAY = 24 * 60 * 60_000L

        /** So often a version is tried, and so long after one time comes the next. */
        const val MOST = 3
        private const val AGAIN = DAY - 4 * 60 * 60_000L

        /** All of it that takes time, one thing after the other. */
        private val line = Executors.newSingleThreadExecutor()
        private val ui = Handler(Looper.getMainLooper())

        // ── what is known ───────────────────────────────────────────────────

        private fun prefs(c: Context) = c.getSharedPreferences("update", Context.MODE_PRIVATE)

        /** Written before anything else is done: the program may end with the next line. */
        @SuppressLint("ApplySharedPref")
        private fun keep(c: Context, change: SharedPreferences.Editor.() -> Unit) { prefs(c).edit().apply(change).commit() }

        /** The version that is to be put in, if there is one. */
        private fun known(c: Context): Release.New? = prefs(c).run {
            Release.New(getString("version", null) ?: return null, getLong("size", 0), getString("sum", "")!!)
        }.takeIf { Release.higher(it.version, BuildConfig.VERSION_NAME) }

        private fun tries(c: Context, version: String) = prefs(c).getInt("tried $version", 0)
        private fun tried(c: Context, version: String) = keep(c) { putInt("tried $version", tries(c, version) + 1).putLong("last", System.currentTimeMillis()) }
        private fun untried(c: Context, version: String) = keep(c) { putInt("tried $version", tries(c, version) - 1).remove("last") }

        private fun file(c: Context, name: String = NAME) = File(File(c.cacheDir, "update").apply { mkdirs() }, name)
        private fun ready(c: Context, new: Release.New) = file(c).length() == new.size

        /** Where releases are. Another place is for tests, and is not in a release. */
        private fun from(c: Context) = if (BuildConfig.DEBUG) prefs(c).getString("from", FROM)!! else FROM

        // ── when ────────────────────────────────────────────────────────────

        /** False if it is asked for already: to ask again would end the one that runs. */
        private fun job(c: Context, id: Int, how: JobInfo.Builder.() -> Unit): Boolean {
            val jobs = c.getSystemService(JobScheduler::class.java)
            if (jobs.getPendingJob(id) != null) return false
            jobs.schedule(JobInfo.Builder(id, ComponentName(c, Update::class.java)).setPersisted(true).apply(how).build())
            return true
        }

        /** Erle was opened, or is new: look every day from now on, and now if a day has passed. */
        fun daily(c: Context) {
            if (Release.key(BuildConfig.DEBUG) == null) return
            // The first of these days begins at once.
            if (job(c, LOOK) { setPeriodic(DAY).setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY) }) return
            if (System.currentTimeMillis() - prefs(c).getLong("looked", 0) in 0 until DAY) next(c)
            else job(c, NOW) { setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY) }
        }

        /** What is to be done with the version that is known. */
        private fun next(c: Context) {
            val new = known(c) ?: return
            if (tries(c, new.version) >= MOST || System.currentTimeMillis() - prefs(c).getLong("last", 0) in 0 until AGAIN) return
            // In use now, it is asked again when it may have been left alone for long enough.
            if (ready(c, new)) job(c, PUT) { setMinimumLatency(1000).setBackoffCriteria(Middle.STILL + 60_000, JobInfo.BACKOFF_POLICY_LINEAR) }
            else job(c, GET) { setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED).setRequiresStorageNotLow(true) }
        }

        // ── the three jobs. False: again later ──────────────────────────────

        private fun look(c: Context): Boolean {
            val key = Release.key(BuildConfig.DEBUG) ?: return true
            val list = Fetch.small(from(c) + "latest.json", BuildConfig.DEBUG)
            val sig = Fetch.small(from(c) + "latest.sig", BuildConfig.DEBUG)
            val now = System.currentTimeMillis()
            keep(c) { putLong("looked", now) }
            if (list != null && sig != null) Release.newer(list, sig, NAME, BuildConfig.VERSION_NAME, key)?.let { new ->
                if (new != known(c)) {
                    file(c).parentFile!!.listFiles()?.forEach { it.delete() }
                    keep(c) {
                        // Since when there is something newer, whichever it is.
                        if (known(c) == null) putLong("since", now)
                        putString("version", new.version).putLong("size", new.size).putString("sum", new.sum).remove("last")
                    }
                }
            }
            next(c)
            return true
        }

        private fun get(c: Context, stop: () -> Boolean): Boolean {
            val new = known(c) ?: return true
            val part = file(c, "part")
            when (Fetch.into(part, from(c) + NAME, new.size, BuildConfig.DEBUG, stop)) {
                Fetch.End.CUT -> return false
                Fetch.End.NOT -> return true
                Fetch.End.WHOLE -> {}
            }
            if (new.fits(part)) part.renameTo(file(c)) else { part.delete(); tried(c, new.version); return true }
            next(c)
            return true
        }

        private fun put(c: Context): Boolean {
            val new = known(c) ?: return true
            if (!allowed(c) || !silent || tries(c, new.version) >= MOST) return true
            if (!onUi { free(c) }) return false
            if (!new.fits(file(c))) { file(c).delete(); next(c); return true }
            return hand(c, new, asked = false)
        }

        // ── to Android ──────────────────────────────────────────────────────

        /** Whether it can be put in without a question at all. */
        private val silent = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S

        private fun allowed(c: Context) = c.packageManager.canRequestPackageInstalls()

        /** Whether nothing would be in the way of it now, and nothing would be missing afterwards. */
        private fun free(c: Context) = !Middle.busy() && Bubble.returns(c)

        private fun <T> onUi(what: () -> T): T = FutureTask(what).also { ui.post(it) }.get()

        /** What was handed over without a question and is not in yet, and how to take it back. */
        private var handed: (() -> Unit)? = null

        /** The writer began something. Android listens to this until it has begun itself. */
        fun recall() {
            handed?.invoke()
            handed = null
        }

        /**
         * Hand it over. False if the writer began something meanwhile. It is counted first, so that
         * one that ends the program is not tried for ever. [asked] is that the writer pressed for it.
         */
        private fun hand(c: Context, new: Release.New, asked: Boolean): Boolean {
            val installer = c.packageManager.packageInstaller
            installer.mySessions.forEach { try { installer.abandonSession(it.sessionId) } catch (e: Exception) { } }
            val id = installer.createSession(PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
                setAppPackageName(c.packageName)
                setSize(new.size)
                if (silent && !asked) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            })
            installer.openSession(id).use { session ->
                session.openWrite(NAME, 0, new.size).use { to ->
                    file(c).inputStream().use { it.copyTo(to) }
                    session.fsync(to)
                }
                val told = PendingIntent.getBroadcast(c, id, Intent(c, Updated::class.java).putExtra(Updated.VERSION, new.version).putExtra(Updated.ASKED, asked),
                    PendingIntent.FLAG_UPDATE_CURRENT or if (silent) PendingIntent.FLAG_MUTABLE else 0)
                Shelf.settle(c)
                Asks.settle()
                if (asked) { session.commit(told.intentSender); return true }
                tried(c, new.version)
                // On the thread where everything begins, so that nothing begins between the two.
                val gone = onUi {
                    val free = free(c)
                    if (free) {
                        handed = { back(c, id, new.version) }
                        session.commit(told.intentSender)
                    }
                    free
                }
                if (!gone) back(c, id, new.version)
                return gone
            }
        }

        /** It is not to be put in now, and that was no try. */
        private fun back(c: Context, id: Int, version: String) {
            try { c.packageManager.packageInstaller.abandonSession(id) } catch (e: Exception) { return }     // too late
            line.execute { untried(c, version); next(c) }
        }

        // ── the row ─────────────────────────────────────────────────────────

        fun row(ready: Boolean, allowed: Boolean, asks: Boolean, since: Long, now: Long): Row? = when {
            ready && !allowed -> Row.ALLOW
            ready && asks -> Row.ASK
            now - since > 3 * DAY -> Row.DOWNLOAD
            else -> null
        }

        /** Whether there is something about the update that only the writer can do. */
        fun row(c: Context): Row? {
            val new = known(c) ?: return null
            val asks = !silent || prefs(c).getString("asks", null) == new.version
            return row(ready(c, new), allowed(c), asks, prefs(c).getLong("since", 0), System.currentTimeMillis())
        }

        fun press(c: Context) {
            when (row(c)) {
                Row.ALLOW -> c.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${c.packageName}")))
                Row.DOWNLOAD -> c.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(from(c) + NAME)))
                Row.ASK -> line.execute {
                    val new = known(c.applicationContext) ?: return@execute
                    try {
                        if (new.fits(file(c))) hand(c.applicationContext, new, asked = true) else { file(c).delete(); next(c) }
                    } catch (e: Exception) { }      // the row is still there
                    Shelf.tell()
                }
                null -> {}
            }
        }

        // ── what came of it ─────────────────────────────────────────────────

        /** This is the new one. Nothing is left of what was known before it. */
        fun replaced(c: Context) {
            if (known(c) == null) {
                keep(c) { for (key in prefs(c).all.keys) if (key != "looked" && key != "from") remove(key) }
                file(c).parentFile!!.deleteRecursively()
            }
            daily(c)
        }

        /** It was answered, so there is nothing to take back. */
        fun answered() { handed = null }

        /** Android wants to ask, though it was told that it need not: then the writer has to press for it. */
        fun asks(c: Context, session: Int, version: String) {
            keep(c) { putString("asks", version) }
            c.packageManager.packageInstaller.abandonSession(session)
        }

        /** Android does not take this one, and would not tomorrow. */
        fun refused(c: Context, version: String) {
            keep(c) { putInt("tried $version", MOST) }
            file(c).delete()
        }
    }
}

/** Told by Android what came of an update, and by the new Erle that it is there. */
class Updated : BroadcastReceiver() {
    companion object {
        const val VERSION = "version"
        const val ASKED = "asked"
    }

    override fun onReceive(c: Context, i: Intent) {
        if (i.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
            Update.replaced(c)
            val going = goAsync()
            Bubble.back(c) { going.finish() }
            return
        }
        val version = i.getStringExtra(VERSION) ?: return
        Update.answered()
        when (i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION ->
                if (i.getBooleanExtra(ASKED, false)) @Suppress("DEPRECATION") i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)?.let { c.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                else Update.asks(c, i.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, 0), version)
            PackageInstaller.STATUS_FAILURE_BLOCKED, PackageInstaller.STATUS_FAILURE_CONFLICT,
            PackageInstaller.STATUS_FAILURE_INCOMPATIBLE, PackageInstaller.STATUS_FAILURE_INVALID -> Update.refused(c, version)
        }
        Shelf.tell()
    }
}
