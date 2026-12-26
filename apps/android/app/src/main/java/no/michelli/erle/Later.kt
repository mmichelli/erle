package no.michelli.erle

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context

/** What waits on the phone is sent when there is a network again, also with the app closed. */
class Later : JobService() {
    override fun onStartJob(p: JobParameters): Boolean {
        Shelf.sendNow(this) { done -> jobFinished(p, !done) }
        return true
    }

    override fun onStopJob(p: JobParameters) = true

    companion object {
        private const val JOB = 1

        fun wanted(c: Context, on: Boolean) {
            val jobs = c.getSystemService(JobScheduler::class.java)
            if (!on) { jobs.cancel(JOB); return }
            if (jobs.getPendingJob(JOB) != null) return
            jobs.schedule(JobInfo.Builder(JOB, ComponentName(c, Later::class.java))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setMinimumLatency(30_000)
                .setBackoffCriteria(60_000, JobInfo.BACKOFF_POLICY_EXPONENTIAL)
                .build())
        }
    }
}
