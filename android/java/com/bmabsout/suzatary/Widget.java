/*
 * THE HOME SCREEN'S FIVE MOST OWED, a rendering of `GET /api/fold?limit=5`: every number is
 * the box's string, never multiplied (`web/src/view/format.ts` is the one renderer of a
 * fulfillment), every line the stored body. HTTPS, no credential, no writes. Offline, it
 * shows its last rows and their age; the page's wipe deletes them (MainActivity.forget).
 */
package com.bmabsout.suzatary;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.util.Log;
import android.view.View;
import android.widget.RemoteViews;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.URL;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;

import javax.net.ssl.HttpsURLConnection;

public final class Widget extends AppWidgetProvider {

    private static final String TAG = "SuzataryWidget";

    /** Five, cut by the box (`routes::most_owed`), never here. */
    private static final int ROWS = 5;

    /** `limit` is `query::fold_limit`, pinned by `app/cli/tests/reads.rs`. */
    private static final String ENDPOINT = "api/fold?limit=" + ROWS;

    /** A five-entry fold is a few kilobytes. Anything past this is not one. */
    private static final int MAX_BODY = 256 * 1024;

    /** One line of a todo, on a home screen. Cut, not wrapped. */
    private static final int MAX_LINE = 160;

    static final String PREFS = "widget";
    private static final String KEY_FOLD = "fold";
    private static final String KEY_AT = "fetched_at";

    /** Ask the widgets to redraw (a push means the chain moved): a broadcast, since the caller may not fetch. */
    static void refresh(Context context) {
        try {
            AppWidgetManager manager = AppWidgetManager.getInstance(context);
            ComponentName us = new ComponentName(context, Widget.class);
            int[] ids = manager.getAppWidgetIds(us);
            if (ids == null || ids.length == 0) {
                return;
            }
            context.sendBroadcast(
                    new Intent(AppWidgetManager.ACTION_APPWIDGET_UPDATE)
                            .setComponent(us)
                            .putExtra(AppWidgetManager.EXTRA_APPWIDGET_IDS, ids));
        } catch (Throwable e) {
            // A failed refresh must not crash the notification.
            Log.w(TAG, "could not ask the widgets to refresh", e);
        }
    }

    /** ⚠️ The main thread: goAsync holds the process for the read, and finish() releases it. */
    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] widgets) {
        final PendingResult pending = goAsync();
        final Context app = context.getApplicationContext();
        final int[] ids = widgets.clone();
        new Thread(
                        new Runnable() {
                            @Override
                            public void run() {
                                try {
                                    draw(app, ids);
                                } catch (Throwable e) {
                                    Log.w(TAG, "the widget could not be drawn", e);
                                } finally {
                                    pending.finish();
                                }
                            }
                        },
                        "suzatary-widget")
                .start();
    }

    /** Fetch, or draw the last fold this phone saw: the cache is the failure mode, as in `web/src/app/cache.ts`. */
    private static void draw(Context context, int[] ids) {
        Box box = Box.of(context);
        if (box == null) {
            RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget);
            views.removeAllViews(R.id.widget_rows);
            views.setViewVisibility(R.id.widget_note, View.VISIBLE);
            views.setTextViewText(R.id.widget_note, context.getString(R.string.widget_unpaired));
            views.setOnClickPendingIntent(R.id.widget_heading, launches(context));
            AppWidgetManager.getInstance(context).updateAppWidget(ids, views);
            return;
        }
        SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        String payload = "";
        try {
            payload = fetch(box);
        } catch (IOException e) {
            Log.i(TAG, "the box did not answer: " + e.getMessage());
        }
        long at;
        boolean stale;
        if (payload.isEmpty()) {
            payload = prefs.getString(KEY_FOLD, "");
            at = prefs.getLong(KEY_AT, 0L);
            stale = true;
        } else {
            at = System.currentTimeMillis();
            prefs.edit().putString(KEY_FOLD, payload).putLong(KEY_AT, at).apply();
            stale = false;
        }

        List<Row> rows = rowsOf(payload);
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget);
        // The previous fold's rows are removed, not appended to.
        views.removeAllViews(R.id.widget_rows);
        for (Row row : rows) {
            views.addView(R.id.widget_rows, row.draw(context, box));
        }
        views.setViewVisibility(R.id.widget_note, rows.isEmpty() || stale ? View.VISIBLE : View.GONE);
        // Never reached, stale, or empty, in that order: an empty cache says nothing about today.
        if (payload.isEmpty()) {
            views.setTextViewText(R.id.widget_note, context.getString(R.string.widget_unreachable));
        } else if (stale) {
            views.setTextViewText(R.id.widget_note, context.getString(R.string.widget_stale, when(context, at)));
        } else if (rows.isEmpty()) {
            views.setTextViewText(R.id.widget_note, context.getString(R.string.widget_nothing));
        }
        // The heading opens the list.
        views.setOnClickPendingIntent(R.id.widget_heading, opens(context, box.https(), 0));
        AppWidgetManager.getInstance(context).updateAppWidget(ids, views);
    }

    /** When the rows on screen were true, in the phone's own clock format. */
    private static String when(Context context, long at) {
        if (at == 0L) {
            return "?";
        }
        return android.text.format.DateFormat.getTimeFormat(context).format(new Date(at));
    }

    /** One row, as the box's strings; `value` is never rounded (see the header). */
    private static final class Row {

        private final String todo;
        private final String value;
        private final String body;

        private Row(String todo, String value, String body) {
            this.todo = todo;
            this.value = value;
            this.body = body;
        }

        /**
         * A tap opens `#/todo/<id>` with the class named, not left to App Link verification.
         * addView, not addStableView (API 31; the floor is 26).
         */
        private RemoteViews draw(Context context, Box box) {
            RemoteViews view = new RemoteViews(context.getPackageName(), R.layout.widget_row);
            view.setTextViewText(R.id.widget_row_value, value);
            view.setTextViewText(R.id.widget_row_body, body);
            view.setOnClickPendingIntent(
                    R.id.widget_row,
                    opens(context, box.https() + "#/todo/" + Uri.encode(todo), todo.hashCode()));
            return view;
        }
    }

    /** IMMUTABLE, and UPDATE_CURRENT since the fold moves; the todo's hash keeps rows apart. */
    private static PendingIntent opens(Context context, String url, int code) {
        Intent open =
                new Intent(Intent.ACTION_VIEW, Uri.parse(url)).setClass(context, MainActivity.class);
        return PendingIntent.getActivity(
                context, code, open, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    /** The app itself, where a phone with no box yet is asked for one. */
    private static PendingIntent launches(Context context) {
        Intent open = new Intent(context, MainActivity.class).setAction(Intent.ACTION_MAIN);
        return PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE);
    }

    /** `org.json`, the platform's parser (no Maven in nix/apk.nix); `opt*` throughout, so a bad row is skipped. */
    private static List<Row> rowsOf(String payload) {
        List<Row> rows = new ArrayList<>();
        if (payload.isEmpty()) {
            return rows;
        }
        try {
            JSONArray entries = new JSONObject(payload).optJSONArray("entries");
            if (entries == null) {
                return rows;
            }
            for (int i = 0; i < entries.length() && rows.size() < ROWS; i++) {
                JSONObject entry = entries.optJSONObject(i);
                if (entry == null) {
                    continue;
                }
                String todo = entry.optString("todo", "");
                if (todo.isEmpty()) {
                    continue;
                }
                JSONObject authored = entry.optJSONObject("authored");
                String body = authored == null ? "" : authored.optString("body", "");
                rows.add(new Row(todo, number(entry), line(body.isEmpty() ? todo : body)));
            }
        } catch (JSONException e) {
            Log.w(TAG, "the fold did not parse; showing what there is", e);
        }
        return rows;
    }

    /** `Entry.value` as printed; null is an empty cell. */
    private static String number(JSONObject entry) {
        Object value = entry.opt("value");
        return value == null || JSONObject.NULL.equals(value) ? "" : String.valueOf(value);
    }

    /** The first line, capped, shown as Typst source: rendering `rich.body` would make this a document renderer. */
    private static String line(String body) {
        int cut = body.indexOf('\n');
        String first = (cut < 0 ? body : body.substring(0, cut)).trim();
        return first.length() <= MAX_LINE ? first : first.substring(0, MAX_LINE);
    }

    /** The read. Returns "" for anything that is not a 2xx with a body. */
    private static String fetch(Box box) throws IOException {
        HttpsURLConnection connection = (HttpsURLConnection) new URL(box.https() + ENDPOINT).openConnection();
        try {
            connection.setRequestMethod("GET");
            connection.setConnectTimeout(15000);
            connection.setReadTimeout(15000);
            connection.setRequestProperty("Accept", "application/json");
            int code = connection.getResponseCode();
            if (code / 100 != 2) {
                Log.w(TAG, "the box refused the fold: " + code);
                return "";
            }
            return read(connection.getInputStream());
        } finally {
            connection.disconnect();
        }
    }

    /** A capped read of a body to parse (not Push.read, whose cap is for a log). */
    private static String read(InputStream in) throws IOException {
        if (in == null) {
            return "";
        }
        try {
            InputStreamReader reader = new InputStreamReader(in, "UTF-8");
            StringBuilder out = new StringBuilder();
            char[] buffer = new char[4096];
            int n;
            while (out.length() < MAX_BODY && (n = reader.read(buffer)) > 0) {
                out.append(buffer, 0, n);
            }
            return out.toString();
        } finally {
            in.close();
        }
    }
}
