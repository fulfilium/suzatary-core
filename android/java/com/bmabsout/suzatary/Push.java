/*
 * PUSH WITH NOTHING RUNNING: only Google's push service wakes a stopped app, so the app
 * registers and holds no thread, service or socket. No Firebase SDK (nix/apk.nix has no
 * Gradle): this file speaks the legacy C2DM/GCM registration the SDK still sends, each
 * extra with its source. A device that answers no token is without push, logged. The token
 * is no credential: the page reports it signed (web/src/app/pushtoken.ts).
 */
package com.bmabsout.suzatary;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.util.Log;

final class Push {

    static final String TAG = "SuzataryPush";

    /** Play Services. The one package that answers the registration intent. */
    private static final String GMS = "com.google.android.gms";

    static final String ACTION_REGISTER = "com.google.android.c2dm.intent.REGISTER";
    static final String ACTION_REGISTRATION = "com.google.android.c2dm.intent.REGISTRATION";
    static final String ACTION_RECEIVE = "com.google.android.c2dm.intent.RECEIVE";

    /** `|ID|1|`, the one request (decompiled `gms.iid`, MEDIUM); the parser takes the prefix as optional. */
    private static final String KID = "|ID|1|";

    static final String PREFS = "push";
    static final String KEY_TOKEN = "token";
    private static final String KEY_SENDER = "sender";
    private static final String KEY_AT = "token_at";

    /** Asked again weekly: Google rotates tokens silently, and the box forgets the ones FCM calls dead. */
    private static final long FRESH_MS = 7L * 24L * 60L * 60L * 1000L;

    private Push() {
    }

    private static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    /** Ask for a token unless the one on file is recent; off the main thread, and blocking on no answer. */
    static void ensure(Context ctx) {
        try {
            // A box that sends no push has no sender.
            Box box = Box.of(ctx);
            if (box == null || box.sender == null) {
                return;
            }
            SharedPreferences prefs = prefs(ctx);
            boolean sameSender = box.sender.equals(prefs.getString(KEY_SENDER, ""));
            boolean haveToken = !prefs.getString(KEY_TOKEN, "").isEmpty();
            long since = System.currentTimeMillis() - prefs.getLong(KEY_AT, 0L);
            if (sameSender && haveToken && since >= 0 && since < FRESH_MS) {
                return;
            }
            register(ctx, box.sender);
        } catch (Throwable e) {
            // No push is a degraded portal; a crash is a broken one.
            Log.w(TAG, "registration could not be started", e);
        }
    }

    /**
     * The registration intent. None of it is documented by Google:
     * - REGISTER to com.google.android.gms with `sender`, answered by `registration_id`: the
     *   C2DM/GCM protocol (`gcm.jar`, microG's PushRegisterService). HIGH.
     * - `app`, an empty IMMUTABLE PendingIntent: GMS reads the caller off it. HIGH.
     * - `subtype` / `X-subtype`: InstanceID's bundle (decompiled `gms.iid`). MEDIUM.
     * - `scope` "*", FirebaseInstanceId's. MEDIUM-HIGH; "FCM" and "GCM" are the next to try.
     * startService first, the broadcast when it finds none or the app is in the background.
     */
    private static void register(Context ctx, String sender) {
        Intent i = new Intent(ACTION_REGISTER);
        i.setPackage(GMS);
        i.putExtra("sender", sender);
        i.putExtra("subtype", sender);
        i.putExtra("X-subtype", sender);
        i.putExtra("scope", "*");
        i.putExtra("kid", KID);
        i.putExtra("app", PendingIntent.getBroadcast(ctx, 0, new Intent(), PendingIntent.FLAG_IMMUTABLE));
        boolean started = false;
        try {
            started = ctx.startService(i) != null;
        } catch (IllegalStateException | SecurityException e) {
            Log.i(TAG, "startService refused; broadcasting instead: " + e.getMessage());
        }
        if (!started) {
            ctx.sendBroadcast(i);
        }
        Log.i(TAG, "asked Play Services for a token (service=" + started + ")");
    }

    /** The reply: `registration_id`, maybe `kid:`-prefixed, or `error=` (MEDIUM, so parsed defensively). */
    static String tokenOf(Intent intent) {
        String error = intent.getStringExtra("error");
        if (error != null && !error.isEmpty()) {
            Log.w(TAG, "Play Services refused registration: " + error);
            return "";
        }
        String raw = intent.getStringExtra("registration_id");
        if (raw == null || raw.isEmpty()) {
            return "";
        }
        if (raw.startsWith("|")) {
            int mark = raw.indexOf("|:");
            if (mark < 0) {
                return "";
            }
            raw = raw.substring(mark + 2);
        }
        if (raw.startsWith("error=")) {
            Log.w(TAG, "Play Services refused registration: " + raw.substring(6));
            return "";
        }
        return raw;
    }

    /** Keep the token; MainActivity hears the write and hands it to the page. */
    static void accept(Context ctx, String token) {
        Box box = Box.of(ctx);
        if (box == null || box.sender == null) {
            return; // Play Services answered after this app's data was cleared
        }
        prefs(ctx).edit()
                .putString(KEY_TOKEN, token)
                .putString(KEY_SENDER, box.sender)
                .putLong(KEY_AT, System.currentTimeMillis())
                .apply();
    }

    /** The token Play Services gave for this box's sender, or null: no box yet, no push, or no answer yet. */
    static String token(Context ctx) {
        Box box = Box.of(ctx);
        SharedPreferences prefs = prefs(ctx);
        String token = prefs.getString(KEY_TOKEN, "");
        return box != null && box.sender != null && box.sender.equals(prefs.getString(KEY_SENDER, "")) && !token.isEmpty()
                ? token
                : null;
    }

    /** Where the token is kept, for a listener that hands each new one to the page. */
    static SharedPreferences kept(Context ctx) {
        return prefs(ctx);
    }
}
