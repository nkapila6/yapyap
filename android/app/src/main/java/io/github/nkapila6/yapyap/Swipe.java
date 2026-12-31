package io.github.nkapila6.yapyap;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Rect;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.widget.FrameLayout;
import android.widget.TextView;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * Swipe typing on the letter keys: slide over the letters of a word without lifting, and the word is typed.
 *
 * <p>A tap still types one letter: only a slide longer than about half a key becomes a swipe. The decoder compares the
 * path with the path each word would draw between its keys' centres (both resampled to the same number of points), and
 * weighs that against how common the word is. English only, from a list of common words in {@code res/raw/words.txt}.
 */
final class Swipe extends FrameLayout {
    interface Typed {
        /** The best word, and the next best for the suggestion chips. */
        void word(String best, List<String> others);
    }

    private static final int N = 40;
    private static String[] words;
    private static float[][] cache; // the ideal path for each word, filled as it is needed
    private static float cachedQ = -1, cachedM = -1; // where q and m were when it was filled

    private final List<TextView> keys;
    private final Typed typed;
    private final Paint trail = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private final List<float[]> points = new ArrayList<>();
    private final float slop;
    private float downX, downY;
    private boolean swiping;
    private ValueAnimator fade;

    Swipe(Context c, View page, List<TextView> keys, Typed typed) {
        super(c);
        this.keys = keys;
        this.typed = typed;
        addView(page, new LayoutParams(-1, -1));
        setWillNotDraw(false);
        trail.setStyle(Paint.Style.STROKE);
        trail.setStrokeCap(Paint.Cap.ROUND);
        trail.setStrokeJoin(Paint.Join.ROUND);
        trail.setStrokeWidth(c.getResources().getDisplayMetrics().density * 5);
        slop = ViewConfiguration.get(c).getScaledTouchSlop();
        load(c);
    }

    void setColor(int color) {
        trail.setColor(color);
    }

    /** Reads the word list once, off the main thread. */
    private static void load(Context c) {
        if (words != null) return;
        Context app = c.getApplicationContext();
        new Thread(() -> {
            List<String> out = new ArrayList<>();
            Set<String> seen = new HashSet<>();
            try (BufferedReader r = new BufferedReader(new InputStreamReader(app.getResources().openRawResource(R.raw.words)))) {
                for (String line; (line = r.readLine()) != null; ) {
                    String w = line.trim().toLowerCase();
                    if (letters(w).length() >= 2 && seen.add(w)) out.add(w);
                }
            } catch (Exception ignored) {
            }
            cache = new float[out.size()][];
            words = out.toArray(new String[0]);
        }, "yapyap-words").start();
    }

    private static String letters(String w) {
        StringBuilder b = new StringBuilder();
        for (char ch : w.toCharArray()) if (ch >= 'a' && ch <= 'z') b.append(ch);
        return b.toString();
    }

    // ---- touch ----

    @Override
    public boolean onInterceptTouchEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = e.getX();
                downY = e.getY();
                swiping = false;
                points.clear();
                points.add(new float[] {downX, downY});
                return false;
            case MotionEvent.ACTION_MOVE:
                points.add(new float[] {e.getX(), e.getY()});
                // Further than half a key from where the finger came down: a swipe, not a tap.
                if (words != null && Math.hypot(e.getX() - downX, e.getY() - downY) > Math.max(slop * 2, keyWidth() * 0.55f)) {
                    swiping = true;
                    if (fade != null) fade.cancel();
                    trail.setAlpha(255);
                    return true; // the key under the finger gets a cancel and types nothing
                }
                return false;
            default:
                return false;
        }
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        if (!swiping) return false;
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_MOVE:
                for (int h = 0; h < e.getHistorySize(); h++) points.add(new float[] {e.getHistoricalX(h), e.getHistoricalY(h)});
                points.add(new float[] {e.getX(), e.getY()});
                invalidate();
                return true;
            case MotionEvent.ACTION_UP:
                points.add(new float[] {e.getX(), e.getY()});
                decode();
                fadeTrail();
                swiping = false;
                return true;
            case MotionEvent.ACTION_CANCEL:
                fadeTrail();
                swiping = false;
                return true;
            default:
                return true;
        }
    }

    @Override
    protected void dispatchDraw(Canvas c) {
        super.dispatchDraw(c);
        if (points.size() < 2 || trail.getAlpha() == 0) return;
        // The trail, thinning toward its older end.
        path.reset();
        int from = Math.max(0, points.size() - 60);
        path.moveTo(points.get(from)[0], points.get(from)[1]);
        for (int i = from + 1; i < points.size(); i++) {
            float[] a = points.get(i - 1), b = points.get(i);
            path.quadTo(a[0], a[1], (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
        }
        c.drawPath(path, trail);
    }

    private void fadeTrail() {
        fade = ValueAnimator.ofInt(trail.getAlpha(), 0).setDuration(220);
        fade.addUpdateListener(a -> {
            trail.setAlpha((int) a.getAnimatedValue());
            invalidate();
        });
        fade.start();
    }

    // ---- decoding ----

    private float keyWidth() {
        return keys.isEmpty() ? 80 : keys.get(0).getWidth();
    }

    /** Each letter's key centre, in this view's coordinates, or null when the keys are not laid out. */
    private float[][] centres() {
        float[][] at = new float[26][];
        Rect r = new Rect();
        for (TextView k : keys) {
            String s = k.getText().toString().toLowerCase();
            if (s.length() != 1 || s.charAt(0) < 'a' || s.charAt(0) > 'z') continue;
            k.getDrawingRect(r);
            offsetDescendantRectToMyCoords(k, r);
            at[s.charAt(0) - 'a'] = new float[] {r.exactCenterX(), r.exactCenterY()};
        }
        for (float[] a : at) if (a == null) return null;
        return at;
    }

    private void decode() {
        String[] list = words;
        float[][] at = centres();
        if (list == null || at == null || points.size() < 3) return;
        // The keys moved (the keyboard was laid out again): the paths drawn for the old places are wrong now.
        if (at['q' - 'a'][0] != cachedQ || at['m' - 'a'][1] != cachedM) {
            cache = new float[list.length][];
            cachedQ = at['q' - 'a'][0];
            cachedM = at['m' - 'a'][1];
        }
        float key = keyWidth();
        float[] gesture = resample(points);
        char first = nearest(at, points.get(0)), last = nearest(at, points.get(points.size() - 1));
        String[] best = new String[4];
        double[] score = new double[4];
        Arrays.fill(score, Double.MAX_VALUE);
        for (int i = 0; i < list.length; i++) {
            String l = letters(list[i]);
            // Only words that start and end near where the finger did.
            if (!near(at, l.charAt(0), points.get(0), key) || !near(at, l.charAt(l.length() - 1), points.get(points.size() - 1), key)) {
                continue;
            }
            if (cache[i] == null) cache[i] = ideal(at, l);
            double d = distance(gesture, cache[i]) / key;
            // Common words win close calls: about a fifth of a key for each tenfold drop in rank.
            double s = d + 0.09 * Math.log(i + 10);
            if (l.charAt(0) != first) s += 0.15;
            if (l.charAt(l.length() - 1) != last) s += 0.15;
            for (int k = 0; k < best.length; k++) {
                if (s < score[k]) {
                    System.arraycopy(score, k, score, k + 1, best.length - k - 1);
                    System.arraycopy(best, k, best, k + 1, best.length - k - 1);
                    score[k] = s;
                    best[k] = list[i];
                    break;
                }
            }
        }
        if (best[0] == null) return;
        List<String> others = new ArrayList<>();
        for (int k = 1; k < best.length; k++) if (best[k] != null) others.add(best[k]);
        typed.word(best[0], others);
    }

    private static char nearest(float[][] at, float[] p) {
        int best = 0;
        double d = Double.MAX_VALUE;
        for (int i = 0; i < 26; i++) {
            double di = Math.hypot(at[i][0] - p[0], at[i][1] - p[1]);
            if (di < d) {
                d = di;
                best = i;
            }
        }
        return (char) ('a' + best);
    }

    private static boolean near(float[][] at, char ch, float[] p, float key) {
        float[] c = at[ch - 'a'];
        return Math.hypot(c[0] - p[0], c[1] - p[1]) < key * 1.5f;
    }

    /** The path a word draws: from key centre to key centre, a doubled letter counted once. */
    private static float[] ideal(float[][] at, String w) {
        List<float[]> pts = new ArrayList<>();
        char prev = 0;
        for (char ch : w.toCharArray()) {
            if (ch == prev) continue;
            pts.add(at[ch - 'a']);
            prev = ch;
        }
        if (pts.size() == 1) pts.add(pts.get(0));
        return resample(pts);
    }

    /** {@code pts} as N points spaced evenly along its length, flattened to x0, y0, x1, y1, … */
    private static float[] resample(List<float[]> pts) {
        double total = 0;
        for (int i = 1; i < pts.size(); i++) total += Math.hypot(pts.get(i)[0] - pts.get(i - 1)[0], pts.get(i)[1] - pts.get(i - 1)[1]);
        float[] out = new float[N * 2];
        if (total == 0) {
            for (int i = 0; i < N; i++) {
                out[2 * i] = pts.get(0)[0];
                out[2 * i + 1] = pts.get(0)[1];
            }
            return out;
        }
        double step = total / (N - 1), walked = 0;
        int seg = 1, n = 0;
        out[n++] = pts.get(0)[0];
        out[n++] = pts.get(0)[1];
        for (int k = 1; k < N; k++) {
            double want = k * step;
            while (seg < pts.size() - 1) {
                double len = Math.hypot(pts.get(seg)[0] - pts.get(seg - 1)[0], pts.get(seg)[1] - pts.get(seg - 1)[1]);
                if (walked + len >= want) break;
                walked += len;
                seg++;
            }
            float[] a = pts.get(seg - 1), b = pts.get(seg);
            double len = Math.hypot(b[0] - a[0], b[1] - a[1]);
            double t = len == 0 ? 0 : Math.min(1, (want - walked) / len);
            out[n++] = (float) (a[0] + (b[0] - a[0]) * t);
            out[n++] = (float) (a[1] + (b[1] - a[1]) * t);
        }
        return out;
    }

    private static double distance(float[] a, float[] b) {
        double sum = 0;
        for (int i = 0; i < N; i++) sum += Math.hypot(a[2 * i] - b[2 * i], a[2 * i + 1] - b[2 * i + 1]);
        return sum / N;
    }
}
