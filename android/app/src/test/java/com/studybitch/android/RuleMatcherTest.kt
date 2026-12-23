package com.studybitch.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RuleMatcherTest {
    private val baseState = RuleState(
        locked = true,
        strictAllowlist = false,
        blockedPackages = setOf("com.instagram.android"),
        blockedDomains = setOf("reddit.com", "youtube.com/shorts"),
        allowDomains = setOf("youtube.com", "arxiv.org"),
        keywords = setOf("free online", "full game")
    )

    @Test
    fun appBlockingWorksOnlyWhenLocked() {
        assertTrue(RuleMatcher.evaluateApp("com.instagram.android", baseState).blocked)
        assertFalse(RuleMatcher.evaluateApp("com.instagram.android", baseState.copy(locked = false)).blocked)
        assertFalse(RuleMatcher.evaluateApp("org.wikipedia", baseState).blocked)
    }

    @Test
    fun browserDomainAndKeywordBlocking() {
        assertTrue(RuleMatcher.evaluateBrowserText("old.reddit.com/r/all", "", baseState).blocked)
        val kwHit = RuleMatcher.evaluateBrowserText("random-site.example", "Watch Show Free Online", baseState)
        assertTrue(kwHit.blocked)
        assertEquals("keyword", kwHit.reason)
        assertFalse(RuleMatcher.evaluateBrowserText("www.youtube.com/watch?v=1", "Physics Lecture", baseState).blocked)
    }

    @Test
    fun strictAllowlistBlocksNonStudyDomains() {
        val strict = baseState.copy(strictAllowlist = true)
        assertFalse(RuleMatcher.evaluateBrowserText("arxiv.org/abs/2401.00001", "", strict).blocked)
        assertTrue(RuleMatcher.evaluateBrowserText("x.com/home", "", strict).blocked)
    }

    @Test
    fun scheduleHandlesNormalOvernightAndDisabled() {
        val off = ScheduleConfig()
        assertFalse(RuleMatcher.isInSchedule(off, 1, 17 * 60))

        val day = ScheduleConfig(enabled = true, days = setOf(1, 2, 3, 4, 5), startMin = 16 * 60, endMin = 22 * 60)
        assertTrue(RuleMatcher.isInSchedule(day, 1, 16 * 60))
        assertFalse(RuleMatcher.isInSchedule(day, 5, 22 * 60))
        assertFalse(RuleMatcher.isInSchedule(day, 6, 17 * 60))

        val night = ScheduleConfig(enabled = true, days = setOf(1), startMin = 22 * 60, endMin = 6 * 60)
        assertTrue(RuleMatcher.isInSchedule(night, 1, 23 * 60))
        assertTrue(RuleMatcher.isInSchedule(night, 2, 5 * 60 + 30))
        assertFalse(RuleMatcher.isInSchedule(night, 2, 6 * 60))
    }
}
