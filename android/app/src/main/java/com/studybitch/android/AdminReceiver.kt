package com.studybitch.android

import android.app.admin.DeviceAdminReceiver
import android.content.Context
import android.content.Intent

class AdminReceiver : DeviceAdminReceiver() {
    override fun onDisableRequested(context: Context, intent: Intent): CharSequence {
        return if (Store.isEffectivelyLocked(context)) {
            "study, bitch is currently locked. unlock with your friend's 2fa code first."
        } else {
            "disabling uninstall guard."
        }
    }
}
