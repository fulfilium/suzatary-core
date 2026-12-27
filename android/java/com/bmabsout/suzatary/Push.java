/*
 * PUSH WITH NOTHING RUNNING: only Google's push service wakes a stopped app, so the app asks it
 * for a token and then holds no thread, service or socket. No Firebase SDK (nix/apk.nix has no
 * Gradle): this file asks as the SDK does, by a message to the service Play Services binds.
 * Google documents none of it. The intent REGISTER alone, the older way, gets no answer and no
 * error from Play Services 26.44. The token is no credential: the page reports it signed
 * (web/src/app/pushtoken.ts).
 */
package com.bmabsout.suzatary;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Message;
import android.os.Messenger;
import android.os.RemoteException;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

final class Push {

    static final String TAG = "SuzataryPush";

    /** Play Services. */
    private static final String GMS = "com.google.android.gms";

    private static final String ACTION_REGISTER = "com.google.android.c2dm.intent.REGISTER";
    static final String ACTION_RECEIVE = "com.google.android.c2dm.intent.RECEIVE";

    /** What Play Services last answered: a token of KEY_SENDER at KEY_AT, or since then KEY_DENIED. */
    static final String PREFS = "push";
    static final String KEY_TOKEN = "token";
    static final String KEY_DENIED = "denied";
    private static final String KEY_SENDER = "sender";
    private static final String KEY_AT = "token_at";

    /** Asked again weekly: Google rotates tokens silently, and the box forgets the ones FCM calls dead. */
    private static final long FRESH_MS = 7L * 24L * 60L * 60L * 1000L;

    /** The SDK's own wait. */
    private static final long ANSWER_SECONDS = 30L;

    /** Why there is no token, for the person: Google's own word, or this app's where Google said none. */
    private static final class Denied extends Exception {
        Denied(String why) {
            super(why);
        }
    }

    private Push() {
    }

    /** Ask for a token unless the one on file is recent. It waits for the answer, so off the main thread. */
    static synchronized void ensure(Context ctx) {
        Box box = Box.of(ctx);
        // A box that sends no push has no sender.
        if (box == null || box.sender == null) {
            return;
        }
        long since = System.currentTimeMillis() - kept(ctx).getLong(KEY_AT, 0L);
        if (token(ctx) != null && since >= 0 && since < FRESH_MS) {
            return;
        }
        SharedPreferences.Editor edit = kept(ctx).edit();
        try {
            edit.putString(KEY_TOKEN, ask(ctx, box.sender))
                    .putString(KEY_SENDER, box.sender)
                    .putLong(KEY_AT, System.currentTimeMillis())
                    .remove(KEY_DENIED);
        } catch (Denied no) {
            Log.w(TAG, "Play Services gave no token: " + no.getMessage());
            edit.putString(KEY_DENIED, no.getMessage());
        }
        // This app's data can be cleared while Play Services answers.
        if (Box.of(ctx) != null) {
            edit.apply();
        }
    }

    /**
     * The token of `sender`. One message to the service, `what` 1 with a `data` bundle, answered
     * through `replyTo` by a `data` bundle that holds `registration_id` or `error`.
     */
    private static String ask(Context ctx, String sender) throws Denied {
        Bundle asked = new Bundle();
        asked.putString("sender", sender);
        asked.putString("subtype", sender);
        asked.putString("X-subtype", sender);
        asked.putString("scope", "*");
        final Bundle request = new Bundle();
        request.putBoolean("oneWay", false);
        request.putString("pkg", ctx.getPackageName());
        request.putBundle("data", asked);
        final CompletableFuture<Bundle> answer = new CompletableFuture<>();
        final Messenger back = new Messenger(new Handler(Looper.getMainLooper(), new Handler.Callback() {
            @Override
            public boolean handleMessage(Message said) {
                answer.complete(said.getData());
                return true;
            }
        }));
        ServiceConnection line = new ServiceConnection() {
            @Override
            public void onServiceConnected(ComponentName name, IBinder service) {
                Message m = Message.obtain(null, 1, 1, 0);
                m.replyTo = back;
                m.setData(request);
                try {
                    new Messenger(service).send(m);
                } catch (RemoteException e) {
                    answer.completeExceptionally(e);
                }
            }

            @Override
            public void onServiceDisconnected(ComponentName name) {
            }
        };
        try {
            if (!ctx.bindService(new Intent(ACTION_REGISTER).setPackage(GMS), line, Context.BIND_AUTO_CREATE)) {
                throw new Denied("this phone has no Google Play services");
            }
            Bundle data = answer.get(ANSWER_SECONDS, TimeUnit.SECONDS).getBundle("data");
            if (data == null) {
                throw new Denied("its Google Play services do not know the request");
            }
            String token = data.getString("registration_id", "");
            if (token.isEmpty()) {
                throw new Denied(data.getString("error", "an answer with no address"));
            }
            return token;
        } catch (TimeoutException e) {
            throw new Denied("no answer in " + ANSWER_SECONDS + " seconds");
        } catch (ExecutionException | InterruptedException | SecurityException e) {
            throw new Denied(String.valueOf(e.getMessage()));
        } finally {
            ctx.unbindService(line);
        }
    }

    /** The token Play Services gave for this box's sender, or null. */
    private static String token(Context ctx) {
        Box box = Box.of(ctx);
        String token = kept(ctx).getString(KEY_TOKEN, "");
        return box != null && box.sender != null && box.sender.equals(kept(ctx).getString(KEY_SENDER, "")) && !token.isEmpty()
                ? token
                : null;
    }

    /** What the page is told of it, in the shape of `Token` in web/src/app/pushtoken.ts. */
    static JSONObject told(Context ctx) throws JSONException {
        String token = token(ctx);
        if (token != null) {
            return new JSONObject().put("type", "Held").put("token", token);
        }
        String denied = kept(ctx).getString(KEY_DENIED, "");
        return denied.isEmpty()
                ? new JSONObject().put("type", "Awaited")
                : new JSONObject().put("type", "Denied").put("e", denied);
    }

    /** Where the answer is kept, for a listener that hands each new one to the page. */
    static SharedPreferences kept(Context ctx) {
        return ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }
}
