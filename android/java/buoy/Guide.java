package buoy;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.hardware.display.DisplayManager;
import android.hardware.display.VirtualDisplay;
import android.media.Image;
import android.media.ImageReader;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.view.Display;
import java.nio.ByteBuffer;
import java.util.function.Consumer;

/** Records the screen while a game is guided, for as long as the player allows it, and holds the overlay. */
public final class Guide extends Service {
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static volatile Guide now;
    static volatile int row;

    private Over over;
    private MediaProjection from;
    private VirtualDisplay to;
    private DisplayManager.DisplayListener turned;
    private volatile ImageReader reader;
    private Image last;
    private volatile int w, h;

    static boolean on() { return now != null && now.from != null; }
    static String told() { Guide g = now; return g == null ? "" : g.w + " x " + g.h; }
    /** For the overlay, on the main thread; without one nothing happens. */
    static void show(Consumer<Over> what) { MAIN.post(() -> { Guide g = now; if (g != null && g.over != null) what.accept(g.over); }); }

    private static Point real(Context c) { Point p = new Point(); c.getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY).getRealSize(p); return p; }
    static int[] size() { Point p = real(Side.app); return new int[] { p.x, p.y }; }

    /** 0: nothing is recorded, 1: something else is in front, 2: the game; whether the whole screen is recorded; width and height. */
    static int[] screen() {
        Guide g = now;
        if (g == null || g.from == null || g.reader == null) return new int[] { 0, 0, 0, 0 };
        // Android does not say which program is in front. Games lie on their side. Whether the screen is on is asked for: told by itself,
        // Android at times leaves out that it is on again, when that comes soon after it went off.
        boolean front = g.w > g.h && !Main.front && g.getSystemService(PowerManager.class).isInteractive();
        return new int[] { front ? 2 : 1, 1, g.w, g.h };
    }
    /** Only while Rust holds back `close`. The newest picture; if nothing has changed on the screen, the one before. */
    static Object frame(int w, int h) {
        Guide g = now;
        ImageReader r = g == null ? null : g.reader;
        if (r == null || r.getWidth() != w || r.getHeight() != h) return null;
        Image i = r.acquireLatestImage();
        if (i != null) { if (g.last != null) g.last.close(); g.last = i; }
        if (g.last == null) return null;
        Image.Plane p = g.last.getPlanes()[0];
        row = p.getRowStride();
        ByteBuffer b = p.getBuffer();
        return b.isDirect() ? b : null;
    }
    static void close() {
        Guide g = now;
        if (g == null) return;
        if (g.last != null) { g.last.close(); g.last = null; }
        if (g.reader != null) { g.reader.close(); g.reader = null; }
    }

    static void start(Context c, int code, Intent allowed) { c.startForegroundService(new Intent(c, Guide.class).putExtra("code", code).putExtra("allowed", allowed)); }
    static void stop(Context c) { c.stopService(new Intent(c, Guide.class)); }

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        NotificationManager m = getSystemService(NotificationManager.class);
        m.createNotificationChannel(new NotificationChannel("guide", "指引", NotificationManager.IMPORTANCE_LOW));
        Notification n = new Notification.Builder(this, "guide").setSmallIcon(getResources().getIdentifier("small", "drawable", getPackageName())).setContentTitle("正在指引").setOngoing(true)
            .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, Main.class), PendingIntent.FLAG_IMMUTABLE)).build();
        startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
        Intent allowed = i == null ? null : i.getParcelableExtra("allowed");
        if (allowed == null || from != null) { if (from == null) stopSelf(); return START_NOT_STICKY; }
        Side.start(this);
        now = this;
        over = new Over(this);
        from = getSystemService(MediaProjectionManager.class).getMediaProjection(i.getIntExtra("code", 0), allowed);
        from.registerCallback(new MediaProjection.Callback() {
            // The player or Android has ended it, as when the screen is locked.
            @Override public void onStop() { Main.heard("{\"do\":\"start\",\"on\":false}"); stopSelf(); }
            @Override public void onCapturedContentResize(int width, int height) { fit(width, height); }
        }, MAIN);
        Point p = real(this);
        fit(p.x, p.y);
        if (android.os.Build.VERSION.SDK_INT < 34) {
            turned = new DisplayManager.DisplayListener() {
                @Override public void onDisplayAdded(int d) {}
                @Override public void onDisplayRemoved(int d) {}
                @Override public void onDisplayChanged(int d) { if (d == Display.DEFAULT_DISPLAY) { Point p = real(Guide.this); fit(p.x, p.y); } }
            };
            getSystemService(DisplayManager.class).registerDisplayListener(turned, MAIN);
        }
        return START_NOT_STICKY;
    }
    /** Records in this size from now on. */
    private void fit(int width, int height) {
        if (from == null || width == w && height == h && reader != null) return;
        if (to != null) to.setSurface(null);
        Side.unread();
        w = width;
        h = height;
        ImageReader r = ImageReader.newInstance(w, h, PixelFormat.RGBA_8888, 3);
        int dpi = getResources().getDisplayMetrics().densityDpi;
        if (to == null) to = from.createVirtualDisplay("Buoy", w, h, dpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, r.getSurface(), null, null);
        else { to.resize(w, h, dpi); to.setSurface(r.getSurface()); }
        reader = r;
    }
    @Override public void onDestroy() {
        if (turned != null) getSystemService(DisplayManager.class).unregisterDisplayListener(turned);
        if (over != null) over.end();
        over = null;
        if (to != null) to.release();
        Side.unread();
        MediaProjection p = from;
        from = null;
        if (now == this) now = null;
        if (p != null) p.stop();
        super.onDestroy();
    }
}
