package buoy;

import android.app.Activity;
import android.app.Instrumentation;
import android.graphics.Bitmap;
import android.hardware.input.InputManager;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowManager.LayoutParams;
import android.view.inspector.WindowInspector;
import java.util.function.Consumer;

/**
 * That the overlay leaves no window behind and never hides the game from the finger: Android lets no touch through where windows of one
 * program that take none are together more opaque than it allows. See try.sh.
 */
public final class Windows extends Instrumentation {
    private static final int TIMES = 50;
    private static final String KEYS = "{\"keys\":[{\"plugin\":\"p\",\"id\":\"k\",\"name\":\"k\"}],\"notes\":true,\"moving\":";
    private Over over;
    private float most;
    private final StringBuilder wrong = new StringBuilder();

    @Override public void onCreate(Bundle b) { super.onCreate(b); start(); }
    @Override public void onStart() {
        Side.app = getTargetContext().getApplicationContext();
        most = Build.VERSION.SDK_INT >= 31 ? Side.app.getSystemService(InputManager.class).getMaximumObscuringOpacityForTouch() : 1f;
        runOnMainSync(() -> over = new Over(Side.app));
        Bitmap b = Bitmap.createBitmap(300, 60, Bitmap.Config.ARGB_8888);
        Consumer<String> panel = n -> { over.panel(n, b, 700, 20); over.needle(n, 0, b, 0, 0); over.needles(n, 1); };
        each("a panel comes and goes", 0, () -> panel.accept("1/p/a"), () -> over.drop("1/p/a"));
        each("a panel comes and all is cleared", 0, () -> panel.accept("1/p/a"), () -> over.clear());
        each("a map comes and goes", 0, () -> over.map("0/p/m", new int[] { 100, 60, 200, 200, 0, 0, 0, 0 }, true, b, null, 0, 0, 0, 0), () -> over.drop("0/p/m"));
        each("a key in a panel", 0, () -> { panel.accept("1/p/a"); over.spots("[{\"plugin\":\"p\",\"id\":\"k\",\"at\":[700,20,80,60]}]"); }, () -> { over.spots("[]"); over.drop("1/p/a"); });
        each("the game comes to the front and goes", 0, () -> { over.buttons(KEYS + "false}", true); panel.accept("1/p/a"); }, () -> { over.drop("1/p/a"); over.buttons(KEYS + "false}", false); });
        runOnMainSync(() -> { over.buttons(KEYS + "false}", true); panel.accept("1/p/a"); });
        each("one panel for another", 2, () -> { panel.accept("1/p/photo"); over.drop("1/p/a"); }, () -> { panel.accept("1/p/a"); over.drop("1/p/photo"); });
        each("the panels are moved", 2, () -> over.buttons(KEYS + "true}", true), () -> over.buttons(KEYS + "false}", true));
        each("the panels are moved and gone meanwhile", 2, () -> { over.buttons(KEYS + "true}", true); over.drop("1/p/a"); }, () -> { over.buttons(KEYS + "false}", true); panel.accept("1/p/a"); });
        each("the service ends", 0, () -> { over = new Over(Side.app); over.buttons(KEYS + "false}", true); panel.accept("1/p/a"); }, () -> over.end());
        Bundle r = new Bundle();
        r.putString(REPORT_KEY_STREAMRESULT, wrong.length() == 0 ? "ok\n" : wrong.toString());
        finish(wrong.length() == 0 ? Activity.RESULT_OK : Activity.RESULT_CANCELED, r);
    }

    /** Both within one turn of the main thread, before Android has shown anything, and then each on its own. `stay`: the windows after it. */
    private void each(String what, int stay, Runnable on, Runnable off) {
        if (what.equals("the service ends")) runOnMainSync(() -> over.end());
        for (int i = 0; i < TIMES; i++) {
            boolean apart = i % 2 == 1;
            runOnMainSync(() -> { on.run(); look(what, -1); if (!apart) { off.run(); look(what, stay); } });
            if (apart) { waitForIdleSync(); runOnMainSync(() -> { look(what, -1); off.run(); look(what, stay); }); }
        }
        waitForIdleSync();
        runOnMainSync(() -> look(what, stay));
    }
    private void look(String what, int windows) {
        float through = 1;
        int all = 0;
        for (View v : WindowInspector.getGlobalWindowViews()) {
            if (!(v.getLayoutParams() instanceof LayoutParams)) continue;
            LayoutParams p = (LayoutParams) v.getLayoutParams();
            if (p.type != LayoutParams.TYPE_APPLICATION_OVERLAY) continue;
            all++;
            if ((p.flags & LayoutParams.FLAG_NOT_TOUCHABLE) != 0) through *= 1 - p.alpha;
        }
        boolean opaque = Build.VERSION.SDK_INT >= 31 && 1 - through > most + 1e-4;
        if (!opaque && (windows < 0 || all == windows) || wrong.indexOf(what) >= 0) return;
        wrong.append(what).append(": ").append(all).append(" windows, ").append(Math.round(100 - 100 * through)).append(" % opaque\n");
    }
}
