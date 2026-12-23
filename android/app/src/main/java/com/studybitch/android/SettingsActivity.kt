package com.studybitch.android

import android.os.Bundle
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class SettingsActivity : AppCompatActivity() {

    private fun parseLines(input: EditText): List<String> =
        input.text.toString().lines().map { it.trim() }.filter { it.isNotEmpty() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_settings)

        val lockNote = findViewById<TextView>(R.id.settings_lock_note)
        val strictCb = findViewById<CheckBox>(R.id.strict_allowlist_cb)
        val schedCb = findViewById<CheckBox>(R.id.sched_enabled_cb)
        val schedStart = findViewById<EditText>(R.id.sched_start_input)
        val schedEnd = findViewById<EditText>(R.id.sched_end_input)
        val appsInput = findViewById<EditText>(R.id.apps_input)
        val kwInput = findViewById<EditText>(R.id.keywords_input)
        val domainsInput = findViewById<EditText>(R.id.domains_input)
        val allowInput = findViewById<EditText>(R.id.allow_input)
        val msg = findViewById<TextView>(R.id.settings_msg)

        val state = Store.getRuleState(this)
        val sched = Store.getSchedule(this)

        lockNote.text = if (state.locked) {
            "locked: you can add blocks/keywords. schedule edits need unlocking first."
        } else {
            "unlocked: full edit mode."
        }

        strictCb.isChecked = state.strictAllowlist
        schedCb.isChecked = sched.enabled
        schedStart.setText(RuleMatcher.formatMinutes(sched.startMin))
        schedEnd.setText(RuleMatcher.formatMinutes(sched.endMin))

        schedCb.isEnabled = !state.locked
        schedStart.isEnabled = !state.locked
        schedEnd.isEnabled = !state.locked

        appsInput.setText(state.blockedPackages.sorted().joinToString("\n"))
        kwInput.setText(state.keywords.sorted().joinToString("\n"))
        domainsInput.setText(state.blockedDomains.sorted().joinToString("\n"))
        allowInput.setText(state.allowDomains.sorted().joinToString("\n"))

        findViewById<Button>(R.id.save_settings_btn).setOnClickListener {
            val apps = parseLines(appsInput).map { it.lowercase() }.toSet()
            val domains = RuleMatcher.normalizeList(parseLines(domainsInput))
            val allow = RuleMatcher.normalizeList(parseLines(allowInput))
            val keywords = RuleMatcher.normalizeKeywords(parseLines(kwInput))

            Store.saveRules(this, strictCb.isChecked, apps, domains, allow, keywords)

            if (!Store.isEffectivelyLocked(this)) {
                val nextSched = sched.copy(
                    enabled = schedCb.isChecked,
                    startMin = RuleMatcher.parseTimeToMinutes(schedStart.text.toString(), sched.startMin),
                    endMin = RuleMatcher.parseTimeToMinutes(schedEnd.text.toString(), sched.endMin)
                )
                Store.saveSchedule(this, nextSched)
            }
            msg.text = "saved."
        }
    }
}
