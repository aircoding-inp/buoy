package buoy;

import android.app.Activity;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.media.projection.MediaProjectionConfig;
import android.media.projection.MediaProjectionManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.WindowManager;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Map;
import org.json.JSONObject;

/** The program's page, as in its window on a PC, and what only an activity may ask the player for. */
public final class Main extends Activity {
    private static final String ORIGIN = "https://buoy.invalid/";
    private static final int OVER = 1, RECORD = 2, IMPORT = 3, EXPORT = 4, PICTURE = 5, SHOT = 6;
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static volatile Main now;
    /** Whether the player is looking at the page, not at a game. */
    static volatile boolean front;

    private WebView web;
    private boolean ready;
    /** What the page has asked for that waits for the player. */
    private JSONObject asked;
    /** The page waits for pictures that the player chooses. */
    private ValueCallback<Uri[]> shots;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        Side.start(this);
        now = this;
        web = new WebView(this);
        web.setBackgroundColor(0xff182025);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setTextZoom(100);
        s.setMediaPlaybackRequiresUserGesture(true);
        web.setOverScrollMode(WebView.OVER_SCROLL_NEVER);
        web.addJavascriptInterface(this, "buoy");
        web.setWebViewClient(new WebViewClient() {
            // The page and all its pictures come from this program. Nothing it asks for goes to the network.
            @Override public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
                String u = r.getUrl().toString();
                byte[] all = u.startsWith(ORIGIN) ? Side.page(u.substring(ORIGIN.length()).split("[?#]", 2)[0]) : null;
                if (all == null) return new WebResourceResponse("text/plain", null, 404, "none", Map.of(), new ByteArrayInputStream(new byte[0]));
                int n = 0;
                while (all[n] != '\n') n++;
                String[] kind = new String(all, 0, n, StandardCharsets.US_ASCII).split("; charset=");
                return new WebResourceResponse(kind[0], kind.length > 1 ? kind[1] : null, 200, "OK", Map.of("Cache-Control", "no-store", "X-Content-Type-Options", "nosniff", "Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'"), new ByteArrayInputStream(all, n + 1, all.length - n - 1));
            }
            @Override public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) { return !r.getUrl().toString().startsWith(ORIGIN); }
            // Android may end what draws the page when a game needs the memory. Unanswered, that would end the guide too.
            @Override public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) { if (front) recreate(); else finish(); return true; }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> to, FileChooserParams p) {
                if (shots != null) shots.onReceiveValue(null);
                shots = to;
                try { startActivityForResult(p.createIntent().addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), SHOT); } catch (Exception e) { shots = null; say(e); return false; }
                return true;
            }
        });
        setContentView(web);
        fit(getResources().getConfiguration());
        web.loadUrl(ORIGIN);
    }
    @Override public void onConfigurationChanged(Configuration c) { super.onConfigurationChanged(c); fit(c); }
    /** On its side a phone has no height to give away. Android 10 makes no room for the keyboard in a window without the bar above. */
    private void fit(Configuration c) { if (c.orientation == Configuration.ORIENTATION_LANDSCAPE && c.smallestScreenWidthDp < 600 && Build.VERSION.SDK_INT >= 30) getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN); else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN); }
    @Override protected void onStart() { super.onStart(); front = true; Side.seen(true); }
    @Override protected void onStop() { super.onStop(); front = false; Side.seen(false); }
    @Override protected void onDestroy() { if (now == this) now = null; web.destroy(); super.onDestroy(); }
    @Override public void onBackPressed() { web.evaluateJavascript("window.leave && window.leave()", r -> { if (!"true".equals(r)) moveTaskToBack(true); }); }

    static void come(Context c) { c.startActivity(new Intent(c, Main.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)); }
    static void news(String json) { MAIN.post(() -> { Main m = now; if (m != null && m.ready) m.web.evaluateJavascript("news(" + json + ")", null); }); }

    // ---- what the page wants; not on the main thread

    @JavascriptInterface public void ready() { ready = true; }
    @JavascriptInterface public void says(String json) { MAIN.post(() -> { try { wants(new JSONObject(json)); } catch (Exception e) { say(e); } }); }
    static void heard(String json) { Side.heard(json); }

    private void wants(JSONObject v) throws Exception {
        switch (v.optString("do")) {
            case "close": case "minimize": moveTaskToBack(true); return;
            case "folder": return;
            case "start":
                if (!v.optBoolean("on")) { heard(v.toString()); Guide.stop(this); return; }
                asked = v;
                allowed();
                return;
            case "import": asked = v; pick(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*"), IMPORT); return;
            case "export": asked = v; pick(new Intent(Intent.ACTION_CREATE_DOCUMENT).setType("application/json").putExtra(Intent.EXTRA_TITLE, v.optString("name") + ".json"), EXPORT); return;
            case "ground": if ("own".equals(v.optString("how"))) { asked = v; pick(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("image/*"), PICTURE); return; }
            default: heard(v.toString());
        }
    }
    private void pick(Intent i, int what) { startActivityForResult(i.addCategory(Intent.CATEGORY_OPENABLE), what); }
    /** To draw over other programs, then to record the screen; each is asked for by Android itself. */
    private void allowed() {
        if (!Settings.canDrawOverlays(this)) { startActivityForResult(new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:" + getPackageName())), OVER); return; }
        // One question after the other: while a second one is open, Android keeps the answer to the first.
        if (Build.VERSION.SDK_INT >= 33) requestPermissions(new String[] { "android.permission.POST_NOTIFICATIONS" }, RECORD); else record();
    }
    /** It guides without notifications too. */
    @Override public void onRequestPermissionsResult(int what, String[] of, int[] answers) { if (what == RECORD && asked != null) record(); }
    private void record() {
        // Android offers one app alone, if it can, or the whole screen; `Guide` finds out which it became. Only of the game alone can
        // something be drawn on its maps, for in a picture of the whole screen that would lie over what is read there.
        MediaProjectionManager m = getSystemService(MediaProjectionManager.class);
        startActivityForResult(Build.VERSION.SDK_INT >= 34 ? m.createScreenCaptureIntent(MediaProjectionConfig.createConfigForUserChoice()) : m.createScreenCaptureIntent(), RECORD);
    }
    static void say(Exception e) { try { heard(new JSONObject().put("do", "say").put("text", String.valueOf(e.getMessage())).toString()); } catch (Exception x) { android.util.Log.w("buoy", x); } }

    @Override protected void onActivityResult(int what, int code, Intent got) {
        super.onActivityResult(what, code, got);
        if (what == SHOT) { if (shots != null) shots.onReceiveValue(chosen(code, got)); shots = null; return; }
        JSONObject v = asked;
        if (v == null) return;
        if (what == OVER) { if (Settings.canDrawOverlays(this)) allowed(); return; }
        asked = null;
        if (code != RESULT_OK || got == null) return;
        if (what == RECORD) {
            Guide.start(this, code, got);
            heard(v.toString());
            Intent game = Side.opens(Side.game);
            if (game != null) startActivity(game);
            return;
        }
        Uri at = got.getData();
        // Files may lie on a server of others, and take their time.
        new Thread(() -> {
            try {
                if (what == IMPORT) {
                    heard(new JSONObject().put("do", "page").put("plugin", v.optString("plugin")).put("id", "import").put("value", new String(read(at, 4 << 20), StandardCharsets.UTF_8)).toString());
                } else if (what == PICTURE) {
                    File f = new File(getCacheDir(), "picture");
                    try (OutputStream o = new FileOutputStream(f)) { o.write(read(at, 64 << 20)); }
                    heard(v.put("file", f.getPath()).toString());
                } else {
                    File f = new File(getCacheDir(), "export");
                    f.delete();
                    heard(v.put("to", f.getPath()).toString());
                    for (int i = 0; i < 100 && !f.exists(); i++) Thread.sleep(50);
                    try (OutputStream o = getContentResolver().openOutputStream(at, "wt")) { Files.copy(f.toPath(), o); }
                }
            } catch (Exception e) { say(e); }
        }).start();
    }
    /** One, or several that Android gives in another way. */
    private static Uri[] chosen(int code, Intent got) {
        if (code != RESULT_OK || got == null) return null;
        ClipData all = got.getClipData();
        if (all == null) return WebChromeClient.FileChooserParams.parseResult(code, got);
        Uri[] u = new Uri[all.getItemCount()];
        for (int i = 0; i < u.length; i++) u[i] = all.getItemAt(i).getUri();
        return u;
    }
    private byte[] read(Uri at, int most) throws Exception {
        try (InputStream i = getContentResolver().openInputStream(at)) {
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            byte[] b = new byte[64 << 10];
            for (int n; (n = i.read(b)) > 0; ) { o.write(b, 0, n); if (o.size() > most) throw new Exception("文件太大"); }
            return o.toByteArray();
        }
    }
}
