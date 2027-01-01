package buoy;

import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Outline;
import android.graphics.PixelFormat;
import android.graphics.drawable.GradientDrawable;
import android.hardware.input.InputManager;
import android.os.Build;
import android.os.SystemClock;
import android.util.DisplayMetrics;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.ViewOutlineProvider;
import android.view.WindowManager;
import android.view.animation.LinearInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The overlay: one window over the whole screen that lets every touch through, and small ones that take touches, for the button and
 * for the keys in panels. One and not several: Android stops touches where windows of one program together cover too much, and those
 * that lie on each other add up. Only on the main thread.
 */
final class Over {
    private static final int GROUND = 0xf0182025, TEXT = 0xffeef1f5;
    private final Context c;
    private final WindowManager wm;
    private final SharedPreferences kept;
    private final float dp;
    private FrameLayout over;
    private final Map<String, Pane> panes = new HashMap<>();
    private final List<View> touch = new ArrayList<>();
    private ImageView button;
    /** The button as it stands on the screen, for whoever wants to know whether a picture has us in it. */
    volatile Mark mark;
    /** Whether a plugin has ever shown anything. */
    volatile boolean drew;
    private LinearLayout menu;
    private JSONArray keys = new JSONArray();
    private boolean moving, notes, stands, walks;
    /** When a touch beside the menu shut it. */
    private long left;
    private String spots = "[]";

    private static final class Pane { FrameLayout all; ImageView own; List<ImageView> needles = new ArrayList<>(); FrameLayout slides; ImageView rim; }

    /** `look`: how bright each pixel is, row by row; `since`: when it came to this place. */
    static final class Mark {
        final int x, y, side; final float[] look; final long since = SystemClock.uptimeMillis();
        Mark(int x, int y, int side, float[] look) { this.x = x; this.y = y; this.side = side; this.look = look; }
        /** How much what lies there resembles the button, up to 1. It lets a quarter of the game through, which hardly matters for that. */
        float in(ByteBuffer b, int row) {
            double a = 0, c = 0, aa = 0, cc = 0, ac = 0;
            int n = side * side;
            for (int i = 0; i < n; i++) {
                int at = (y + i / side) * row + (x + i % side) * 4;
                float p = look[i], q = (b.get(at) & 255) + (b.get(at + 1) & 255) + (b.get(at + 2) & 255);
                a += p; c += q; aa += p * p; cc += q * q; ac += p * q;
            }
            double both = (aa - a * a / n) * (cc - c * c / n);
            return both <= 0 ? 0 : (float) ((ac - a * c / n) / Math.sqrt(both));
        }
    }

    Over(Context c) {
        this.c = c;
        wm = c.getSystemService(WindowManager.class);
        kept = c.getSharedPreferences("over", 0);
        DisplayMetrics m = new DisplayMetrics();
        wm.getDefaultDisplay().getRealMetrics(m);
        dp = m.density;
    }

    private WindowManager.LayoutParams window(int w, int h, boolean touched) {
        WindowManager.LayoutParams p = new WindowManager.LayoutParams(w, h, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS | WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED | (touched ? 0 : WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE), PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.TOP | Gravity.LEFT;
        p.setTitle("Buoy");
        p.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= 30 ? WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS : WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        if (Build.VERSION.SDK_INT >= 30) p.setFitInsetsTypes(0);
        // Above this the game would not be touched any more where something of ours lies over it.
        if (!touched) p.alpha = Build.VERSION.SDK_INT >= 31 ? c.getSystemService(InputManager.class).getMaximumObscuringOpacityForTouch() : 1f;
        return p;
    }
    private WindowManager.LayoutParams whole() {
        int[] s = Guide.size();
        return window(s[0], s[1], moving);
    }
    private FrameLayout over() {
        if (over == null) {
            over = new FrameLayout(c);
            over.setOnTouchListener((v, e) -> {
                int a = e.getActionMasked();
                Side.finger(a == MotionEvent.ACTION_DOWN ? 0 : a == MotionEvent.ACTION_MOVE ? 1 : 2, e.getRawX(), e.getRawY());
                return true;
            });
            wm.addView(over, whole());
            // Nothing of ours lies over the button: it is touched, and looked for in the picture.
            if (button != null) { WindowManager.LayoutParams p = (WindowManager.LayoutParams) button.getLayoutParams(); go(wm, button); wm.addView(button, p); }
        }
        return over;
    }
    /**
     * Not `isAttachedToWindow`: that comes only with the next picture. A window that goes before it would stay for ever, and two over
     * the whole screen are more than Android lets a touch through.
     */
    private static void go(WindowManager wm, View v) { if (v != null && v.getParent() != null) wm.removeViewImmediate(v); }

    // ---- what plugins show

    void clear() { go(wm, over); over = null; panes.clear(); spots("[]"); }
    void end() { clear(); shut(); unbutton(); }
    private void unbutton() { mark = null; go(wm, button); button = null; }
    void drop(String name) {
        Pane p = panes.remove(name);
        if (p != null && over != null) over.removeView(p.all);
        if (panes.isEmpty() && !moving) { go(wm, over); over = null; }
    }
    private ImageView picture(FrameLayout in) { ImageView i = new ImageView(c); i.setScaleType(ImageView.ScaleType.FIT_XY); in.addView(i, new FrameLayout.LayoutParams(0, 0)); return i; }
    private static void put(ImageView i, Bitmap b, float x, float y) {
        i.setImageBitmap(b);
        FrameLayout.LayoutParams p = (FrameLayout.LayoutParams) i.getLayoutParams();
        int w = b == null ? 0 : b.getWidth(), h = b == null ? 0 : b.getHeight();
        if (p.width != w || p.height != h || p.leftMargin != Math.round(x) || p.topMargin != Math.round(y)) { p.width = w; p.height = h; p.leftMargin = Math.round(x); p.topMargin = Math.round(y); i.setLayoutParams(p); }
    }
    private Pane pane(String name) {
        Pane p = panes.get(name);
        if (p == null) {
            p = new Pane();
            drew = true;
            p.all = new FrameLayout(c);
            // Views lie below the panels; what belongs to them says its first letter.
            if (name.startsWith("0")) over().addView(p.all, 0); else over().addView(p.all);
            panes.put(name, p);
        }
        return p;
    }
    void panel(String name, Bitmap b, int x, int y) {
        Pane p = pane(name);
        if (p.own == null) p.own = picture(p.all);
        put(p.own, b, 0, 0);
        place(p.all, x, y, b.getWidth(), b.getHeight());
    }
    private static void place(View v, int x, int y, int w, int h) {
        FrameLayout.LayoutParams p = (FrameLayout.LayoutParams) v.getLayoutParams();
        if (p.width != w || p.height != h || p.leftMargin != x || p.topMargin != y) { p.width = w; p.height = h; p.leftMargin = x; p.topMargin = y; v.setLayoutParams(p); }
    }
    void needle(String name, int i, Bitmap b, float x, float y) {
        Pane p = pane(name);
        while (p.needles.size() <= i) p.needles.add(picture(p.all));
        ImageView n = p.needles.get(i);
        put(n, b, x, y);
        n.setPivotX(b.getWidth() / 2f);
        n.setPivotY(b.getHeight() / 2f);
    }
    void needles(String name, int n) { Pane p = pane(name); while (p.needles.size() > n) p.all.removeView(p.needles.remove(p.needles.size() - 1)); }
    void turn(String name, int i, float from, float to, int ms) {
        Pane p = panes.get(name);
        if (p == null || i >= p.needles.size()) return;
        View n = p.needles.get(i);
        n.animate().cancel();
        n.setRotation(from);
        if (ms > 0 && from != to) n.animate().rotation(to).setInterpolator(new LinearInterpolator()).setDuration(ms).start(); else n.setRotation(to);
    }
    /** `at`: the view, then where in it the map and the rim lie. */
    void map(String name, int[] at, boolean round, Bitmap map, Bitmap rim, float x, float y, float turn, int ms) {
        Pane p = pane(name);
        if (p.slides == null) {
            p.slides = new FrameLayout(c);
            p.slides.setClipChildren(false);
            p.all.addView(p.slides);
            p.own = picture(p.slides);
            p.rim = picture(p.all);
            p.all.setClipToOutline(true);
        }
        place(p.all, at[0], at[1], at[2], at[3]);
        p.all.setOutlineProvider(new ViewOutlineProvider() { @Override public void getOutline(View v, Outline o) { if (round) o.setOval(0, 0, at[2], at[3]); else o.setRect(0, 0, at[2], at[3]); } });
        put(p.own, map, at[4], at[5]);
        put(p.rim, rim, at[6], at[7]);
        slide(p.slides, at[2] / 2f, at[3] / 2f, x, y, turn, ms);
        slide(p.rim, at[2] / 2f - at[6], at[3] / 2f - at[7], 0, 0, turn, ms);
    }
    private static void slide(View v, float px, float py, float x, float y, float turn, int ms) {
        v.animate().cancel();
        v.setPivotX(px);
        v.setPivotY(py);
        v.setTranslationX(ms > 0 ? x : 0);
        v.setTranslationY(ms > 0 ? y : 0);
        v.setRotation(ms > 0 ? turn : 0);
        if (ms > 0 && (x != 0 || y != 0 || turn != 0)) v.animate().translationX(0).translationY(0).rotation(0).setInterpolator(new LinearInterpolator()).setDuration(ms).start();
    }

    // ---- what the player touches

    /** The keys in panels: nothing is seen of these windows, the keys themselves lie below. */
    void spots(String json) {
        if (json.equals(spots)) return;
        spots = json;
        for (View v : touch) go(wm, v);
        touch.clear();
        try {
            JSONArray all = new JSONArray(json);
            for (int i = 0; i < all.length(); i++) {
                JSONObject k = all.getJSONObject(i);
                JSONArray r = k.getJSONArray("at");
                String plugin = k.getString("plugin"), id = k.getString("id");
                View v = new View(c);
                v.setOnClickListener(x -> Side.key(plugin, id));
                WindowManager.LayoutParams p = window(r.getInt(2), r.getInt(3), true);
                p.x = r.getInt(0);
                p.y = r.getInt(1);
                wm.addView(v, p);
                touch.add(v);
            }
        } catch (Exception e) { android.util.Log.w("buoy", e); }
    }

    void buttons(String json, boolean front) {
        try {
            JSONObject o = new JSONObject(json);
            keys = o.getJSONArray("keys");
            notes = o.optBoolean("notes");
            stands = o.optBoolean("stands");
            walks = o.optBoolean("walks");
            boolean m = o.getBoolean("moving");
            // Whoever is done with the panels wants to see the game, not the menu.
            if (m != moving) { moving = m; shut(); wm.updateViewLayout(over(), whole()); }
        } catch (Exception e) { android.util.Log.w("buoy", e); }
        boolean was = menu != null;
        shut();
        if (!front) { unbutton(); return; }
        if (button == null) button();
        if (was || moving) open();
    }
    private int px(float d) { return Math.round(d * dp); }
    private void button() {
        int side = px(40);
        button = new ImageView(c);
        Bitmap b = Bitmap.createScaledBitmap(BitmapFactory.decodeResource(c.getResources(), c.getResources().getIdentifier("face", "drawable", c.getPackageName())), side, side, true);
        int[] px = new int[side * side];
        b.getPixels(px, 0, side, 0, 0, side, side);
        float[] look = new float[side * side];
        for (int i = 0; i < look.length; i++) look[i] = ((px[i] >> 16 & 255) + (px[i] >> 8 & 255) + (px[i] & 255)) * (px[i] >>> 24) / 255f;
        button.setImageBitmap(b);
        WindowManager.LayoutParams p = window(side, side, true);
        int[] s = Guide.size();
        p.x = Math.max(0, Math.min(s[0] - side, Math.round(kept.getFloat("x", 0.004f) * s[0])));
        p.y = Math.max(0, Math.min(s[1] - side, Math.round(kept.getFloat("y", 0.55f) * s[1])));
        p.alpha = 0.75f;
        button.setOnTouchListener(new View.OnTouchListener() {
            float dx, dy, fx, fy; boolean moved;
            @Override public boolean onTouch(View v, MotionEvent e) {
                switch (e.getActionMasked()) {
                    case MotionEvent.ACTION_DOWN: fx = e.getRawX(); fy = e.getRawY(); dx = p.x - fx; dy = p.y - fy; moved = false; break;
                    case MotionEvent.ACTION_MOVE:
                        moved |= Math.hypot(e.getRawX() - fx, e.getRawY() - fy) > ViewConfiguration.get(c).getScaledTouchSlop();
                        if (moved) { int[] s = Guide.size(); shut(); p.x = Math.max(0, Math.min(s[0] - side, Math.round(e.getRawX() + dx))); p.y = Math.max(0, Math.min(s[1] - side, Math.round(e.getRawY() + dy))); wm.updateViewLayout(v, p); mark = new Mark(p.x, p.y, side, look); }
                        break;
                    case MotionEvent.ACTION_UP:
                        if (moved) { int[] s = Guide.size(); kept.edit().putFloat("x", (float) p.x / s[0]).putFloat("y", (float) p.y / s[1]).apply(); }
                        // Touching it has just shut the menu, as every touch beside that does.
                        else if (menu == null) { if (SystemClock.uptimeMillis() - left > 400) open(); } else if (!moving) shut();
                }
                return true;
            }
        });
        wm.addView(button, p);
        mark = new Mark(p.x, p.y, side, look);
    }
    private void shut() { go(wm, menu); menu = null; }
    /** On the left what plugins offer, on the right what the program does: one column would be too high for a phone on its side. */
    private void open() {
        shut();
        menu = new LinearLayout(c);
        GradientDrawable g = new GradientDrawable();
        g.setColor(GROUND);
        g.setCornerRadius(px(10));
        menu.setBackground(g);
        menu.setPadding(px(4), px(6), px(4), px(6));
        LinearLayout own = column();
        if (moving) entry(own, "完成", () -> Side.key("", "moves"));
        else {
            LinearLayout theirs = column();
            if (keys.length() > 0) menu.addView(theirs);
            for (int i = 0; i < keys.length(); i++) {
                JSONObject k = keys.optJSONObject(i);
                entry(theirs, k.optString("name"), () -> { shut(); Side.key(k.optString("plugin"), k.optString("id")); });
            }
            if (stands) {
                entry(own, "放标记", () -> { shut(); Side.key("", "mark"); });
                // What he sees now goes along, and the page comes with the map around him.
                entry(own, "实景提示", () -> { shut(); Side.key("", "near"); Main.come(c); });
                entry(own, walks ? "结束录制" : "录制路线", () -> { shut(); Side.key("", "walk"); });
            }
            entry(own, "移动悬浮框", () -> Side.key("", "moves"));
            if (notes) entry(own, "标记问题", () -> { shut(); Side.key("", "note"); });
            entry(own, "打开 Buoy", () -> { shut(); Main.come(c); });
        }
        menu.addView(own);
        menu.setOnTouchListener((v, e) -> { if (e.getActionMasked() != MotionEvent.ACTION_OUTSIDE || moving) return false; shut(); left = SystemClock.uptimeMillis(); return true; });
        menu.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED);
        int[] s = Guide.size();
        WindowManager.LayoutParams b = (WindowManager.LayoutParams) button.getLayoutParams(), p = window(menu.getMeasuredWidth(), menu.getMeasuredHeight(), true);
        p.flags |= WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH;
        boolean right = b.x + b.width + px(6) + p.width > s[0];
        p.x = right ? b.x - px(6) - p.width : b.x + b.width + px(6);
        p.y = Math.max(0, Math.min(s[1] - p.height, b.y + b.height / 2 - p.height / 2));
        wm.addView(menu, p);
    }
    private LinearLayout column() { LinearLayout l = new LinearLayout(c); l.setOrientation(LinearLayout.VERTICAL); return l; }
    private void entry(LinearLayout to, String t, Runnable does) {
        TextView v = new TextView(c);
        v.setText(t);
        v.setTextColor(TEXT);
        v.setTextSize(14);
        v.setGravity(Gravity.CENTER_VERTICAL);
        v.setPadding(px(14), 0, px(14), 0);
        v.setMinWidth(px(104));
        v.setHeight(px(42));
        v.setOnClickListener(x -> does.run());
        to.addView(v);
    }
}
