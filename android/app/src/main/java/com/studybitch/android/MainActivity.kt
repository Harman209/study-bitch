package com.studybitch.android

import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.Spinner
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {

    private val handler = Handler(Looper.getMainLooper())
    private val ticker = object : Runnable {
        override fun run() {
            render()
            handler.postDelayed(this, 1000L)
        }
    }

    private lateinit var badge: TextView
    private lateinit var meta: TextView
    private lateinit var unlockedPanel: LinearLayout
    private lateinit var unlockPanel: LinearLayout
    private lateinit var scheduleToggle: CheckBox
    private lateinit var msgText: TextView

    private val lockDurations = listOf("until 2fa" to 0, "1 hour" to 60, "2 hours" to 120, "4 hours" to 240)
    private val unlockDurations = listOf("15 min" to 15, "30 min" to 30, "60 min" to 60)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        badge = findViewById(R.id.status_badge)
        meta = findViewById(R.id.status_meta)
        unlockedPanel = findViewById(R.id.unlocked_panel)
        unlockPanel = findViewById(R.id.unlock_panel)
        scheduleToggle = findViewById(R.id.schedule_toggle)
        msgText = findViewById(R.id.msg_text)

        val lockSpinner = findViewById<Spinner>(R.id.lock_duration_spinner)
        lockSpinner.adapter = ArrayAdapter(
            this,
            android.R.layout.simple_spinner_dropdown_item,
            lockDurations.map { it.first }
        )
        lockSpinner.setSelection(2) // 2 hours default

        val unlockSpinner = findViewById<Spinner>(R.id.unlock_duration_spinner)
        unlockSpinner.adapter = ArrayAdapter(
            this,
            android.R.layout.simple_spinner_dropdown_item,
            unlockDurations.map { it.first }
        )
        unlockSpinner.setSelection(1) // 30 min default

        findViewById<Button>(R.id.lock_now_btn).setOnClickListener {
            val mins = lockDurations[lockSpinner.selectedItemPosition].second
            Store.setLocked(this, true, mins)
            msgText.text = if (mins > 0) "locked for ${mins / 60}h." else "locked."
            render()
        }

        scheduleToggle.setOnClickListener {
            val cur = Store.getSchedule(this)
            val ok = Store.saveSchedule(this, cur.copy(enabled = scheduleToggle.isChecked))
            if (!ok) {
                scheduleToggle.isChecked = cur.enabled
                msgText.text = "locked: unlock first to change schedule."
            } else {
                msgText.text = if (scheduleToggle.isChecked) "schedule enabled." else "schedule off."
            }
            render()
        }

        val codeInput = findViewById<EditText>(R.id.code_input)
        findViewById<Button>(R.id.unlock_btn).setOnClickListener {
            val secrets = Store.loadSecrets(this)
            if (secrets == null) {
                msgText.text = "not sealed yet. open setup & permissions first."
                return@setOnClickListener
            }
            val code = codeInput.text.toString().trim()
            val mins = unlockDurations[unlockSpinner.selectedItemPosition].second
            val res = TotpEngine.verifyWithBackoff(secrets, code, Store.nowSecs())
            Store.saveSecrets(this, res.nextState)
            if (res.ok) {
                codeInput.setText("")
                Store.setUnlockedForMinutes(this, mins)
                msgText.text = "unlocked for ${mins}m."
            } else {
                msgText.text = res.error ?: "wrong code."
            }
            render()
        }

        findViewById<Button>(R.id.settings_btn).setOnClickListener {
            startActivity(Intent(this, SettingsActivity::class.java))
        }

        findViewById<Button>(R.id.onboarding_btn).setOnClickListener {
            startActivity(Intent(this, OnboardingActivity::class.java))
        }

        if (!Store.isSealed(this)) {
            startActivity(Intent(this, OnboardingActivity::class.java))
        }
    }

    override fun onResume() {
        super.onResume()
        render()
        handler.post(ticker)
    }

    override fun onPause() {
        super.onPause()
        handler.removeCallbacks(ticker)
    }

    private fun fmtCountdown(untilSecs: Long): String {
        val left = (untilSecs - Store.nowSecs()).coerceAtLeast(0L)
        return "%02d:%02d".format(left / 60L, left % 60L)
    }

    private fun render() {
        val state = Store.getRuleState(this)
        val sched = Store.getSchedule(this)
        val mode = if (state.strictAllowlist) "allowlist (strict)" else "blocklist"

        badge.text = if (state.locked) "locked" else "unlocked"
        unlockedPanel.visibility = if (state.locked) View.GONE else View.VISIBLE
        unlockPanel.visibility = if (state.locked) View.VISIBLE else View.GONE
        scheduleToggle.isChecked = sched.enabled

        val timerLine = when {
            state.locked && Store.getSessionUntil(this) > 0L ->
                "\nsession ends in: ${fmtCountdown(Store.getSessionUntil(this))}"
            !state.locked && Store.getUnlockedUntil(this) > 0L ->
                "\nrelocks in: ${fmtCountdown(Store.getUnlockedUntil(this))}"
            else -> ""
        }

        meta.text = "mode: $mode\n" +
            "apps: ${state.blockedPackages.size} · domains: ${state.blockedDomains.size} · keywords: ${state.keywords.size}\n" +
            "schedule: ${if (sched.enabled) "${RuleMatcher.formatMinutes(sched.startMin)}-${RuleMatcher.formatMinutes(sched.endMin)}" else "off"}" +
            timerLine
    }
}
