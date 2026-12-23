package com.studybitch.android

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray
import org.json.JSONObject
import java.util.Calendar

object Store {
    private const val PREFS_NAME = "study_bitch_state"

    private const val K_LOCKED = "locked"
    private const val K_STRICT = "strict_allowlist"
    private const val K_UNLOCKED_UNTIL = "unlocked_until"
    private const val K_SESSION_UNTIL = "session_until"
    private const val K_SCHED_ENABLED = "sched_enabled"
    private const val K_SCHED_DAYS = "sched_days"
    private const val K_SCHED_START = "sched_start"
    private const val K_SCHED_END = "sched_end"
    private const val K_APPS = "blocked_apps"
    private const val K_DOMAINS = "blocked_domains"
    private const val K_ALLOW = "allow_domains"
    private const val K_KEYWORDS = "keywords"
    private const val K_SECRETS = "secrets_json"
    private const val K_SEALED = "sealed"

    val DEFAULT_APPS = setOf(
        "com.instagram.android",
        "com.twitter.android",
        "com.reddit.frontpage",
        "com.zhiliaoapp.musically",
        "com.ss.android.ugc.trill",
        "com.facebook.katana",
        "com.snapchat.android",
        "com.discord",
        "com.netflix.mediaclient",
        "in.startv.hotstar",
        "com.amazon.avod.thirdpartyclient",
        "tv.twitch.android.app",
        "com.pinterest"
    )

    val DEFAULT_DOMAINS = setOf(
        "instagram.com",
        "x.com",
        "twitter.com",
        "reddit.com",
        "tiktok.com",
        "facebook.com",
        "threads.net",
        "twitch.tv",
        "netflix.com",
        "hotstar.com",
        "primevideo.com",
        "youtube.com/shorts"
    )

    val DEFAULT_ALLOW = setOf(
        "scholar.google.com",
        "arxiv.org",
        "wikipedia.org",
        "docs.google.com",
        "drive.google.com",
        "meet.google.com",
        "notion.so",
        "github.com",
        "youtube.com"
    )

    val DEFAULT_KEYWORDS = setOf(
        "free online",
        "watch free",
        "full movie",
        "full game",
        "playthrough",
        "stand up comedy",
        "standup comedy",
        "reels",
        "memes"
    )

    private fun prefs(ctx: Context): SharedPreferences =
        ctx.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun nowSecs(): Long = System.currentTimeMillis() / 1000L

    fun isSealed(ctx: Context): Boolean = prefs(ctx).getBoolean(K_SEALED, false)

    fun saveSecrets(ctx: Context, s: SecretsState) {
        val arr = JSONArray()
        for (h in s.recoveryHashes) {
            arr.put(JSONObject().put("salt", h.saltHex).put("hash", h.hashHex))
        }
        val obj = JSONObject()
            .put("secret", s.secretBase32)
            .put("last_step", s.lastStep ?: JSONObject.NULL)
            .put("recovery", arr)
            .put("failed", s.failedAttempts)
            .put("locked_out_until", s.lockedOutUntil)
        prefs(ctx).edit()
            .putString(K_SECRETS, obj.toString())
            .putBoolean(K_SEALED, true)
            .apply()
    }

    fun loadSecrets(ctx: Context): SecretsState? {
        val raw = prefs(ctx).getString(K_SECRETS, null) ?: return null
        val obj = runCatching { JSONObject(raw) }.getOrNull() ?: return null
        val arr = obj.optJSONArray("recovery") ?: JSONArray()
        val hashes = mutableListOf<RecoveryHash>()
        for (i in 0 until arr.length()) {
            val item = arr.optJSONObject(i) ?: continue
            hashes.add(RecoveryHash(item.optString("salt"), item.optString("hash")))
        }
        val lastStep = if (obj.isNull("last_step")) null else obj.optLong("last_step")
        return SecretsState(
            secretBase32 = obj.optString("secret"),
            lastStep = lastStep,
            recoveryHashes = hashes,
            failedAttempts = obj.optInt("failed", 0),
            lockedOutUntil = obj.optLong("locked_out_until", 0L)
        )
    }

    fun getSchedule(ctx: Context): ScheduleConfig {
        val p = prefs(ctx)
        val dayStrs = p.getStringSet(K_SCHED_DAYS, setOf("1", "2", "3", "4", "5", "6")) ?: emptySet()
        return ScheduleConfig(
            enabled = p.getBoolean(K_SCHED_ENABLED, false),
            days = dayStrs.mapNotNull { it.toIntOrNull() }.toSet(),
            startMin = p.getInt(K_SCHED_START, 16 * 60),
            endMin = p.getInt(K_SCHED_END, 22 * 60)
        )
    }

    fun saveSchedule(ctx: Context, sched: ScheduleConfig): Boolean {
        if (isEffectivelyLocked(ctx)) return false
        prefs(ctx).edit()
            .putBoolean(K_SCHED_ENABLED, sched.enabled)
            .putStringSet(K_SCHED_DAYS, sched.days.map { it.toString() }.toSet())
            .putInt(K_SCHED_START, sched.startMin.coerceIn(0, 1439))
            .putInt(K_SCHED_END, sched.endMin.coerceIn(0, 1439))
            .apply()
        return true
    }

    fun getUnlockedUntil(ctx: Context): Long = prefs(ctx).getLong(K_UNLOCKED_UNTIL, 0L)
    fun getSessionUntil(ctx: Context): Long = prefs(ctx).getLong(K_SESSION_UNTIL, 0L)

    fun setLocked(ctx: Context, locked: Boolean, sessionMinutes: Int = 0) {
        val edit = prefs(ctx).edit().putBoolean(K_LOCKED, locked)
        if (locked) {
            edit.putLong(K_UNLOCKED_UNTIL, 0L)
            edit.putLong(K_SESSION_UNTIL, if (sessionMinutes > 0) nowSecs() + sessionMinutes * 60L else 0L)
        } else {
            edit.putLong(K_SESSION_UNTIL, 0L)
        }
        edit.apply()
    }

    fun setUnlockedForMinutes(ctx: Context, minutes: Int) {
        prefs(ctx).edit()
            .putBoolean(K_LOCKED, false)
            .putLong(K_SESSION_UNTIL, 0L)
            .putLong(K_UNLOCKED_UNTIL, nowSecs() + minutes * 60L)
            .apply()
    }

    /** reconciles timers and schedule cleanly on every check. */
    fun isEffectivelyLocked(ctx: Context): Boolean {
        val p = prefs(ctx)
        val now = nowSecs()
        var locked = p.getBoolean(K_LOCKED, true)
        var unlockedUntil = p.getLong(K_UNLOCKED_UNTIL, 0L)
        var sessionUntil = p.getLong(K_SESSION_UNTIL, 0L)

        if (!locked && unlockedUntil > 0L && now >= unlockedUntil) {
            locked = true
            unlockedUntil = 0L
            p.edit().putBoolean(K_LOCKED, true).putLong(K_UNLOCKED_UNTIL, 0L).apply()
        }

        if (locked && sessionUntil > 0L && now >= sessionUntil) {
            locked = false
            sessionUntil = 0L
            p.edit().putBoolean(K_LOCKED, false).putLong(K_SESSION_UNTIL, 0L).apply()
        }

        val sched = getSchedule(ctx)
        if (sched.enabled && unlockedUntil == 0L && sessionUntil == 0L) {
            val cal = Calendar.getInstance()
            val isoDay = when (cal.get(Calendar.DAY_OF_WEEK)) {
                Calendar.MONDAY -> 1
                Calendar.TUESDAY -> 2
                Calendar.WEDNESDAY -> 3
                Calendar.THURSDAY -> 4
                Calendar.FRIDAY -> 5
                Calendar.SATURDAY -> 6
                else -> 7
            }
            val minute = cal.get(Calendar.HOUR_OF_DAY) * 60 + cal.get(Calendar.MINUTE)
            val shouldLock = RuleMatcher.isInSchedule(sched, isoDay, minute)
            if (locked != shouldLock) {
                locked = shouldLock
                p.edit().putBoolean(K_LOCKED, shouldLock).apply()
            }
        }
        return locked
    }

    fun getRuleState(ctx: Context): RuleState {
        val p = prefs(ctx)
        return RuleState(
            locked = isEffectivelyLocked(ctx),
            strictAllowlist = p.getBoolean(K_STRICT, false),
            blockedPackages = p.getStringSet(K_APPS, DEFAULT_APPS) ?: DEFAULT_APPS,
            blockedDomains = p.getStringSet(K_DOMAINS, DEFAULT_DOMAINS) ?: DEFAULT_DOMAINS,
            allowDomains = p.getStringSet(K_ALLOW, DEFAULT_ALLOW) ?: DEFAULT_ALLOW,
            keywords = p.getStringSet(K_KEYWORDS, DEFAULT_KEYWORDS) ?: DEFAULT_KEYWORDS
        )
    }

    /** tighten-only while locked; full edit when unlocked. */
    fun saveRules(
        ctx: Context,
        strictAllowlist: Boolean,
        apps: Set<String>,
        domains: Set<String>,
        allow: Set<String>,
        keywords: Set<String>
    ) {
        val p = prefs(ctx)
        val cur = getRuleState(ctx)
        val edit = p.edit()
        if (cur.locked) {
            if (strictAllowlist) edit.putBoolean(K_STRICT, true)
            edit.putStringSet(K_APPS, cur.blockedPackages + apps)
            edit.putStringSet(K_DOMAINS, cur.blockedDomains + domains)
            edit.putStringSet(K_ALLOW, cur.allowDomains.intersect(allow))
            edit.putStringSet(K_KEYWORDS, cur.keywords + keywords)
        } else {
            edit.putBoolean(K_STRICT, strictAllowlist)
            edit.putStringSet(K_APPS, apps)
            edit.putStringSet(K_DOMAINS, domains)
            edit.putStringSet(K_ALLOW, allow)
            edit.putStringSet(K_KEYWORDS, keywords)
        }
        edit.apply()
    }
}
