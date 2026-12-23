package com.studybitch.android

import java.nio.ByteBuffer
import java.security.SecureRandom
import javax.crypto.Mac
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

data class RecoveryHash(
    val saltHex: String,
    val hashHex: String
)

data class SecretsState(
    val secretBase32: String,
    val lastStep: Long?,
    val recoveryHashes: List<RecoveryHash>,
    val failedAttempts: Int,
    val lockedOutUntil: Long
)

object TotpEngine {
    private const val BASE32_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
    private const val RECOVERY_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
    private const val PBKDF2_ITERS = 100_000
    private val rng = SecureRandom()

    fun constantTimeEq(a: ByteArray, b: ByteArray): Boolean {
        if (a.size != b.size) return false
        var diff = 0
        for (i in a.indices) {
            diff = diff or (a[i].toInt() xor b[i].toInt())
        }
        return diff == 0
    }

    fun base32Encode(input: ByteArray): String {
        val out = StringBuilder()
        var buffer = 0
        var bitsLeft = 0
        for (b in input) {
            buffer = (buffer shl 8) or (b.toInt() and 0xFF)
            bitsLeft += 8
            while (bitsLeft >= 5) {
                bitsLeft -= 5
                val idx = (buffer ushr bitsLeft) and 0x1F
                out.append(BASE32_ALPHABET[idx])
            }
        }
        if (bitsLeft > 0) {
            val idx = (buffer shl (5 - bitsLeft)) and 0x1F
            out.append(BASE32_ALPHABET[idx])
        }
        return out.toString()
    }

    fun base32Decode(input: String): ByteArray {
        var buffer = 0
        var bitsLeft = 0
        val out = ArrayList<Byte>()
        for (ch in input) {
            if (ch == '=' || ch == ' ' || ch == '\n' || ch == '\r' || ch == '\t') continue
            val idx = BASE32_ALPHABET.indexOf(ch.uppercaseChar())
            require(idx >= 0) { "invalid base32 char" }
            buffer = (buffer shl 5) or idx
            bitsLeft += 5
            if (bitsLeft >= 8) {
                bitsLeft -= 8
                out.add(((buffer ushr bitsLeft) and 0xFF).toByte())
            }
        }
        return out.toByteArray()
    }

    fun hexEncode(bytes: ByteArray): String = bytes.joinToString("") { "%02x".format(it) }

    fun hexDecode(hex: String): ByteArray {
        require(hex.length % 2 == 0) { "odd hex length" }
        return ByteArray(hex.length / 2) { i ->
            hex.substring(i * 2, i * 2 + 2).toInt(16).toByte()
        }
    }

    fun generateSecret(): String {
        val raw = ByteArray(20)
        rng.nextBytes(raw)
        return base32Encode(raw)
    }

    fun buildOtpAuthUri(secretBase32: String, account: String = "android"): String {
        val issuer = "study%2C%20bitch"
        val acct = account.replace(" ", "%20")
        return "otpauth://totp/$issuer:$acct?secret=$secretBase32&issuer=$issuer&algorithm=SHA1&digits=6&period=30"
    }

    fun totpCodeAtStep(secretBase32: String, step: Long, digits: Int = 6): String {
        val key = base32Decode(secretBase32)
        val mac = Mac.getInstance("HmacSHA1")
        mac.init(SecretKeySpec(key, "HmacSHA1"))
        val counter = ByteBuffer.allocate(8).putLong(step).array()
        val digest = mac.doFinal(counter)
        val offset = digest[19].toInt() and 0x0F
        val bin = ((digest[offset].toInt() and 0x7F) shl 24) or
            ((digest[offset + 1].toInt() and 0xFF) shl 16) or
            ((digest[offset + 2].toInt() and 0xFF) shl 8) or
            (digest[offset + 3].toInt() and 0xFF)
        var mod = 1
        repeat(digits) { mod *= 10 }
        return (bin % mod).toString().padStart(digits, '0')
    }

    fun verifyTotp(
        secretBase32: String,
        candidate: String,
        unixSecs: Long,
        lastStep: Long?,
        window: Int = 1
    ): Long? {
        val clean = candidate.trim().replace(" ", "")
        if (clean.length != 6 || !clean.all { it.isDigit() }) return null
        val currentStep = unixSecs / 30L
        for (delta in -window..window) {
            val step = currentStep + delta
            if (step < 0) continue
            if (lastStep != null && step <= lastStep) continue
            val expected = totpCodeAtStep(secretBase32, step, 6)
            if (constantTimeEq(clean.toByteArray(), expected.toByteArray())) {
                return step
            }
        }
        return null
    }

    private fun pbkdf2Sha256(password: String, salt: ByteArray): ByteArray {
        val spec = PBEKeySpec(password.toCharArray(), salt, PBKDF2_ITERS, 256)
        val skf = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
        return skf.generateSecret(spec).encoded
    }

    private fun normalizeRecovery(code: String): String =
        code.trim().uppercase().filter { it.isLetterOrDigit() }

    fun generateRecoveryCodes(count: Int = 8): Pair<List<String>, List<RecoveryHash>> {
        val plain = mutableListOf<String>()
        val hashes = mutableListOf<RecoveryHash>()
        repeat(count) {
            val raw = ByteArray(12)
            rng.nextBytes(raw)
            val chars = buildString {
                for (b in raw) {
                    val idx = (b.toInt() and 0xFF) % RECOVERY_ALPHABET.length
                    append(RECOVERY_ALPHABET[idx])
                }
            }
            plain.add("${chars.substring(0, 4)}-${chars.substring(4, 8)}-${chars.substring(8, 12)}")
            val salt = ByteArray(16)
            rng.nextBytes(salt)
            val hash = pbkdf2Sha256(chars, salt)
            hashes.add(RecoveryHash(hexEncode(salt), hexEncode(hash)))
        }
        return plain to hashes
    }

    fun consumeRecoveryCode(state: SecretsState, candidate: String): Pair<Boolean, SecretsState> {
        val norm = normalizeRecovery(candidate)
        if (norm.length != 12) return false to state
        val remaining = state.recoveryHashes.toMutableList()
        for (i in remaining.indices) {
            val entry = remaining[i]
            val salt = runCatching { hexDecode(entry.saltHex) }.getOrNull() ?: continue
            val expected = runCatching { hexDecode(entry.hashHex) }.getOrNull() ?: continue
            val derived = pbkdf2Sha256(norm, salt)
            if (constantTimeEq(derived, expected)) {
                remaining.removeAt(i)
                return true to state.copy(recoveryHashes = remaining)
            }
        }
        return false to state
    }

    data class VerifyResult(
        val ok: Boolean,
        val method: String?,
        val error: String?,
        val nextState: SecretsState
    )

    fun verifyWithBackoff(state: SecretsState, candidate: String, nowSecs: Long): VerifyResult {
        if (nowSecs < state.lockedOutUntil) {
            val wait = state.lockedOutUntil - nowSecs
            return VerifyResult(false, null, "too many wrong codes. wait ${wait}s.", state)
        }

        val step = verifyTotp(state.secretBase32, candidate, nowSecs, state.lastStep, 1)
        if (step != null) {
            return VerifyResult(
                true,
                "totp",
                null,
                state.copy(lastStep = step, failedAttempts = 0, lockedOutUntil = 0L)
            )
        }

        val (usedRecovery, afterRecovery) = consumeRecoveryCode(state, candidate)
        if (usedRecovery) {
            return VerifyResult(
                true,
                "recovery",
                null,
                afterRecovery.copy(failedAttempts = 0, lockedOutUntil = 0L)
            )
        }

        val fails = state.failedAttempts + 1
        val lockout = if (fails >= 5) {
            val shift = (fails - 5).coerceAtMost(4)
            val penalty = (60L shl shift).coerceAtMost(900L)
            nowSecs + penalty
        } else {
            0L
        }
        return VerifyResult(
            false,
            null,
            "wrong code.",
            state.copy(failedAttempts = fails, lockedOutUntil = lockout)
        )
    }
}
