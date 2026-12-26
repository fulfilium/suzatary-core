/*
 * THE BOX THIS APP OPENS: a profiled APK's (Profile.java, nix/apk.nix), or the one the
 * generic APK was given at its pairing screen and Pairing confirmed.
 */
package com.bmabsout.suzatary;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;

import java.util.regex.Pattern;

final class Box {

    /** The box's MagicDNS name, as the box's `app_url` names it. */
    final String host;

    /** The Firebase project's number Play Services registers against; null when the box sends no push. */
    final String sender;

    static final String PREFS = "box";

    /** The authority of the link Settings shows as a QR code: `suzatary://box/<host>`. */
    static final String AUTHORITY = "box";

    private static final String KEY_HOST = "host";
    private static final String KEY_SENDER = "sender";

    /** A DNS name of two or more labels, lower case. No scheme, port or path. */
    private static final Pattern HOST =
            Pattern.compile("[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+");

    Box(String host, String sender) {
        this.host = host;
        this.sender = sender;
    }

    /** The home page. No port: Android verifies an app's links over https on 443 only. */
    String https() {
        return "https://" + host + "/";
    }

    /** Whether `url` is one of this box's pages, over either scheme. */
    boolean holds(Uri url) {
        String scheme = url.getScheme();
        return ("https".equals(scheme) || "http".equals(scheme)) && host.equals(url.getHost());
    }

    /** The box this app opens, or null while a generic APK has not been given one. */
    static Box of(Context context) {
        if (Profile.BOX != null) {
            return Profile.BOX;
        }
        SharedPreferences prefs = prefs(context);
        String host = prefs.getString(KEY_HOST, "");
        return host.isEmpty() ? null : new Box(host, prefs.getString(KEY_SENDER, null));
    }

    /** Keep `box`, once it answered Pairing; commit, since the app opens it right after. */
    static void keep(Context context, Box box) {
        prefs(context).edit().putString(KEY_HOST, box.host).putString(KEY_SENDER, box.sender).commit();
    }

    /** Keep what the box now says of its push. The host is not written, so an answer after a wipe brings no box back. */
    static void hear(Context context, Box answered) {
        prefs(context).edit().putString(KEY_SENDER, answered.sender).commit();
    }

    /** The box a `suzatary://box/<host>` link names, or null for any other link or a host that is no DNS name. */
    static String hostIn(Uri link) {
        if (link == null || !"suzatary".equals(link.getScheme()) || !AUTHORITY.equals(link.getAuthority())) {
            return null;
        }
        java.util.List<String> parts = link.getPathSegments();
        return parts.size() == 1 ? hostOf(parts.get(0)) : null;
    }

    /** The host a person typed, lower case and trimmed, or null when it is no DNS name. */
    static String hostOf(CharSequence typed) {
        String host = typed.toString().trim().toLowerCase(java.util.Locale.ROOT);
        return host.length() <= 253 && HOST.matcher(host).matches() ? host : null;
    }

    private static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }
}
