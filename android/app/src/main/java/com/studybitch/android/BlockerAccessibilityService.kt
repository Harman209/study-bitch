package com.studybitch.android

import android.accessibilityservice.AccessibilityService
import android.content.Intent
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo

class BlockerAccessibilityService : AccessibilityService() {

    private var lastBlockTimeMs = 0L

    private val browserPackages = setOf(
        "com.android.chrome",
        "com.brave.browser",
        "org.mozilla.firefox",
        "com.microsoft.emmx",
        "com.sec.android.app.sbrowser",
        "com.opera.browser",
        "com.kiwibrowser.browser"
    )

    private val urlBarViewIds = listOf(
        "com.android.chrome:id/url_bar",
        "com.brave.browser:id/url_bar",
        "com.microsoft.emmx:id/url_bar",
        "org.mozilla.firefox:id/mozac_browser_toolbar_url_view",
        "com.sec.android.app.sbrowser:id/location_bar_edit_text",
        "com.opera.browser:id/url_field",
        "com.kiwibrowser.browser:id/url_bar"
    )

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        event ?: return
        val pkg = event.packageName?.toString() ?: return
        if (pkg == packageName) return

        val state = Store.getRuleState(this)
        if (!state.locked) return

        // 1. guard Android Settings pages against disabling accessibility/device admin while locked
        if (pkg == "com.android.settings") {
            val text = collectNodeText(rootInActiveWindow, limit = 600).lowercase()
            val hitsSelf = text.contains("study, bitch") || text.contains("com.studybitch.android")
            val hitsDanger = text.contains("device admin") ||
                text.contains("accessibility") ||
                text.contains("uninstall") ||
                text.contains("force stop")
            if (hitsSelf && hitsDanger) {
                showBlocked("nope. unlock first.", "settings protection is on while locked.")
                return
            }
        }

        // 2. app blocker
        val appVerdict = RuleMatcher.evaluateApp(pkg, state)
        if (appVerdict.blocked) {
            showBlocked("nope. go study.", "blocked app: $pkg")
            return
        }

        // 2b. block youtube shorts inside the youtube app while leaving normal lectures open
        if (pkg == "com.google.android.youtube") {
            val root = rootInActiveWindow
            if (root != null && isYouTubeShortsScreen(root)) {
                showBlocked("no shorts right now.", "youtube shorts are blocked while locked.")
                return
            }
        }

        // 3. browser url + title/keyword blocker
        if (browserPackages.contains(pkg)) {
            val root = rootInActiveWindow ?: return
            val urlText = findUrlBarText(root) ?: ""
            val pageSnippet = collectNodeText(root, limit = 250)
            val webVerdict = RuleMatcher.evaluateBrowserText(urlText, pageSnippet, state)
            if (webVerdict.blocked) {
                val detail = when (webVerdict.reason) {
                    "keyword" -> "matched keyword: \"${webVerdict.matched}\""
                    "allowlist" -> "not on your study allowlist: ${webVerdict.matched}"
                    else -> "matched block rule: ${webVerdict.matched}"
                }
                showBlocked("nope. go study.", detail)
            }
        }
    }

    private fun isYouTubeShortsScreen(root: AccessibilityNodeInfo): Boolean {
        val shortsIds = listOf(
            "com.google.android.youtube:id/reel_player_page_container",
            "com.google.android.youtube:id/reel_watch_player",
            "com.google.android.youtube:id/reel_recycler"
        )
        for (id in shortsIds) {
            val nodes = root.findAccessibilityNodeInfosByViewId(id)
            if (!nodes.isNullOrEmpty()) return true
        }
        return false
    }

    private fun findUrlBarText(root: AccessibilityNodeInfo): String? {
        for (id in urlBarViewIds) {
            val nodes = root.findAccessibilityNodeInfosByViewId(id)
            if (!nodes.isNullOrEmpty()) {
                val text = nodes[0]?.text?.toString()
                if (!text.isNullOrBlank()) return text
            }
        }
        return null
    }

    private fun collectNodeText(node: AccessibilityNodeInfo?, limit: Int): String {
        if (node == null) return ""
        val sb = StringBuilder()
        val stack = ArrayDeque<AccessibilityNodeInfo>()
        stack.addLast(node)
        var visited = 0
        while (stack.isNotEmpty() && sb.length < limit && visited < 40) {
            val cur = stack.removeLast()
            visited++
            val t = cur.text?.toString()
            if (!t.isNullOrBlank()) {
                sb.append(t).append(' ')
            }
            for (i in 0 until cur.childCount) {
                cur.getChild(i)?.let { stack.addLast(it) }
            }
        }
        return sb.toString()
    }

    private fun showBlocked(headline: String, detail: String) {
        val now = System.currentTimeMillis()
        if (now - lastBlockTimeMs < 700L) return
        lastBlockTimeMs = now

        val intent = Intent(this, BlockedActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra("headline", headline)
            putExtra("detail", detail)
        }
        startActivity(intent)
    }

    override fun onInterrupt() {
        // nothing to clean up
    }
}
