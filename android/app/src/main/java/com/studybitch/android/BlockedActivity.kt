package com.studybitch.android

import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class BlockedActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_blocked)

        val headline = intent.getStringExtra("headline") ?: "nope. go study."
        val detail = intent.getStringExtra("detail") ?: "blocked while locked."

        findViewById<TextView>(R.id.blocked_headline).text = headline
        findViewById<TextView>(R.id.blocked_detail).text = detail

        findViewById<Button>(R.id.go_home_btn).setOnClickListener {
            val home = Intent(Intent.ACTION_MAIN).apply {
                addCategory(Intent.CATEGORY_HOME)
                flags = Intent.FLAG_ACTIVITY_NEW_TASK
            }
            startActivity(home)
            finish()
        }
    }
}
