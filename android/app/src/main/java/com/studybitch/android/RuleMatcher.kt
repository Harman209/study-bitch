package com.studybitch.android

data class ScheduleConfig(
    val enabled: Boolean = false,
    val days: Set<Int> = setOf(1, 2, 3, 4, 5, 6), // 1=Mon .. 7=Sun
    val startMin: Int = 16 * 60,
    val endMin: Int = 22 * 60
)

data class RuleState(
    val locked: Boolean,
    val strictAllowlist: Boolean,
    val blockedPackages: Set<String>,
    val blockedDomains: Set<String>,
    val allowDomains: Set<String>,
    val keywords: Set<String>
)

data class BlockVerdict(
    val blocked: Boolean,
    val reason: String?,
    val matched: String?
)

object RuleMatcher {
    fun normalizeDomain(raw: String): String {
        var s = raw.trim().lowercase()
        if (s.startsWith("https://")) s = s.removePrefix("https://")
        if (s.startsWith("http://")) s = s.removePrefix("http://")
        if (s.startsWith("www.")) s = s.removePrefix("www.")
        return s.trimEnd('/')
    }

    fun normalizeList(lines: Collection<String>): Set<String> =
        lines.map { normalizeDomain(it) }.filter { it.isNotEmpty() }.toSet()

    fun normalizeKeywords(lines: Collection<String>): Set<String> =
        lines.map { it.trim().lowercase() }.filter { it.isNotEmpty() }.toSet()

    fun isInSchedule(schedule: ScheduleConfig, dayOfWeekIso: Int, minuteOfDay: Int): Boolean {
        if (!schedule.enabled) return false
        val start = schedule.startMin
        val end = schedule.endMin
        if (start == end) return schedule.days.contains(dayOfWeekIso)
        return if (start < end) {
            schedule.days.contains(dayOfWeekIso) && minuteOfDay in start until end
        } else {
            val prevDay = if (dayOfWeekIso == 1) 7 else dayOfWeekIso - 1
            (schedule.days.contains(dayOfWeekIso) && minuteOfDay >= start) ||
                (schedule.days.contains(prevDay) && minuteOfDay < end)
        }
    }

    fun parseTimeToMinutes(raw: String, fallback: Int): Int {
        val parts = raw.trim().split(":")
        if (parts.size != 2) return fallback
        val h = parts[0].toIntOrNull() ?: return fallback
        val m = parts[1].toIntOrNull() ?: return fallback
        if (h !in 0..23 || m !in 0..59) return fallback
        return h * 60 + m
    }

    fun formatMinutes(total: Int): String {
        val safe = total.coerceIn(0, 1439)
        return "%02d:%02d".format(safe / 60, safe % 60)
    }

    private fun hostMatches(host: String, entry: String): Boolean {
        if (entry.contains("/")) {
            val idx = entry.indexOf('/')
            val eh = entry.substring(0, idx)
            val ep = entry.substring(idx)
            val hostOk = host == eh || host.endsWith(".$eh")
            return hostOk && ep.isNotEmpty()
        }
        return host == entry || host.endsWith(".$entry")
    }

    fun evaluateApp(pkg: String, state: RuleState): BlockVerdict {
        if (!state.locked) return BlockVerdict(false, null, null)
        return if (state.blockedPackages.contains(pkg.lowercase())) {
            BlockVerdict(true, "app", pkg)
        } else {
            BlockVerdict(false, null, null)
        }
    }

    fun evaluateBrowserText(urlOrBar: String, pageText: String, state: RuleState): BlockVerdict {
        if (!state.locked) return BlockVerdict(false, null, null)

        val rawUrl = urlOrBar.trim().lowercase()
        val hayText = pageText.trim().lowercase()

        // cold turkey-style keyword match on url bar or page title/text
        for (kw in state.keywords) {
            if (kw.isEmpty()) continue
            if (rawUrl.contains(kw) || (hayText.isNotEmpty() && hayText.contains(kw))) {
                return BlockVerdict(true, "keyword", kw)
            }
        }

        // extract host from bare url bar strings (e.g. "reddit.com/r/all" or "https://www.x.com")
        val cleaned = normalizeDomain(rawUrl)
        val slashIdx = cleaned.indexOf('/')
        val host = if (slashIdx >= 0) cleaned.substring(0, slashIdx) else cleaned
        val looksLikeHost = host.contains('.') && !host.contains(' ')

        if (!looksLikeHost) return BlockVerdict(false, null, null)

        // explicit path blocks always win
        for (entry in state.blockedDomains) {
            if (entry.contains('/') && cleaned.startsWith(entry)) {
                return BlockVerdict(true, "blocklist", entry)
            }
            if (entry.contains('/') && hostMatches(host, entry) && cleaned.startsWith(entry)) {
                return BlockVerdict(true, "blocklist", entry)
            }
        }

        if (state.strictAllowlist) {
            for (allow in state.allowDomains) {
                if (hostMatches(host, allow)) {
                    return BlockVerdict(false, null, allow)
                }
            }
            return BlockVerdict(true, "allowlist", host)
        }

        for (entry in state.blockedDomains) {
            if (!entry.contains('/') && hostMatches(host, entry)) {
                return BlockVerdict(true, "blocklist", entry)
            }
        }

        return BlockVerdict(false, null, null)
    }
}
