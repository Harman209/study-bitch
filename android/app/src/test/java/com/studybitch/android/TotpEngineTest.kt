package com.studybitch.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TotpEngineTest {
    @Test
    fun rfc6238Sha1Vectors() {
        val secret = TotpEngine.base32Encode("12345678901234567890".toByteArray())
        assertEquals("94287082", TotpEngine.totpCodeAtStep(secret, 59L / 30L, 8))
        assertEquals("07081804", TotpEngine.totpCodeAtStep(secret, 1111111109L / 30L, 8))
        assertEquals("89005924", TotpEngine.totpCodeAtStep(secret, 1234567890L / 30L, 8))
    }

    @Test
    fun replayProtectionBlocksReuse() {
        val secret = TotpEngine.generateSecret()
        val now = 1_700_000_000L
        val code = TotpEngine.totpCodeAtStep(secret, now / 30L, 6)
        val step = TotpEngine.verifyTotp(secret, code, now, null, 1)
        assertNotNull(step)
        assertNull(TotpEngine.verifyTotp(secret, code, now, step, 1))
    }

    @Test
    fun recoveryCodeIsSingleUse() {
        val (plain, hashes) = TotpEngine.generateRecoveryCodes(2)
        val initial = SecretsState(TotpEngine.generateSecret(), null, hashes, 0, 0L)
        val (firstOk, afterFirst) = TotpEngine.consumeRecoveryCode(initial, plain[0])
        assertTrue(firstOk)
        assertEquals(1, afterFirst.recoveryHashes.size)
        val (secondOk, _) = TotpEngine.consumeRecoveryCode(afterFirst, plain[0])
        assertFalse(secondOk)
    }

    @Test
    fun backoffTriggersAfterFiveFailures() {
        var state = SecretsState(TotpEngine.generateSecret(), null, emptyList(), 0, 0L)
        repeat(5) {
            val res = TotpEngine.verifyWithBackoff(state, "000000", 1_700_000_000L)
            assertFalse(res.ok)
            state = res.nextState
        }
        assertTrue(state.lockedOutUntil > 1_700_000_000L)
        val blocked = TotpEngine.verifyWithBackoff(state, "000000", 1_700_000_005L)
        assertFalse(blocked.ok)
        assertTrue(blocked.error!!.contains("wait"))
    }
}
