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

    /** How the orb moves while it listens. */
    static final String[] STYLE_NAMES = {"Aura", "Bars", "Rings", "Orbit", "Calm"};
    static final int AURA = 0, BARS = 1, RINGS = 2, ORBIT = 3, CALM = 4;

    static int styleChoice(Context c) {
        return Math.max(0, Math.min(STYLE_NAMES.length - 1, Models.prefs(c).getInt("orb_style", 0)));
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
    private float heard, shown, speed;
    /** How far into listening the orb is drawn, 0 to 1: states blend over a moment instead of switching. */
    private float listen;
    /** The orbiting dots' angle, run faster while you talk. */
    private float spin;
    private long popAt, lastFrame;
    private int style;
    /** Set for a preview: the style to show whatever is picked, and a made-up voice so it moves. */
    private int forcedStyle = -1;
    private boolean demo;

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
        style = forcedStyle >= 0 ? forcedStyle : styleChoice(getContext());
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

    /** For previews: always this style, listening to a made-up voice. */
    void preview(int style) {
        forcedStyle = style;
        demo = true;
        state = LISTENING;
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

        float dt = lastFrame == 0 ? 0.016f : Math.min(0.05f, (now - lastFrame) / 1000f);
        lastFrame = now;
        if (demo) {
            // Talking in bursts with short pauses, like a person does.
            float talk = (float) Math.sin(t * 0.9) > -0.35f ? 1f : 0f;
            float v = 0.45f + 0.3f * (float) (Math.sin(t * 5.3) * Math.sin(t * 1.7)) + 0.18f * (float) Math.sin(t * 11.0);
            heard = Math.max(heard, talk * Math.max(0, Math.min(1, v)));
        }
        // A spring toward the voice: it rises fast, overshoots a touch and settles, like something real.
        speed += (heard - shown) * 0.2f;
        speed *= 0.7f;
        shown = Math.max(0, Math.min(1.15f, shown + speed));
        heard *= 0.94f; // fades between readings and after the voice stops
        listen += ((state == LISTENING ? 1f : 0f) - listen) * Math.min(1f, dt * 9f);
        spin += dt * (0.5f + listen * (0.6f + 1.8f * shown));

        float scale = 1;
        if (state == IDLE) scale = 1 + 0.035f * (float) Math.sin(t * Math.PI * 2 / 3.6);
        if (state == FINISHING) scale = 0.94f + 0.03f * (float) Math.sin(t * Math.PI * 2 * 1.6);
        long sincePop = now - popAt;
        if (sincePop < 420) {
            // Swell and settle with a small bounce.
            float k = sincePop / 420f;
            scale *= 1 + 0.16f * (float) (Math.sin(Math.PI * k) * (1 - k * 0.5));
        }
        float r = core * scale * (1 + 0.06f * shown * listen);
        float idle = (1 - listen) * (state == LOADING ? 0 : 1);
        fill.setStyle(Paint.Style.FILL);
        switch (style) {
            case BARS: bars(c, cx, cy, r, t, idle); break;
            case RINGS: rings(c, cx, cy, r, t, idle); break;
            case ORBIT: orbit(c, cx, cy, r, t, idle); break;
            case CALM: calm(c, cx, cy, r, t, idle); break;
            default: aura(c, cx, cy, r, t, idle); break;
        }

        fill.setStyle(Paint.Style.FILL);
        fill.setColor(state == FINISHING ? dark : mix(base, dark, listen));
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

    /**
     * Two ripples moving out, and two thin layers of glow that breathe with the voice and turn slowly in opposite
     * directions. Their wobble is gentle and even all round, so the orb looks alive, never lopsided.
     */
    private void aura(Canvas c, float cx, float cy, float r, float t, float idle) {
        if (listen > 0.01f) {
            float v = Math.min(1, shown);
            for (int i = 0; i < 2; i++) {
                float k = ((t / 1.6f) + i * 0.5f) % 1f;
                fill.setColor(base);
                fill.setAlpha((int) (listen * (1 - k) * (1 - k) * (60 + 90 * v)));
                c.drawCircle(cx, cy, r * (1.04f + k * (0.28f + 0.2f * v)), fill);
            }
            for (int layer = 1; layer >= 0; layer--) { // the wider layer goes behind
                blob.reset();
                float dir = layer == 0 ? 1 : -1, ph = t * (layer == 0 ? 1.3f : 1.7f) * dir;
                float grow = 1.06f + layer * 0.06f + v * (0.1f + layer * 0.07f);
                float amp = 0.012f + v * 0.035f;
                for (int i = 0; i <= POINTS; i++) {
                    double a = Math.PI * 2 * i / POINTS;
                    float w = (float) (0.6 * Math.sin(3 * a + ph) + 0.4 * Math.sin(5 * a - ph * 1.4));
                    float rr = r * (grow + amp * w);
                    float x = cx + rr * (float) Math.cos(a), y = cy + rr * (float) Math.sin(a);
                    if (i == 0) blob.moveTo(x, y);
                    else blob.lineTo(x, y);
                }
                blob.close();
                fill.setColor(layer == 0 ? light : base);
                fill.setAlpha((int) (listen * (layer == 0 ? 130 : 70)));
                c.drawPath(blob, fill);
            }
        }
        halo(c, cx, cy, r, idle);
    }

    /** Sound bars all round the disc, like the logo: a slow ripple while idle, jumping with the voice. */
    private void bars(Canvas c, float cx, float cy, float r, float t, float idle) {
        int n = 44;
        stroke.setColor(base);
        stroke.setStrokeCap(Paint.Cap.ROUND);
        stroke.setStrokeWidth(Math.max(2f, core * 0.075f));
        float from = r * 1.16f;
        for (int i = 0; i < n; i++) {
            double a = Math.PI * 2 * i / n + t * 0.12;
            float noise = (float) (0.5 + 0.5 * Math.sin(t * 7.3 + i * 1.71) * Math.sin(t * 3.1 + i * 0.63));
            float rest = 0.07f + 0.05f * (float) (0.5 + 0.5 * Math.sin(a * 3 - t * 2.2));
            float len = core * (rest * (1 - listen) + listen * (0.05f + shown * (0.08f + 0.26f * noise)));
            float x0 = cx + from * (float) Math.cos(a), y0 = cy + from * (float) Math.sin(a);
            float x1 = cx + (from + len) * (float) Math.cos(a), y1 = cy + (from + len) * (float) Math.sin(a);
            stroke.setAlpha((int) (120 + 120 * listen));
            c.drawLine(x0, y0, x1, y1, stroke);
        }
        stroke.setStrokeCap(Paint.Cap.BUTT);
        stroke.setAlpha(255);
    }

    /** Three thin rings that wave like a sound wave bent into a circle. */
    private void rings(Canvas c, float cx, float cy, float r, float t, float idle) {
        stroke.setColor(base);
        stroke.setStrokeWidth(Math.max(1.5f, core * 0.05f));
        for (int k = 0; k < 3; k++) {
            int m = 4 + k * 2;
            float dir = k % 2 == 0 ? 1 : -1;
            float breathe = 0.02f * (float) Math.sin(t * 1.8 + k);
            float amp = core * (0.012f + listen * shown * (0.11f - k * 0.025f));
            float base0 = r * (1.12f + k * 0.1f + breathe * idle + listen * shown * 0.05f * k);
            blob.reset();
            for (int i = 0; i <= POINTS; i++) {
                double a = Math.PI * 2 * i / POINTS;
                float w = (float) (Math.sin(m * a + dir * t * (2.2 + k)) * 0.7 + Math.sin((m + 3) * a - dir * t * 3.7) * 0.3);
                float rr = base0 + amp * w;
                float x = cx + rr * (float) Math.cos(a), y = cy + rr * (float) Math.sin(a);
                if (i == 0) blob.moveTo(x, y);
                else blob.lineTo(x, y);
            }
            blob.close();
            stroke.setAlpha((int) ((190 - k * 55) * (0.45f + 0.55f * listen)));
            c.drawPath(blob, stroke);
        }
        stroke.setAlpha(255);
    }

    /** Small dots circling the disc; talking throws them wider and spins them faster. */
    private void orbit(Canvas c, float cx, float cy, float r, float t, float idle) {
        int n = 16;
        fill.setColor(base);
        for (int i = 0; i < n; i++) {
            float lane = ((i * 37) % 10) / 10f;
            float speed = 0.6f + 0.5f * ((i * 7) % 4) / 3f;
            double a = spin * speed * (i % 2 == 0 ? 1 : 0.8) + i * 2.399; // the golden angle spreads them out
            float rr = r * (1.2f + 0.12f * lane + listen * shown * (0.08f + 0.14f * (float) (0.5 + 0.5 * Math.sin(t * 3 + i))));
            float size = core * (0.035f + 0.035f * ((i * 13) % 5) / 4f) * (1 + listen * shown * 0.8f);
            fill.setAlpha((int) (110 + 120 * listen - 50 * lane));
            c.drawCircle(cx + rr * (float) Math.cos(a), cy + rr * (float) Math.sin(a), size, fill);
        }
        halo(c, cx, cy, r, idle * 0.6f);
    }

    /** Just a glow that swells with the voice: the quiet choice. */
    private void calm(Canvas c, float cx, float cy, float r, float t, float idle) {
        float v = listen * Math.min(1, shown);
        fill.setColor(light);
        fill.setAlpha((int) (30 + 40 * listen));
        c.drawCircle(cx, cy, r * (1.3f + 0.45f * v), fill);
        fill.setColor(base);
        fill.setAlpha((int) (40 + 50 * listen));
        c.drawCircle(cx, cy, r * (1.14f + 0.22f * v), fill);
    }

    /** The faint ring that breathes with the disc while idle. */
    private void halo(Canvas c, float cx, float cy, float r, float idle) {
        if (idle <= 0.01f) return;
        fill.setColor(base);
        fill.setAlpha((int) (38 * idle));
        c.drawCircle(cx, cy, r * 1.16f, fill);
    }

    @Override
    protected void onVisibilityChanged(View v, int visibility) {
        super.onVisibilityChanged(v, visibility);
        if (visibility == VISIBLE) invalidate();
    }
}
