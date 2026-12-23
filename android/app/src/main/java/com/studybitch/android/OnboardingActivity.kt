package com.studybitch.android

import android.app.admin.DevicePolicyManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter

class OnboardingActivity : AppCompatActivity() {

    private var pendingSecret: String = ""
    private var pendingPlainCodes: List<String> = emptyList()
    private var pendingHashes: List<RecoveryHash> = emptyList()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_onboarding)

        val msg = findViewById<TextView>(R.id.ob_msg)
        val qrSection = findViewById<LinearLayout>(R.id.qr_section)
        val sealedText = findViewById<TextView>(R.id.sealed_text)

        findViewById<Button>(R.id.perm_accessibility_btn).setOnClickListener {
            startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
        }

        findViewById<Button>(R.id.perm_admin_btn).setOnClickListener {
            val admin = ComponentName(this, AdminReceiver::class.java)
            val intent = Intent(DevicePolicyManager.ACTION_ADD_DEVICE_ADMIN).apply {
                putExtra(DevicePolicyManager.EXTRA_DEVICE_ADMIN, admin)
                putExtra(
                    DevicePolicyManager.EXTRA_ADD_EXPLANATION,
                    "adds friction so study, bitch can't be casually uninstalled while locked."
                )
            }
            startActivity(intent)
        }

        findViewById<Button>(R.id.perm_battery_btn).setOnClickListener {
            val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
            if (!pm.isIgnoringBatteryOptimizations(packageName)) {
                val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                    data = Uri.parse("package:$packageName")
                }
                startActivity(intent)
            } else {
                msg.text = "battery optimization is already off."
            }
        }

        if (Store.isSealed(this)) {
            qrSection.visibility = View.GONE
            sealedText.visibility = View.VISIBLE
        } else {
            pendingSecret = TotpEngine.generateSecret()
            val uri = TotpEngine.buildOtpAuthUri(pendingSecret, "android")
            val (plain, hashes) = TotpEngine.generateRecoveryCodes(8)
            pendingPlainCodes = plain
            pendingHashes = hashes

            findViewById<ImageView>(R.id.qr_image).setImageBitmap(renderQrBitmap(uri, 440))
            findViewById<TextView>(R.id.secret_text).text = pendingSecret
            findViewById<TextView>(R.id.recovery_codes_text).text = plain.joinToString("\n")

            findViewById<Button>(R.id.share_codes_btn).setOnClickListener {
                val body = "keep these somewhere safe. each code unlocks study, bitch once.\n\n" +
                    pendingPlainCodes.joinToString("\n") +
                    "\n\n(delete from sent after sending.)"
                val share = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_SUBJECT, "study, bitch recovery codes")
                    putExtra(Intent.EXTRA_TEXT, body)
                }
                startActivity(Intent.createChooser(share, "send recovery codes"))
            }

            findViewById<Button>(R.id.copy_codes_btn).setOnClickListener {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                cm.setPrimaryClip(ClipData.newPlainText("recovery", pendingPlainCodes.joinToString("\n")))
                msg.text = "copied recovery codes."
            }

            val verifyInput = findViewById<EditText>(R.id.verify_code_input)
            findViewById<Button>(R.id.verify_seal_btn).setOnClickListener {
                val code = verifyInput.text.toString().trim()
                val step = TotpEngine.verifyTotp(pendingSecret, code, Store.nowSecs(), null, 1)
                if (step != null) {
                    Store.saveSecrets(
                        this,
                        SecretsState(
                            secretBase32 = pendingSecret,
                            lastStep = step,
                            recoveryHashes = pendingHashes,
                            failedAttempts = 0,
                            lockedOutUntil = 0L
                        )
                    )
                    Store.setLocked(this, true, 0)
                    pendingSecret = ""
                    pendingPlainCodes = emptyList()
                    pendingHashes = emptyList()
                    qrSection.visibility = View.GONE
                    sealedText.visibility = View.VISIBLE
                    msg.text = "sealed. you're locked in."
                } else {
                    msg.text = "code didn't match. check phone clock and try again."
                }
            }
        }

        findViewById<Button>(R.id.done_btn).setOnClickListener {
            finish()
        }
    }

    private fun renderQrBitmap(content: String, size: Int): Bitmap {
        val matrix = QRCodeWriter().encode(content, BarcodeFormat.QR_CODE, size, size)
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.RGB_565)
        for (x in 0 until size) {
            for (y in 0 until size) {
                bmp.setPixel(x, y, if (matrix[x, y]) Color.parseColor("#0A0A0A") else Color.parseColor("#F2F2F2"))
            }
        }
        return bmp
    }
}
