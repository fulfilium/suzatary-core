/*
 * A PORTAL, NOT A SECOND CLIENT: web/ at the box's tailnet address, with no
 * fold, fulfillment, verifier or HTML of its own. Identity is the tailnet's
 * (a Route, android/route/); the app holds no credential. Native only for
 * deep links, the share target, the widget, push, forgetting what it holds when the page wipes and saving a file the page holds. A link or a
 * share reaches the web app as an address, parsed by none of this class. Until
 * a box has answered Pairing (Box), nothing loads. The failure screen is
 * Android widgets.
 */
package com.bmabsout.suzatary;

import android.app.Activity;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.Color;
import android.net.Uri;
import android.net.http.SslError;
import android.os.Build;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.text.InputType;
import android.util.Base64;
import android.util.Log;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup.LayoutParams;
import android.view.inputmethod.InputMethodManager;
import android.webkit.CookieManager;
import android.webkit.HttpAuthHandler;
import android.webkit.JavascriptInterface;
import android.webkit.SslErrorHandler;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebMessage;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.OutputStream;

public final class MainActivity extends Activity {

    /** `suzatary://todo/<id>` is the home page plus "#/todo/<id>"; mapped here alone. */
    private static final String SCHEME = "suzatary";

    /**
     * Added to this WebView's user agent, which the box reads on a Google consent
     * (`google_sign_in::APP_AGENT`): the consent then ends with a link only this app handles. The page reads it too
     * (`portal.AGENT`), to know an app that binds no `save`.
     */
    private static final String AGENT = "SuzataryPortal";

    /**
     * The box's routes that send the owner to a provider: Google's own (`suzatary_google::google::CONSENT`)
     * and the one of every other authorization-code grant (`suzatary_grant::CONSENT`).
     */
    private static final String[] CONSENTS = {"/api/oauth/google/consent/", "/api/oauth/consent/"};

    /**
     * The authority of the link a consent ends with, whichever route began it; it carries a card and a
     * word, never a code or token.
     */
    private static final String GOOGLE = "google";

    private static final java.util.regex.Pattern CARD = java.util.regex.Pattern.compile("[A-Za-z0-9_-]{1,64}");

    private static final java.util.List<String> OUTCOMES = java.util.Arrays.asList("done", "refused", "not-open");

    /** The add form's address under the box's home page (`web/src/shell/route.ts`). */
    private static final String ADD = "#/add";

    /** How much shared text and subject this app carries into a URL; the overflow is cut, so a hostile app cannot hand over a megabyte to encode. */
    private static final int MAX_SHARED = 1000;

    private static final int MAX_SUBJECT = 200;

    /** The name the page finds the Bridge under (web/src/app/portal.ts). */
    private static final String BRIDGE = "SuzataryShell";

    private WebView web;
    private View offline;
    private TextView reason;
    private FrameLayout root;

    /** The box this app opens; null while the generic APK shows the pairing screen. */
    private Box box;

    /** The pairing screen, or null once the app has a box. */
    private View pairing;
    private EditText typed;
    private TextView said;
    private Button connect;

    /** Between onStart and onStop: a box paired then opens its route at once. */
    private boolean foreground;

    /** What load() last asked for, fragment included: retry reloads this, since an error drops the fragment. */
    private String current;

    /** The way to the box (android/route/), opened while the activity is in the foreground. */
    private Route route;

    /** The first page, held until the route reaches the box; null once shown. */
    private Runnable first;

    /** The request code of the one file chooser this app starts. */
    private static final int CHOOSE_FILES = 2;
    private static final int SAVE_FILE = 3;

    /** The page waiting on the picker; answered once on every path, or its file input dies. */
    private ValueCallback<Uri[]> choosing;

    /**
     * The one file waiting on the save dialog. In memory alone: this app keeps no copy, so it dies with
     * this activity, and a dialog's answer to the next one finds nothing to write.
     */
    private Saving saving;

    /** Hands each answer of Play Services to the page; held here, since preferences hold listeners weakly. */
    private final SharedPreferences.OnSharedPreferenceChangeListener tokens =
            new SharedPreferences.OnSharedPreferenceChangeListener() {
                @Override
                public void onSharedPreferenceChanged(SharedPreferences prefs, String key) {
                    if (Push.KEY_TOKEN.equals(key) || Push.KEY_DENIED.equals(key)) {
                        tell();
                    }
                }
            };

    @Override
    protected void onCreate(final Bundle saved) {
        super.onCreate(saved);
        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        // localStorage is the offline cache (web/src/app/cache.ts).
        s.setDomStorageEnabled(true);
        // Nothing in web/ reads a file or a content:// URI.
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMediaPlaybackRequiresUserGesture(true);
        s.setUserAgentString(s.getUserAgentString() + " " + AGENT);
        web.setWebViewClient(new Portal());
        web.setWebChromeClient(new Chooser());
        web.addJavascriptInterface(new Bridge(), BRIDGE);

        offline = buildOfflineView();
        offline.setVisibility(View.GONE);

        root = new FrameLayout(this);
        root.addView(web, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        root.addView(offline, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        setContentView(root);

        box = Box.of(this);
        if (box == null) {
            pairing = buildPairingView();
            fill(getIntent());
            root.addView(pairing, new FrameLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
            web.setVisibility(View.GONE);
        } else {
            begin(saved);
        }
        Push.kept(this).registerOnSharedPreferenceChangeListener(tokens);
    }

    @Override
    protected void onDestroy() {
        Push.kept(this).unregisterOnSharedPreferenceChangeListener(tokens);
        super.onDestroy();
    }

    /**
     * THE PAGE IS TOLD WHAT THIS APP HOLDS, whole each time: whether this phone allows its notifications,
     * and what Google answered it, whose token the page reports signed since this app holds no device key.
     * postWebMessage delivers only to a main frame at the box's origin.
     */
    private void tell() {
        if (box == null) {
            return;
        }
        try {
            post(new JSONObject().put("allowed", allowed()).put("token", Push.told(this)).put("version", version()));
        } catch (JSONException e) {
            Log.w(Push.TAG, "what this app holds could not be written for the page", e);
        }
    }

    /** This app's own version name, and none where the phone does not give it. */
    private String version() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    /** The app's notifications are on, and so is the one channel they are posted to. */
    private boolean allowed() {
        NotificationManager manager = getSystemService(NotificationManager.class);
        NotificationChannel channel = manager.getNotificationChannel(PushReceiver.CHANNEL);
        return manager.areNotificationsEnabled()
                && (channel == null || channel.getImportance() != NotificationManager.IMPORTANCE_NONE);
    }

    /** The permission dialog and the phone's settings both end here, so the page hears what was chosen. */
    @Override
    protected void onResume() {
        super.onResume();
        tell();
        register();
    }

    /**
     * Push is an errand, not a service: its sender and token are refreshed each time the app is opened, off the main
     * thread, so that opening it again registers.
     */
    private void register() {
        new Thread(new Runnable() {
            @Override
            public void run() {
                Pairing.again(getApplicationContext());
                Push.ensure(getApplicationContext());
            }
        }, "suzatary-register").start();
    }

    private void post(JSONObject said) {
        web.postWebMessage(new WebMessage(said.toString()), Uri.parse("https://" + box.host));
    }

    /** A wipe the page ran: the app's own stores go too. The tailnet identity stays, so a refused node stays refused. */
    private void forget() {
        for (String prefs : new String[] {Widget.PREFS, Push.PREFS, Box.PREFS}) {
            getSharedPreferences(prefs, MODE_PRIVATE).edit().clear().commit();
        }
        WebStorage.getInstance().deleteAllData();
        CookieManager.getInstance().removeAllCookies(null);
        web.clearCache(true);
        Widget.refresh(this);
        recreate();
    }

    /** The box is known: the first page waits for the route, and push is asked for. */
    private void begin(final Bundle saved) {
        current = box.https();
        // A link the OS handed us wins over restored state; with neither, home.
        final String target = targetOf(getIntent());
        first = new Runnable() {
            @Override
            public void run() {
                if (target != null) {
                    load(target);
                } else if (saved != null) {
                    web.restoreState(saved);
                } else {
                    load(box.https());
                }
            }
        };
        route = new Route(this, root, box.host, new Runnable() {
            @Override
            public void run() {
                reached();
            }
        });

        askToNotify();
    }

    @Override
    protected void onStart() {
        super.onStart();
        foreground = true;
        if (route != null) {
            route.open();
        }
    }

    @Override
    protected void onStop() {
        foreground = false;
        if (route != null) {
            route.close();
        }
        super.onStop();
    }

    /** A `suzatary://box/<host>` link puts that name in the pairing field. The person still taps Connect, so a link cannot choose the box. */
    private void fill(Intent intent) {
        String host = intent == null ? null : Box.hostIn(intent.getData());
        if (host != null) {
            typed.setText(host);
        }
    }

    /** Ask the typed box off the main thread; only Pairing's answer is kept, never the typed name. */
    private void pair() {
        // The answer pushes Connect down, under an open keyboard.
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(typed.getWindowToken(), 0);
        final String host = Box.hostOf(typed.getText());
        if (host == null) {
            said.setText(R.string.pairing_not_a_name);
            return;
        }
        said.setText(getString(R.string.pairing_asking, host));
        connect.setEnabled(false);
        new Thread(new Runnable() {
            @Override
            public void run() {
                Box answered = null;
                String why = "";
                try {
                    answered = Pairing.ask(host);
                    Box.keep(getApplicationContext(), answered);
                } catch (Pairing.Refused no) {
                    why = getString(no.words, host);
                }
                final Box kept = answered;
                final String refused = why;
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        paired(kept, refused);
                    }
                });
            }
        }, "suzatary-pairing").start();
    }

    /** Pairing's outcome, on the main thread: the box opens, or the screen says why not. */
    private void paired(Box answered, String refused) {
        if (isDestroyed()) {
            return;
        }
        connect.setEnabled(true);
        if (answered == null) {
            said.setText(refused);
            return;
        }
        box = answered;
        root.removeView(pairing);
        pairing = null;
        web.setVisibility(View.VISIBLE);
        begin(null);
        register();
        if (foreground) {
            route.open();
        }
    }

    /** The route reached the box; the first page, if it is still waiting, is shown now. */
    private void reached() {
        Runnable page = first;
        first = null;
        if (page != null) {
            page.run();
        }
    }

    /** POST_NOTIFICATIONS (API 33+), once per launch; the OS stops asking after two refusals. */
    private void askToNotify() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            return; // below 33 the manifest declaration is the whole of it
        }
        String permission = "android.permission.POST_NOTIFICATIONS";
        if (checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
            return;
        }
        if (shouldShowRequestPermissionRationale(permission)) {
            Toast.makeText(this, R.string.push_rationale, Toast.LENGTH_LONG).show();
        }
        requestPermissions(new String[] {permission}, 1);
    }

    /** A link or share while running (singleTask): loaded into the same WebView. */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        if (box == null) {
            fill(intent); // begin() reads the intent once the box has answered
            return;
        }
        final String target = targetOf(intent);
        if (target != null) {
            Runnable page = new Runnable() {
                @Override
                public void run() {
                    load(target);
                }
            };
            if (first != null) {
                first = page; // the route is not up yet
            } else {
                page.run();
            }
        }
    }

    /**
     * The page an intent names, or null. This host's URL loads as given, fragment kept; the
     * scheme's authority and path are the hash route, encoded forms kept. Any other host is
     * refused: an intent can arrive without our filter.
     */
    private String targetOf(Intent intent) {
        if (intent == null) {
            return null;
        }
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            return shared(intent);
        }
        if (!Intent.ACTION_VIEW.equals(intent.getAction())) {
            return null;
        }
        Uri data = intent.getData();
        if (data == null) {
            return null;
        }
        // An http link to this host is read as its https page: the app never asks for cleartext.
        if (box.holds(data)) {
            return over("https", data.toString());
        }
        if (!SCHEME.equals(data.getScheme())) {
            return null;
        }
        if (GOOGLE.equals(data.getAuthority())) {
            return signedIn(data);
        }
        if (Box.AUTHORITY.equals(data.getAuthority())) {
            return null; // a box link only fills the pairing field of an app with no box
        }
        String authority = data.getEncodedAuthority();
        String path = data.getEncodedPath();
        String route = (authority == null ? "" : authority) + (path == null ? "" : path);
        while (route.startsWith("/")) {
            route = route.substring(1); // `suzatary:///todo/x` names the same page
        }
        return route.isEmpty() ? box.https() : box.https() + "#/" + route;
    }

    /** The end of a Google consent, `suzatary://google/<card>/<outcome>`: opens the inbox at that card; a malformed link opens home. */
    private String signedIn(Uri data) {
        java.util.List<String> parts = data.getPathSegments();
        if (parts.size() != 2 || !CARD.matcher(parts.get(0)).matches() || !OUTCOMES.contains(parts.get(1))) {
            return box.https();
        }
        return box.https() + "#/inbox?open=" + Uri.encode(parts.get(0));
    }

    /**
     * A share, as `#/add`'s query fields. getCharSequenceExtra, since getStringExtra drops
     * styled text; encoded once, because the web side decodes once. An empty share opens home.
     */
    private String shared(Intent intent) {
        String text = capped(intent.getCharSequenceExtra(Intent.EXTRA_TEXT), MAX_SHARED);
        String title = capped(intent.getCharSequenceExtra(Intent.EXTRA_SUBJECT), MAX_SUBJECT);
        if (text.isEmpty() && title.isEmpty()) {
            return box.https();
        }
        StringBuilder url = new StringBuilder(box.https()).append(ADD);
        char join = '?';
        if (!text.isEmpty()) {
            url.append(join).append("text=").append(Uri.encode(text));
            join = '&';
        }
        if (!title.isEmpty()) {
            url.append(join).append("title=").append(Uri.encode(title));
        }
        return url.toString();
    }

    /** Remote text, as TEXT, trimmed and cut to a length. Never parsed. */
    private static String capped(CharSequence value, int most) {
        if (value == null) {
            return "";
        }
        String text = value.toString().trim();
        return text.length() <= most ? text : text.substring(0, most);
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        web.saveState(out);
    }

    /** Back walks the app's own history first; at its root it leaves. */
    @Override
    public void onBackPressed() {
        if (pairing != null || offline.getVisibility() == View.VISIBLE) {
            super.onBackPressed();
        } else if (web.canGoBack()) {
            web.goBack();
        } else {
            super.onBackPressed();
        }
    }

    private void load(String url) {
        current = url;
        offline.setVisibility(View.GONE);
        web.setVisibility(View.VISIBLE);
        web.loadUrl(url);
    }

    /** The same page over another scheme. Uri keeps the fragment; string surgery would not. */
    private static String over(String scheme, String url) {
        return Uri.parse(url).buildUpon().scheme(scheme).build().toString();
    }

    /** Show why, in the OS's own words. Never remote content parsed as markup. */
    private void showOffline(CharSequence why) {
        reason.setText(why);
        web.setVisibility(View.GONE);
        offline.setVisibility(View.VISIBLE);
    }

    private View buildOfflineView() {
        LinearLayout screen = new LinearLayout(this);
        screen.setOrientation(LinearLayout.VERTICAL);
        screen.setGravity(Gravity.CENTER);
        screen.setBackgroundColor(Color.parseColor("#fbfbfa")); // the manifest's theme_color
        int pad = dp(24);
        screen.setPadding(pad, pad, pad, pad);

        TextView title = new TextView(this);
        title.setText(R.string.offline_title);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 20);
        title.setTextColor(Color.parseColor("#1a1a1a"));

        TextView body = new TextView(this);
        body.setText(R.string.offline_body);
        body.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
        body.setTextColor(Color.parseColor("#4a4a48"));
        body.setPadding(0, dp(12), 0, dp(12));

        reason = new TextView(this);
        reason.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        reason.setTextColor(Color.parseColor("#8a8a86"));

        Button retry = new Button(this);
        retry.setText(R.string.offline_retry);
        retry.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                load(over("https", current)); // the page the owner was after, not home
            }
        });

        screen.addView(title);
        screen.addView(body);
        screen.addView(reason);
        screen.addView(retry);
        return screen;
    }

    private View buildPairingView() {
        LinearLayout screen = new LinearLayout(this);
        screen.setOrientation(LinearLayout.VERTICAL);
        screen.setGravity(Gravity.CENTER);
        screen.setBackgroundColor(Color.parseColor("#fbfbfa"));
        int pad = dp(24);
        screen.setPadding(pad, pad, pad, pad);

        TextView title = new TextView(this);
        title.setText(R.string.pairing_title);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 20);
        title.setTextColor(Color.parseColor("#1a1a1a"));

        TextView body = new TextView(this);
        body.setText(R.string.pairing_body);
        body.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
        body.setTextColor(Color.parseColor("#4a4a48"));
        body.setPadding(0, dp(12), 0, dp(12));

        typed = new EditText(this);
        typed.setHint(R.string.pairing_hint);
        typed.setSingleLine(true);
        typed.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);

        said = new TextView(this);
        said.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
        said.setTextColor(Color.parseColor("#4a4a48"));
        said.setPadding(0, dp(8), 0, dp(8));

        connect = new Button(this);
        connect.setText(R.string.pairing_connect);
        connect.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                pair();
            }
        });

        screen.addView(title);
        screen.addView(body);
        screen.addView(typed);
        screen.addView(said);
        screen.addView(connect);
        // The words and the keyboard together are taller than a small phone.
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(screen);
        return scroll;
    }

    private int dp(int units) {
        return Math.round(units * getResources().getDisplayMetrics().density);
    }

    /** A file the page asked to save, under the page's name for the ask. */
    private static final class Saving {
        final String id;
        final byte[] bytes;

        Saving(String id, byte[] bytes) {
            this.id = id;
            this.bytes = bytes;
        }
    }

    /** What became of a save, in the words the page reads (web/src/app/portal.ts). */
    private enum Answer {
        SAVED("saved"),
        DISMISSED("dismissed"),
        FAILED("failed");

        final String word;

        Answer(String word) {
            this.word = word;
        }
    }

    /**
     * WHAT A PAGE MAY ASK OF THIS APP: to forget what it holds, to save a file, and to open the phone's
     * notification settings for this app. A
     * JavaScript interface reaches every page this WebView holds, and it holds only the box's, since
     * each other address goes to the system (Portal) and the box's policy allows no foreign frame. Each
     * call is checked again against the page now shown. A page that did get here could empty this app's
     * own stores and open the save dialog on bytes of its own, which are written only where the person
     * picks, and do nothing else.
     */
    private final class Bridge {
        @JavascriptInterface
        public void forget() {
            fromTheBox(new Runnable() {
                @Override
                public void run() {
                    MainActivity.this.forget();
                }
            });
        }

        @JavascriptInterface
        public void notificationSettings() {
            fromTheBox(new Runnable() {
                @Override
                public void run() {
                    startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
                }
            });
        }

        /**
         * Returns at once; the answer is posted with the page's own {@code id}. The page holds a file the
         * box revealed, at most 20 MiB ({@code held_value::MAX_OPENED}), as base64.
         */
        @JavascriptInterface
        public void save(final String id, final String name, final String media, String base64) {
            byte[] decoded;
            try {
                decoded = Base64.decode(base64, Base64.DEFAULT);
            } catch (IllegalArgumentException e) {
                fromTheBox(new Runnable() { @Override public void run() { answer(id, Answer.FAILED); } });
                return;
            }
            final Saving asked = new Saving(id, decoded);
            fromTheBox(new Runnable() { @Override public void run() { ask(asked, name, media); } });
        }

        /** Runs on the main thread, and only while the page shown is the box's. */
        private void fromTheBox(final Runnable asked) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    String shown = web.getUrl();
                    if (box != null && shown != null && box.host.equals(Uri.parse(shown).getHost())) {
                        asked.run();
                    }
                }
            });
        }
    }

    /** The picker for `<input type="file">`, which a WebView lacks; content:// grants need no permission. */
    private final class Chooser extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback, FileChooserParams params) {
            answerChooser(null);
            // Not params.createIntent(), which some WebViews give only the first accept type.
            Intent pick = new Intent(Intent.ACTION_GET_CONTENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                    .putExtra(Intent.EXTRA_MIME_TYPES, accepted(params.getAcceptTypes()))
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
            try {
                startActivityForResult(pick, CHOOSE_FILES);
            } catch (ActivityNotFoundException e) {
                callback.onReceiveValue(null);
                Toast.makeText(MainActivity.this, "No app on this phone picks files", Toast.LENGTH_SHORT).show();
                return true;
            }
            choosing = callback;
            return true;
        }
    }

    /** The input's accept list as MIME types; "" and extensions are dropped, and none means any. */
    private static String[] accepted(String[] accept) {
        java.util.ArrayList<String> types = new java.util.ArrayList<>();
        for (String entry : accept) {
            for (String type : entry.split(",")) {
                if (type.trim().contains("/")) {
                    types.add(type.trim());
                }
            }
        }
        return types.isEmpty() ? new String[] {"*/*"} : types.toArray(new String[0]);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == SAVE_FILE) {
            picked(result == RESULT_OK && data != null ? data.getData() : null);
            return;
        }
        if (request != CHOOSE_FILES) {
            super.onActivityResult(request, result, data);
            return;
        }
        answerChooser(result == RESULT_OK && data != null ? chosen(data) : null);
    }

    /** Opens the system's save dialog, one at a time: a second ask while it is open reads as dismissed. */
    private void ask(Saving asked, String name, String media) {
        if (saving != null) {
            answer(asked.id, Answer.DISMISSED);
            return;
        }
        Intent create = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(media)
                .putExtra(Intent.EXTRA_TITLE, name);
        try {
            startActivityForResult(create, SAVE_FILE);
            saving = asked;
        } catch (ActivityNotFoundException e) {
            answer(asked.id, Answer.FAILED);
        }
    }

    /** The dialog's answer: the document it made, or null. Nothing waits for it after a restart. */
    private void picked(final Uri to) {
        final Saving asked = saving;
        saving = null;
        if (to == null) {
            if (asked != null) {
                answer(asked.id, Answer.DISMISSED);
            }
            return;
        }
        final ContentResolver files = getApplicationContext().getContentResolver();
        if (asked == null) {
            Toast.makeText(this, "Not saved: the app restarted. Open the file and save again.", Toast.LENGTH_LONG).show();
        }
        new Thread(new Runnable() { @Override public void run() {
            if (asked == null) {
                // A new document has no bytes yet; one that has some was there before.
                if (empty(files, to)) {
                    discard(files, to);
                }
                return;
            }
            final Answer done = write(files, to, asked.bytes);
            runOnUiThread(new Runnable() { @Override public void run() { answer(asked.id, done); } });
        } }).start();
    }

    /** SAVED only once the stream has closed. A save that fails takes its empty or half file with it. */
    private static Answer write(ContentResolver files, Uri to, byte[] bytes) {
        OutputStream out;
        // A provider is another app: what it throws is not ours to know.
        try {
            out = files.openOutputStream(to, "wt");
        } catch (IOException | RuntimeException e) {
            Log.w(Push.TAG, "the picked place did not open", e);
            out = null;
        }
        if (out == null) {
            // Nothing was truncated: only a document with no bytes is the dialog's own.
            if (empty(files, to)) {
                discard(files, to);
            }
            return Answer.FAILED;
        }
        try (OutputStream closed = out) {
            closed.write(bytes);
        } catch (IOException | RuntimeException e) {
            Log.w(Push.TAG, "the file was not written", e);
            discard(files, to);
            return Answer.FAILED;
        }
        return Answer.SAVED;
    }

    private static boolean empty(ContentResolver files, Uri document) {
        try (Cursor c = files.query(document, new String[] {OpenableColumns.SIZE}, null, null, null)) {
            return c != null && c.moveToFirst() && !c.isNull(0) && c.getLong(0) == 0;
        } catch (RuntimeException e) {
            Log.w(Push.TAG, "the picked place did not tell its size", e);
            return false;
        }
    }

    private static void discard(ContentResolver files, Uri document) {
        try {
            DocumentsContract.deleteDocument(files, document);
        } catch (FileNotFoundException | RuntimeException e) {
            Log.w(Push.TAG, "the half file stays where it is", e);
        }
    }

    private void answer(String id, Answer answer) {
        try {
            post(new JSONObject().put("save", id).put("answer", answer.word));
        } catch (JSONException e) {
            Log.w(Push.TAG, "the answer to a save could not be written for the page", e);
        }
    }

    private void answerChooser(Uri[] uris) {
        if (choosing != null) {
            choosing.onReceiveValue(uris);
            choosing = null;
        }
    }

    /** Every file the picker returned: several arrive as ClipData, one as the data URI. */
    private static Uri[] chosen(Intent data) {
        ClipData clip = data.getClipData();
        if (clip != null) {
            Uri[] uris = new Uri[clip.getItemCount()];
            for (int i = 0; i < uris.length; i++) {
                uris[i] = clip.getItemAt(i).getUri();
            }
            return uris;
        }
        return data.getData() == null ? null : new Uri[] {data.getData()};
    }

    private final class Portal extends WebViewClient {

        /** The last page asked of the box was a consent route, so the next one outside is the provider's. */
        private boolean consenting;

        /** The app's origin stays in the WebView; every other link goes to the system. */
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            Uri url = request.getUrl();
            if (box.host.equals(url.getHost())) {
                String path = url.getPath();
                consenting = false;
                for (String consent : CONSENTS) {
                    consenting |= path != null && path.startsWith(consent);
                }
                return false;
            }
            // A provider's page may refuse to run in a WebView: it opens as a Custom Tab, and the box's
            // callback returns by the link above.
            boolean provider = consenting;
            consenting = false;
            if (provider && Tab.open(MainActivity.this, url)) {
                return true;
            }
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, url).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (ActivityNotFoundException e) {
                // Nothing handles the scheme: stay put.
            }
            return true;
        }

        /** A box page has loaded and listens: the token goes to it. */
        @Override
        public void onPageFinished(WebView view, String url) {
            if (box != null && box.host.equals(Uri.parse(url).getHost())) {
                tell();
            }
        }

        /** A challenge only the route can answer (a proxy's); anything else is refused. */
        @Override
        public void onReceivedHttpAuthRequest(WebView view, HttpAuthHandler handler, String host, String realm) {
            if (!route.answers(handler, host)) {
                handler.cancel();
            }
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (!request.isForMainFrame()) {
                return; // a missing sub-resource is the page's problem, not ours
            }
            showOffline(error.getDescription() + " — " + request.getUrl());
        }

        /** NEVER proceed() and NEVER downgrade: a bad certificate is not the one `tailscale cert` minted. */
        @Override
        public void onReceivedSslError(WebView view, SslErrorHandler handler, SslError error) {
            handler.cancel();
            showOffline("TLS: " + error.getUrl());
        }
    }
}
