/*
 * THE DEVICE'S SCREENSHOT SETTING, which this device alone holds. It is read before the first page
 * draws and kept until the person changes it in the Settings page, which asks MainActivity.Bridge.
 * The page keeps no copy: it reads the value from the shell's message.
 */
package com.bmabsout.suzatary;

import android.content.Context;
import android.content.SharedPreferences;
import android.view.Window;
import android.view.WindowManager;

final class Screenshots {

    private static final String PREFS = "device";
    private static final String KEY_ALLOWED = "screenshots";

    private Screenshots() {
    }

    /** The window is secure exactly when the person turned screenshots off; a device never asked allows them. */
    static boolean secure(Boolean allowed) {
        return Boolean.FALSE.equals(allowed);
    }

    static boolean allowed(Context context) {
        return !secure(stored(context));
    }

    static void apply(Context context, Window window) {
        if (secure(stored(context))) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
        }
    }

    static void keep(Context context, boolean allowed) {
        prefs(context).edit().putBoolean(KEY_ALLOWED, allowed).apply();
    }

    private static Boolean stored(Context context) {
        SharedPreferences prefs = prefs(context);
        return prefs.contains(KEY_ALLOWED) ? Boolean.valueOf(prefs.getBoolean(KEY_ALLOWED, true)) : null;
    }

    private static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }
}
