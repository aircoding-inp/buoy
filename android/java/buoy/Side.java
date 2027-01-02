package buoy;

import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffXfermode;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.text.TextUtils;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.AlgorithmParameters;
import java.security.KeyFactory;
import java.security.Signature;
import java.security.spec.ECGenParameterSpec;
import java.security.spec.ECParameterSpec;
import java.security.spec.ECPoint;
import java.security.spec.ECPublicKeySpec;
import java.util.Arrays;
import java.util.List;
import javax.net.ssl.HttpsURLConnection;

/** All that goes from Rust to Java, called by name in host/src/java.rs, and from Java to Rust: android/src/lib.rs. */
public final class Side {
    static { System.loadLibrary("buoy_android"); }
    static Context app;

    // ---- to Rust

    static native void begin(String home);
    static native byte[] page(String path);
    static native void heard(String json);
    static native void seen(boolean on);
    static native void key(String plugin, String id);
    static native void finger(int how, float x, float y);
    /** Calls `close` while nobody reads a picture. */
    static native void unread();

    static synchronized void start(Context c) {
        if (app != null) return;
        app = c.getApplicationContext();
        begin(app.getFilesDir().getPath());
    }

    // ---- the phone

    static String about() {
        StringBuilder t = new StringBuilder("android " + Build.VERSION.RELEASE + ", " + Build.MANUFACTURER + " " + Build.MODEL + "\nprocessor " + Build.HARDWARE + ", " + String.join(" ", Build.SUPPORTED_ABIS) + ", " + Runtime.getRuntime().availableProcessors() + " threads");
        ActivityManager m = app.getSystemService(ActivityManager.class);
        ActivityManager.MemoryInfo i = new ActivityManager.MemoryInfo();
        m.getMemoryInfo(i);
        t.append("\nmemory ").append(Math.round(i.totalMem / 1073741824.0)).append(" GB");
        if (Build.VERSION.SDK_INT >= 30) {
            List<ApplicationExitInfo> all = m.getHistoricalProcessExitReasons(app.getPackageName(), 0, 1);
            // Not its description: that may name other apps.
            if (!all.isEmpty()) t.append("\nlast end: reason ").append(all.get(0).getReason()).append(", status ").append(all.get(0).getStatus());
        }
        return t.toString();
    }
    static boolean fell() {
        if (Build.VERSION.SDK_INT < 30) return false;
        List<ApplicationExitInfo> all = app.getSystemService(ActivityManager.class).getHistoricalProcessExitReasons(app.getPackageName(), 0, 1);
        int why = all.isEmpty() ? 0 : all.get(0).getReason();
        return why == ApplicationExitInfo.REASON_CRASH || why == ApplicationExitInfo.REASON_CRASH_NATIVE || why == ApplicationExitInfo.REASON_ANR;
    }
    static String window() { return Guide.told(); }

    /** Into the downloads, and from there to whomever the player chooses. */
    static void reveal(String file) throws Exception {
        File f = new File(file);
        ContentValues v = new ContentValues();
        v.put(MediaStore.MediaColumns.DISPLAY_NAME, f.getName());
        v.put(MediaStore.MediaColumns.MIME_TYPE, "application/zip");
        Uri to = app.getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
        try (OutputStream o = app.getContentResolver().openOutputStream(to)) { Files.copy(f.toPath(), o); }
        Intent send = new Intent(Intent.ACTION_SEND).setType("application/zip").putExtra(Intent.EXTRA_STREAM, to).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        app.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    /** Gives Android a later one of this program; it asks the player, and ends this one when it takes its place. */
    static void install(String file) throws Exception {
        File f = new File(file);
        PackageInstaller all = app.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        p.setAppPackageName(app.getPackageName());
        try (PackageInstaller.Session s = all.openSession(all.createSession(p))) {
            try (OutputStream o = s.openWrite("buoy", 0, f.length())) { Files.copy(f.toPath(), o); s.fsync(o); }
            String done = app.getPackageName() + ".INSTALL";
            BroadcastReceiver told = new BroadcastReceiver() {
                @Override public void onReceive(Context c, Intent i) {
                    int is = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
                    if (is == PackageInstaller.STATUS_PENDING_USER_ACTION) { Intent ask = i.getParcelableExtra(Intent.EXTRA_INTENT); if (ask != null) app.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); return; }
                    app.unregisterReceiver(this);
                    if (is == PackageInstaller.STATUS_SUCCESS || is == PackageInstaller.STATUS_FAILURE_ABORTED) return;
                    // Android's own words go into the log.
                    try { heard(new org.json.JSONObject().put("do", "say").put("text", "没装上，重新点「更新」").put("why", "not installed, status " + is + ": " + i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)).toString()); } catch (Exception x) { android.util.Log.w("buoy", x); }
                }
            };
            if (Build.VERSION.SDK_INT >= 33) app.registerReceiver(told, new IntentFilter(done), Context.RECEIVER_NOT_EXPORTED); else app.registerReceiver(told, new IntentFilter(done));
            // Android writes its answer into it.
            s.commit(PendingIntent.getBroadcast(app, 0, new Intent(done).setPackage(app.getPackageName()), PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0)).getIntentSender());
        }
    }

    /** Whether each byte costs something here, or there is an end to them. */
    static boolean costly() { return ((android.net.ConnectivityManager) app.getSystemService(Context.CONNECTIVITY_SERVICE)).isActiveNetworkMetered(); }

    /** ECDSA on P-256 over SHA-256. The key is x and y, the seal r and s, each of 32 bytes. */
    static boolean holds(byte[] who, byte[] text, byte[] seal) throws Exception {
        AlgorithmParameters p = AlgorithmParameters.getInstance("EC");
        p.init(new ECGenParameterSpec("secp256r1"));
        ECPoint at = new ECPoint(number(who, 0), number(who, 32));
        Signature s = Signature.getInstance("SHA256withECDSA");
        s.initVerify(KeyFactory.getInstance("EC").generatePublic(new ECPublicKeySpec(at, p.getParameterSpec(ECParameterSpec.class))));
        s.update(text);
        byte[] r = number(seal, 0).toByteArray(), t = number(seal, 32).toByteArray();
        ByteBuffer b = ByteBuffer.allocate(6 + r.length + t.length);
        b.put((byte) 0x30).put((byte) (4 + r.length + t.length)).put((byte) 2).put((byte) r.length).put(r).put((byte) 2).put((byte) t.length).put(t);
        return s.verify(b.array());
    }
    private static BigInteger number(byte[] b, int at) { return new BigInteger(1, Arrays.copyOfRange(b, at, at + 32)); }

    // ---- the network

    private static final class Asked { HttpsURLConnection c; OutputStream into; InputStream from; byte[] part = new byte[64 << 10]; }

    private static Asked to(String url, int silent) throws Exception {
        Asked a = new Asked();
        a.c = (HttpsURLConnection) new URL(url).openConnection();
        a.c.setInstanceFollowRedirects(false);
        a.c.setConnectTimeout(silent);
        a.c.setReadTimeout(silent);
        a.c.setUseCaches(false);
        // Else it would tell the phone's kind.
        a.c.setRequestProperty("User-Agent", "");
        return a;
    }
    private static void say(Asked a, String body) throws Exception {
        if (body.isEmpty()) return;
        byte[] all = body.getBytes(StandardCharsets.UTF_8);
        a.c.setDoOutput(true);
        a.c.setRequestProperty("Content-Type", "application/json");
        a.c.setFixedLengthStreamingMode(all.length);
        try (OutputStream o = a.c.getOutputStream()) { o.write(all); }
    }
    /** With a POST also when there is nothing to send along; `from` is where the rest of the file begins. Android asks for it packed by itself, and then tells no length, but never for a rest. */
    static Object ask(String url, boolean post, String body, String name, long from, int silent) throws Exception {
        Asked a = to(url, silent);
        if (!name.isEmpty()) a.c.setRequestProperty("User-Agent", name);
        if (from > 0) a.c.setRequestProperty("Range", "bytes=" + from + "-");
        if (post) {
            a.c.setRequestMethod("POST");
            a.c.setDoOutput(true);
            if (!body.isEmpty()) a.c.setRequestProperty("Content-Type", "application/json");
            try (OutputStream o = a.c.getOutputStream()) { o.write(body.getBytes(StandardCharsets.UTF_8)); }
        }
        int code = a.c.getResponseCode();
        if (code != HttpURLConnection.HTTP_OK && !(from > 0 && code == HttpURLConnection.HTTP_PARTIAL)) { a.c.disconnect(); throw new Exception("the server answers " + code); }
        String kind = a.c.getContentType();
        if (kind != null && kind.trim().toLowerCase().startsWith("text/html")) { a.c.disconnect(); throw new Exception("the server answers with a web page"); }
        a.from = a.c.getInputStream();
        return a;
    }
    /** Asks for this; `answer` gives the status, whatever it is, `sent_on` where to it sends us, and `more` what it says. */
    static Object open(String url, String body, int silent) throws Exception { Asked a = to(url, silent); say(a, body); return a; }
    static String sent_on(Object o) { String to = ((Asked) o).c.getHeaderField("Location"); return to == null ? "" : to; }
    /** Hands over a zip of this length, by `put`, and gives the status and the answer, whatever it is. */
    static Object give(String url, String ticket, int length, int silent, int answer) throws Exception {
        Asked a = to(url, silent);
        a.c.setReadTimeout(answer);
        a.c.setDoOutput(true);
        a.c.setFixedLengthStreamingMode(length);
        a.c.setRequestProperty("Content-Type", "application/zip");
        a.c.setRequestProperty("X-Ticket", ticket);
        a.into = a.c.getOutputStream();
        return a;
    }
    static void put(Object o, byte[] part) throws Exception { OutputStream i = ((Asked) o).into; i.write(part); i.flush(); }
    static int answer(Object o) throws Exception {
        Asked a = (Asked) o;
        if (a.into != null) a.into.close();
        int code = a.c.getResponseCode();
        a.from = code < 400 ? a.c.getInputStream() : a.c.getErrorStream();
        if (a.from == null) a.from = new java.io.ByteArrayInputStream(new byte[0]);
        return code;
    }
    /** Which part of the file this is; empty if it is all of it. */
    static String range(Object o) throws Exception { HttpsURLConnection c = ((Asked) o).c; String r = c.getHeaderField("Content-Range"); return c.getResponseCode() == HttpURLConnection.HTTP_PARTIAL ? r == null ? "none" : r : ""; }
    static String long_(Object o) { long n = ((Asked) o).c.getContentLengthLong(); return n < 0 ? "" : Long.toString(n); }
    static byte[] more(Object o) throws Exception { Asked a = (Asked) o; int n = a.from.read(a.part); return n <= 0 ? new byte[0] : Arrays.copyOf(a.part, n); }
    static void leave(Object o) { ((Asked) o).c.disconnect(); }

    // ---- drawing; places are those of the canvas

    static Object bitmap(int w, int h, byte[] px) {
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        if (px.length > 0) b.copyPixelsFromBuffer(ByteBuffer.wrap(px));
        return b;
    }
    static byte[] pixels(Object o) { Bitmap b = (Bitmap) o; ByteBuffer to = ByteBuffer.allocate(b.getWidth() * b.getHeight() * 4); b.copyPixelsToBuffer(to); return to.array(); }
    static Object canvas(Object b) { return new Canvas((Bitmap) b); }
    static void begin_at(Object c, float x, float y) { ((Canvas) c).translate(-x, -y); }

    /** 0: rectangle with round corners, 1: disc, 2: closed, by steps, 3: from point to point. */
    private static Path path(float[] f) {
        Path p = new Path();
        switch ((int) f[0]) {
            case 0: p.addRoundRect(f[1], f[2], f[3], f[4], f[5], f[5], Path.Direction.CW); break;
            case 1: p.addOval(f[1], f[2], f[3], f[4], Path.Direction.CW); break;
            case 2:
                p.moveTo(f[1], f[2]);
                for (int i = 3; i < f.length; ) {
                    if (f[i] == 0) { p.lineTo(f[i + 1], f[i + 2]); i += 3; }
                    else { float x = f[i + 1], y = f[i + 2], r = f[i + 3]; p.arcTo(x - r, y - r, x + r, y + r, f[i + 4], -90, false); i += 5; }
                }
                p.close();
                break;
            default:
                p.moveTo(f[1], f[2]);
                for (int i = 3; i < f.length; i += 2) p.lineTo(f[i], f[i + 1]);
        }
        return p;
    }
    /** `width` 0: filled. */
    static void ink(Object c, float[] f, int color, float width, boolean soft) {
        Paint p = new Paint(soft ? Paint.ANTI_ALIAS_FLAG : 0);
        p.setColor(color);
        if (width > 0) {
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeWidth(width);
            if (f[0] == 3) { p.setStrokeCap(Paint.Cap.ROUND); p.setStrokeJoin(Paint.Join.ROUND); }
        }
        ((Canvas) c).drawPath(path(f), p);
    }
    static void lay(Object c, Object b, float[] at, float alpha) {
        Paint p = new Paint(Paint.FILTER_BITMAP_FLAG | Paint.ANTI_ALIAS_FLAG);
        p.setAlpha(Math.round(alpha * 255));
        RectF to = new RectF(at[0], at[1], at[2], at[3]);
        ((Canvas) c).drawBitmap((Bitmap) b, at.length < 8 ? null : new Rect(Math.round(at[4]), Math.round(at[5]), Math.round(at[6]), Math.round(at[7])), to, p);
    }
    /** What is drawn until `pop` shows only in here; `soft`: then a figure says where exactly. */
    static void push(Object o, float[] r, boolean soft) {
        Canvas c = (Canvas) o;
        if (soft) { c.saveLayer(r[0], r[1], r[2], r[3], null); } else { c.save(); c.clipRect(r[0], r[1], r[2], r[3]); }
    }
    static void pop(Object o, float[] figure) {
        Canvas c = (Canvas) o;
        if (figure.length > 0) {
            Path p = path(figure);
            p.toggleInverseFillType();
            Paint out = new Paint(Paint.ANTI_ALIAS_FLAG);
            out.setXfermode(new PorterDuffXfermode(PorterDuff.Mode.DST_OUT));
            c.drawPath(p, out);
        }
        c.restore();
    }

    private static final class Words { TextPaint paint; String[] lines; float[] wide; float width, line, base; boolean cut; }

    static Object words(String text, boolean serif, int weight, float size, float most, boolean wraps, float line, float base) {
        Words w = new Words();
        w.paint = new TextPaint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
        w.paint.setTypeface(Typeface.create(serif ? Typeface.SERIF : Typeface.SANS_SERIF, Math.max(1, Math.min(1000, weight)), false));
        w.paint.setTextSize(size);
        w.paint.setTextLocale(java.util.Locale.SIMPLIFIED_CHINESE);
        // Digits of one width, or a number that counts would tremble; and of one height.
        w.paint.setFontFeatureSettings("tnum, lnum");
        w.line = line;
        w.base = base;
        if (wraps) {
            StaticLayout l = StaticLayout.Builder.obtain(text, 0, text.length(), w.paint, (int) Math.ceil(most)).setBreakStrategy(Layout.BREAK_STRATEGY_SIMPLE).setIncludePad(false).build();
            w.lines = new String[l.getLineCount()];
            for (int i = 0; i < w.lines.length; i++) w.lines[i] = text.substring(l.getLineStart(i), l.getLineVisibleEnd(i));
        } else w.lines = text.split("\n", -1);
        w.wide = new float[w.lines.length];
        for (int i = 0; i < w.lines.length; i++) {
            float n = w.paint.measureText(w.lines[i]);
            // A little more is what rounding does.
            if (n > most + 0.5f) { w.lines[i] = TextUtils.ellipsize(w.lines[i], w.paint, most, TextUtils.TruncateAt.END).toString(); n = w.paint.measureText(w.lines[i]); w.cut = true; }
            w.wide[i] = n;
            w.width = Math.max(w.width, n);
        }
        return w;
    }
    static float[] measure(Object o) { Words w = (Words) o; return new float[] { w.width, w.lines.length, w.cut ? 1 : 0 }; }
    static void write(Object o, Object t, float x, float y, int color, float side, boolean cut) {
        Canvas c = (Canvas) o;
        Words w = (Words) t;
        w.paint.setColor(color);
        if (cut) { c.save(); c.clipRect(x, y, x + (float) Math.ceil(w.width) + 1, y + w.lines.length * w.line + 1); }
        for (int i = 0; i < w.lines.length; i++) c.drawText(w.lines[i], x + (w.width - w.wide[i]) * side, y + i * w.line + w.base, w.paint);
        if (cut) c.restore();
    }

    // ---- the game's picture

    /** Its packages: the first that is on this phone is started. */
    static volatile String[] game = {};
    static void game(String[] apps) { game = apps; }
    static Intent opens(String[] apps) {
        for (String a : apps) { Intent i = app.getPackageManager().getLaunchIntentForPackage(a); if (i != null) return i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK); }
        return null;
    }
    static boolean there(String[] apps) { return opens(apps) != null; }
    static int[] screen() { return Guide.screen(); }
    static Object frame(int w, int h) { return Guide.frame(w, h); }
    static int row() { return Guide.row; }
    static void close() { Guide.close(); }

    // ---- what is shown over it, and the page

    static void buttons(String json, boolean front) { Guide.show(o -> o.buttons(json, front)); }
    static void spots(String json) { Guide.show(o -> o.spots(json)); }
    static void clear() { Guide.show(Over::clear); }
    static void drop(String name) { Guide.show(o -> o.drop(name)); }
    static void panel(String name, Object b, int x, int y) { Guide.show(o -> o.panel(name, (Bitmap) b, x, y)); }
    static void needle(String name, int i, Object b, float x, float y) { Guide.show(o -> o.needle(name, i, (Bitmap) b, x, y)); }
    static void turn(String name, int i, float from, float to, int ms) { Guide.show(o -> o.turn(name, i, from, to, ms)); }
    static void needles(String name, int n) { Guide.show(o -> o.needles(name, n)); }
    static void map(String name, int[] at, boolean round, Object map, Object rim, float x, float y, float turn, int ms) { Guide.show(o -> o.map(name, at, round, (Bitmap) map, (Bitmap) rim, x, y, turn, ms)); }
    static void news(String json) { Main.news(json); }
}
