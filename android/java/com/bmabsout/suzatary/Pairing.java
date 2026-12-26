/*
 * PAIRING: the generic APK asks a box it was given how that box wakes the
 * phone, before it keeps the box (`GET /api/portal`, app/api's
 * `wire::PortalPayload`). A 200 with that shape proves only that the gate
 * at this name admits this phone's login at its own `app_url`; it does not
 * prove that the host is a Suzatary box. Off the main thread; the caller
 * draws the outcome.
 */
package com.bmabsout.suzatary;

import android.content.Context;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.net.UnknownHostException;
import java.util.regex.Pattern;

import javax.net.ssl.HttpsURLConnection;
import javax.net.ssl.SSLException;

final class Pairing {

    /** The answer is a few dozen bytes; anything past this is not one. */
    private static final int MAX_BODY = 4096;

    /** `portal::Sender` on the box: the project's number. */
    private static final Pattern SENDER = Pattern.compile("[0-9]{1,20}");

    /** Why there is no box, as the string that tells the person what to do next; it takes the name asked. */
    static final class Refused extends Exception {
        final int words;

        Refused(int words) {
            this.words = words;
        }
    }

    private Pairing() {
    }

    /**
     * The box at `host`, as it answered. HTTPS only, like every request this app makes. With
     * Tailscale off, or with this app left out of it, the phone's own DNS does not know a
     * tailnet name, so those and a misspelt name are one failure here.
     */
    static Box ask(String host) throws Refused {
        try {
            return answered(host, answer(host));
        } catch (UnknownHostException e) {
            throw new Refused(R.string.pairing_no_such_name);
        } catch (SSLException | JSONException e) {
            throw new Refused(R.string.pairing_not_a_box);
        } catch (IOException e) {
            throw new Refused(R.string.pairing_no_answer);
        }
    }

    /**
     * Ask the paired box again what sends its push, since that can change after the pairing. With no
     * answer the last one holds. A profiled APK names its box and its sender itself.
     */
    static void again(Context context) {
        Box box = Box.of(context);
        if (box == null || box == Profile.BOX) {
            return;
        }
        try {
            Box.hear(context, ask(box.host));
        } catch (Refused no) {
            Log.i(Push.TAG, "the box did not say again what sends its push");
        }
    }

    private static String answer(String host) throws IOException, Refused {
        HttpsURLConnection c = (HttpsURLConnection) new URL("https://" + host + "/api/portal").openConnection();
        try {
            c.setRequestMethod("GET");
            c.setConnectTimeout(15000);
            c.setReadTimeout(15000);
            c.setRequestProperty("Accept", "application/json");
            int code = c.getResponseCode();
            if (code == 403) {
                throw new Refused(R.string.pairing_not_admitted);
            }
            if (code >= 500) {
                throw new Refused(R.string.pairing_no_answer);
            }
            if (code != 200) {
                throw new Refused(R.string.pairing_not_a_box);
            }
            return read(c.getInputStream());
        } finally {
            c.disconnect();
        }
    }

    private static Box answered(String host, String body) throws JSONException, Refused {
        JSONObject push = new JSONObject(body).getJSONObject("push");
        String kind = push.getString("kind");
        if ("none".equals(kind)) {
            return new Box(host, null);
        }
        String sender = push.getString("sender");
        if ("fcm".equals(kind) && SENDER.matcher(sender).matches()) {
            return new Box(host, sender);
        }
        throw new Refused(R.string.pairing_not_a_box);
    }

    private static String read(InputStream in) throws IOException {
        try {
            byte[] buffer = new byte[MAX_BODY];
            int got = 0;
            int n;
            while (got < buffer.length && (n = in.read(buffer, got, buffer.length - got)) > 0) {
                got += n;
            }
            return new String(buffer, 0, got, "UTF-8");
        } finally {
            in.close();
        }
    }
}
