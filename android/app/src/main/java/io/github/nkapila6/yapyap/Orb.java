package io.github.nkapila6.yapyap;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.os.SystemClock;
import android.view.View;

/**
 * yapyap's voice orb: a coral disc that breathes while idle, ripples with your voice while listening, traces a ring
 * while a model loads, and pops when the words are in. Drawn by hand on a canvas, with no animation library.
 */
final class Orb extends View {
    static final int IDLE = 0, LOADING = 1, LISTENING = 2, FINISHING = 3;

    /** The colours to pick from, and their names. */
    static final int[] COLORS = {0xFFE24B4A, 0xFF7C5CFF, 0xFF13A89E, 0xFF3B82F6, 0xFFF59E0B, 0xFF6B7280};
    static final String[] COLOR_NAMES = {"Coral", "Violet", "Teal", "Blue", "Amber", "Graphite"};
    /** The icons to pick from: the logo's sound bars, a mic, or a plain disc. */
    static final String[] ICON_NAMES = {"yapyap", "Mic", "None"};

    static int colorChoice(Context c) {
        return Math.max(0, Math.min(COLORS.length - 1, Models.prefs(c).getInt("orb_color", 0)));
    }

    static int iconChoice(Context c) {
        return Models.prefs(c).getInt("orb_icon", 0);
    }

    /** Mixes {@code a} toward {@code b} by {@code k} (0 to 1). */
    private static int mix(int a, int b, float k) {
        int r = (int) (Color.red(a) + (Color.red(b) - Color.red(a)) * k);
        int g = (int) (Color.green(a) + (Color.green(b) - Color.green(a)) * k);
        int bl = (int) (Color.blue(a) + (Color.blue(b) - Color.blue(a)) * k);
        return Color.rgb(r, g, bl);
    }
    private static final int POINTS = 72;

    private float core;
    private final boolean ring;
    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path blob = new Path();
    private final RectF arc = new RectF();
    private Drawable icon;
    private int state = IDLE;
    /** The picked colour, a darker one for listening and a lighter one for the aura. */
    private int base, dark, light;
    private int iconRes = R.drawable.ic_mic;
    /** The voice level as last heard, and as drawn (eased toward it, so ten readings a second look smooth). */
    private float heard, shown;
    private long popAt;

    /**
     * @param coreDp the radius of the solid disc; the view should be about 1.5 times as wide as the disc, to leave
     *               room for the ripples
     * @param ring   a thin white ring around the disc, so it stands out over any app
     */
    Orb(Context c, float coreDp, boolean ring) {
        super(c);
        this.core = coreDp * c.getResources().getDisplayMetrics().density;
        this.ring = ring;
        stroke.setStyle(Paint.Style.STROKE);
        applyLook();
    }

    /** Changes the disc's radius; the caller resizes the view to about three times it. */
    void setCore(float dp) {
        core = dp * getResources().getDisplayMetrics().density;
        invalidate();
    }

    /** Reads the picked colour and icon again. */
    void applyLook() {
        base = COLORS[colorChoice(getContext())];
        dark = mix(base, Color.BLACK, 0.2f);
        light = mix(base, Color.WHITE, 0.25f);
        setIcon(iconRes);
    }

    /** {@code R.drawable.ic_mic} stands for the picked icon; {@code ic_stop} shows unless the plain disc was picked. */
    void setIcon(int res) {
        iconRes = res;
        int pick = iconChoice(getContext());
        int show = res == R.drawable.ic_mic ? (pick == 1 ? R.drawable.ic_mic : pick == 0 ? R.drawable.ic_wave : 0) : (pick == 2 ? 0 : res);
        icon = show == 0 ? null : getContext().getDrawable(show);
        invalidate();
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        applyLook();
    }

    void setState(int s) {
        if (s == state) return;
        state = s;
        if (s != LISTENING) heard = 0;
        invalidate();
    }

    /** The microphone's loudness for the last moment: the root mean square of the samples, as recorded. */
    void level(float rms) {
        // Speech sits around 0.02 to 0.2; the square root spreads it out, and the room's hum is left below zero.
        heard = Math.max(0, Math.min(1, ((float) Math.sqrt(rms) - 0.06f) * 3f));
    }

    /** A quick swell, when the words go in. */
    void pop() {
        popAt = SystemClock.uptimeMillis();
        invalidate();
    }

    @Override
    protected void onDraw(Canvas c) {
        long now = SystemClock.uptimeMillis();
        float t = now / 1000f;
        float cx = getWidth() / 2f, cy = getHeight() / 2f;

        shown += (heard - shown) * 0.25f;
        heard *= 0.94f; // fades between readings and after the voice stops

        float scale = 1;
        if (state == IDLE) scale = 1 + 0.035f * (float) Math.sin(t * Math.PI * 2 / 3.6);
        if (state == FINISHING) scale = 0.94f + 0.03f * (float) Math.sin(t * Math.PI * 2 * 1.6);
        long sincePop = now - popAt;
        if (sincePop < 360) scale *= 1 + 0.14f * (float) Math.sin(Math.PI * sincePop / 360);
        float r = core * scale;

        if (state == LISTENING) {
            // Two ripples moving out from the disc, stronger when you are louder.
            for (int i = 0; i < 2; i++) {
                float k = ((t / 1.5f) + i * 0.5f) % 1f;
                fill.setStyle(Paint.Style.FILL);
                fill.setColor(base);
                fill.setAlpha((int) ((1 - k) * (70 + 110 * shown)));
                c.drawCircle(cx, cy, r * (1 + k * (0.3f + 0.22f * shown)), fill);
            }
            // The aura: a soft blob whose edge wobbles with the voice.
            blob.reset();
            float a1 = t * 2.4f, a2 = -t * 3.4f, a3 = t * 5.1f;
            for (int i = 0; i <= POINTS; i++) {
                double a = Math.PI * 2 * i / POINTS;
                float w = (float) (0.5 * Math.sin(3 * a + a1) + 0.3 * Math.sin(5 * a + a2) + 0.2 * Math.sin(7 * a + a3));
                float rr = r * (1.08f + 0.03f * w + shown * (0.14f + 0.2f * w));
                float x = cx + rr * (float) Math.cos(a), y = cy + rr * (float) Math.sin(a);
                if (i == 0) blob.moveTo(x, y);
                else blob.lineTo(x, y);
            }
            blob.close();
            fill.setColor(light);
            fill.setAlpha(150);
            c.drawPath(blob, fill);
        } else if (state == IDLE) {
            fill.setStyle(Paint.Style.FILL);
            fill.setColor(base);
            fill.setAlpha(38);
            c.drawCircle(cx, cy, r * 1.16f, fill);
        }

        fill.setStyle(Paint.Style.FILL);
        fill.setColor(state == LISTENING || state == FINISHING ? dark : base);
        c.drawCircle(cx, cy, r, fill);
        if (ring) {
            stroke.setColor(Color.WHITE);
            stroke.setStrokeWidth(core / 14);
            c.drawCircle(cx, cy, r - core / 28, stroke);
        }

        if (state == LOADING) {
            // A bright arc running around the disc while the model loads.
            float rr = r * 1.18f;
            arc.set(cx - rr, cy - rr, cx + rr, cy + rr);
            stroke.setColor(base);
            stroke.setStrokeWidth(core / 9);
            stroke.setStrokeCap(Paint.Cap.ROUND);
            stroke.setAlpha(255);
            c.drawArc(arc, (t * 300) % 360, 100, false, stroke);
            stroke.setStrokeCap(Paint.Cap.BUTT);
        }

        if (icon != null) {
            int iw = icon.getIntrinsicWidth(), ih = icon.getIntrinsicHeight();
            float s = Math.min(1, r * 1.1f / Math.max(iw, ih));
            int w = (int) (iw * s), h = (int) (ih * s);
            icon.setBounds((int) cx - w / 2, (int) cy - h / 2, (int) cx + w / 2, (int) cy + h / 2);
            icon.draw(c);
        }

        if (isShown()) postInvalidateOnAnimation();
    }

    @Override
    protected void onVisibilityChanged(View v, int visibility) {
        super.onVisibilityChanged(v, visibility);
        if (visibility == VISIBLE) invalidate();
    }
}
