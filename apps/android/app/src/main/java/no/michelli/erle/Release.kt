package no.michelli.erle

import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.security.GeneralSecurityException
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.Signature
import java.security.spec.X509EncodedKeySpec
import java.util.Base64

/**
 * Whether there is a new Erle, and whether a download is it: docs/updates.md. The computers have
 * the same in crates/service/src/update.rs, and both are tried on the same cases.
 */
object Release {
    /** The key for tests. Anybody may have its other half, so a release that has it does not update. */
    const val TEST = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEA0o+wADg3h+K2mNGxIxKdDTsMCypar0XnKQhy/n0kZE2Jv632sLkMZgRZkeZ7Hsd1+tuA4N/msRxwMxFQrICCw=="

    /**
     * The public half of the key that signs releases, as `openssl pkey -pubout` writes it, on one
     * line. The same is in update.rs.
     */
    const val KEY = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEbDal9LupfSet1F/bfD5xt+Pm5lO1aDFuRQ8yyjfMDFhiYBWdromLLFc2bd9/krnwWVj9NA+QG7vX39B+Oqu1bA=="

    /** The key to check with, or null where nothing may be updated. */
    fun key(debug: Boolean, key: String = KEY): String? = key.takeIf { it != TEST || debug }

    /** What a release has for the phone. */
    data class New(val version: String, val size: Long, val sum: String) {
        /** Whether this download is the very file of the list. */
        fun fits(file: File): Boolean {
            if (file.length() != size) return false
            val sha = MessageDigest.getInstance("SHA-256")
            file.inputStream().use { from ->
                val some = ByteArray(1 shl 16)
                while (true) { val n = from.read(some); if (n < 0) break; sha.update(some, 0, n) }
            }
            return sha.digest().joinToString("") { "%02x".format(it) } == sum
        }
    }

    private val VERSION = Regex("([0-9]{1,4})\\.([0-9]{1,4})\\.([0-9]{1,4})")
    private val SUM = Regex("[0-9a-f]{64}")

    /** A version as one number that grows. Null if it is none. */
    private fun number(version: String): Long? =
        VERSION.matchEntire(version)?.destructured?.let { (major, minor, patch) -> (major.toLong() * 10_000 + minor.toLong()) * 10_000 + patch.toLong() }

    fun higher(version: String, here: String): Boolean {
        val (new, now) = (number(version) ?: return false) to (number(here) ?: return false)
        return new > now
    }

    private fun signed(list: ByteArray, sig: ByteArray, key: String): Boolean = try {
        Signature.getInstance("SHA256withECDSA").run {
            initVerify(KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(Base64.getDecoder().decode(key))))
            update(list)
            verify(sig)
        }
    } catch (e: GeneralSecurityException) { false } catch (e: IllegalArgumentException) { false }

    /**
     * What [list] has under the name [file], if [key] signed it and it is higher than the version
     * that is [here]. Nothing in it is read before the signature is right.
     */
    fun newer(list: ByteArray, sig: ByteArray, file: String, here: String, key: String): New? {
        if (!signed(list, sig, key)) return null
        return try {
            val told = JSONObject(list.decodeToString())
            val one = told.getJSONObject("files").getJSONObject(file)
            New(told.getString("version"), one.getLong("size"), one.getString("sha256"))
                .takeIf { higher(it.version, here) && it.size > 0 && SUM.matches(it.sum) }
        } catch (e: JSONException) { null }
    }
}
