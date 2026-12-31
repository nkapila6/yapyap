package io.github.nkapila6.yapyap;

import android.Manifest;
import android.accessibilityservice.AccessibilityService;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.PixelFormat;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.Settings;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The floating bubble: a mic over any keyboard. It shows while a text field has focus. Tap it and talk; a card above it
 * shows the words as they come, and they are typed into the field when you tap again. Hold it to switch language, drag
 * it to move it. Needs Android's Accessibility permission to know which field has focus and to type into it.
 */
public class YapBubble extends AccessibilityService implements Dictation.Listener {
    private final Dictation dictation = new Dictation();
    private final Handler main = new Handler(Looper.getMainLooper());
    private WindowManager wm;
    private WindowManager.LayoutParams lp;
    private LinearLayout panel;
    private LinearLayout card;
    private TextView cardStatus, cardWords;
    private LangChips chips;
    private Orb bubble;
    /** The bubble's sizes (the disc's radius), and their names. */
    static final float[] SIZES = {20, 26, 32};
    static final String[] SIZE_NAMES = {"Small", "Medium", "Large"};
    /** While nobody is using it the bubble is see-through, so it stays out of the way. */
    private static final float RESTING = 0.45f;
    private final Runnable rest = () -> fade(false);
    private FrameLayout holder;
    /** Where the bubble itself sits; the card above it grows upward so the bubble never moves under a thumb. */
    private int bubbleY;
    private boolean shown, picking;
    private long started;
    /** The field this dictation types into, its app (for the history) and whether it is a password (never logged). */
    private AccessibilityNodeInfo target;
    private String app = "";
    private boolean secret;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (!dictation.running() || started == 0) return;
            long s = (SystemClock.elapsedRealtime() - started) / 1000;
            cardStatus.setText(String.format("● listening  %d:%02d   %s", s / 60, s % 60, Models.name(Models.lang(YapBubble.this))));
            main.postDelayed(this, 250);
        }
    };

    /** Whether the bubble is turned on in Android's Accessibility settings. */
    static boolean on(Context c) {
        String all = Settings.Secure.getString(c.getContentResolver(), Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
        if (all == null) return false;
        ComponentName me = new ComponentName(c, YapBubble.class);
        for (String s : all.split(":")) {
            ComponentName cn = ComponentName.unflattenFromString(s);
            if (me.equals(cn)) return true;
        }
        return false;
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    /** The service while it is on, for the quick settings tile. */
    private static volatile YapBubble running;

    @Override
    protected void onServiceConnected() {
        wm = (WindowManager) getSystemService(WINDOW_SERVICE);
        build();
        running = this;
    }

    private void build() {
        panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);

        card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(14), dp(10), dp(14), dp(12));
        GradientDrawable cb = new GradientDrawable();
        cb.setColor(YapKeyboard.BG);
        cb.setCornerRadius(dp(14));
        card.setBackground(cb);
        card.setElevation(dp(6));
        cardStatus = new TextView(this);
        cardStatus.setTextColor(YapKeyboard.CORAL);
        cardStatus.setTypeface(Typeface.DEFAULT_BOLD);
        cardStatus.setTextSize(12);
        card.addView(cardStatus);
        cardWords = new TextView(this);
        cardWords.setTextColor(Color.WHITE);
        cardWords.setTextSize(15);
        cardWords.setMaxLines(4);
        cardWords.setEllipsize(TextUtils.TruncateAt.START);
        cardWords.setPadding(0, dp(4), 0, 0);
        card.addView(cardWords);
        chips = new LangChips(this, code -> {
            picking = false;
            main.postDelayed(rest, 1500);
            card.setVisibility(View.GONE);
        });
        LinearLayout.LayoutParams chp = new LinearLayout.LayoutParams(-2, -2);
        chp.topMargin = dp(8);
        card.addView(chips, chp);
        LinearLayout.LayoutParams cardP = new LinearLayout.LayoutParams(dp(260), -2);
        cardP.bottomMargin = dp(8);
        card.setVisibility(View.GONE);
        panel.addView(card, cardP);

        holder = new FrameLayout(this);
        bubble = new Orb(this, SIZES[0], true); // the white ring makes it stand out over dark and light apps alike
        bubble.setContentDescription("yapyap: tap to dictate, hold to switch language");
        holder.addView(bubble, new FrameLayout.LayoutParams(dp(SIZES[0] * 3.4f), dp(SIZES[0] * 3.4f)));
        bubble.setAlpha(RESTING);
        panel.addView(holder, new LinearLayout.LayoutParams(-2, -2));
        touch(bubble);

        lp = new WindowManager.LayoutParams(WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
        boolean right = Models.prefs(this).getBoolean("bubble_right", true);
        lp.gravity = Gravity.TOP | (right ? Gravity.END : Gravity.START);
        lp.x = dp(2);
        bubbleY = Models.prefs(this).getInt("bubble_y", getResources().getDisplayMetrics().heightPixels / 3);
        lp.y = bubbleY;
        align(right);
        panel.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> place());
    }

    /** Puts the window so the bubble stays at bubbleY whether or not the card above it shows. */
    private void place() {
        int y = Math.max(0, bubbleY - holder.getTop());
        if (y != lp.y) {
            lp.y = y;
            if (shown) wm.updateViewLayout(panel, lp);
        }
    }

    /** The card and the bubble line up on the side of the screen the bubble is on. */
    private void align(boolean right) {
        int g = right ? Gravity.END : Gravity.START;
        ((LinearLayout.LayoutParams) card.getLayoutParams()).gravity = g;
        ((LinearLayout.LayoutParams) ((View) bubble.getParent()).getLayoutParams()).gravity = g;
        panel.requestLayout();
    }

    /** "Hold to talk" in the app: holding the bubble records until it is let go, instead of picking a language. */
    static boolean holdToTalk(android.content.Context c) {
        return Models.prefs(c).getBoolean("bubble_hold", false);
    }

    /** The quick settings tile hides the bubble until it is tapped again. */
    static boolean hidden(android.content.Context c) {
        return Models.prefs(c).getBoolean("bubble_hidden", false);
    }

    /** Tap to dictate, hold to pick a language (or to talk), drag to move (it settles on the nearer side). */
    private void touch(View v) {
        int slop = ViewConfiguration.get(this).getScaledTouchSlop();
        float[] down = new float[2];
        int[] start = new int[2];
        boolean[] dragging = {false}, held = {false}, talking = {false};
        Runnable hold = () -> {
            held[0] = true;
            v.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            if (holdToTalk(this) && !dictation.running()) {
                talking[0] = true;
                toggle();
            } else {
                pickLanguage();
            }
        };
        v.setOnTouchListener((view, e) -> {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    down[0] = e.getRawX();
                    down[1] = e.getRawY();
                    start[0] = lp.x;
                    start[1] = bubbleY;
                    dragging[0] = held[0] = false;
                    fade(true);
                    main.postDelayed(hold, ViewConfiguration.getLongPressTimeout());
                    return true;
                case MotionEvent.ACTION_MOVE:
                    float dx = e.getRawX() - down[0], dy = e.getRawY() - down[1];
                    if (!dragging[0] && Math.hypot(dx, dy) > slop) {
                        dragging[0] = true;
                        main.removeCallbacks(hold);
                    }
                    if (dragging[0]) {
                        boolean right = (lp.gravity & Gravity.END) == Gravity.END;
                        lp.x = Math.max(0, start[0] + (int) (right ? -dx : dx));
                        bubbleY = Math.max(0, start[1] + (int) dy);
                        lp.y = Math.max(0, bubbleY - holder.getTop());
                        if (shown) wm.updateViewLayout(panel, lp);
                    }
                    return true;
                case MotionEvent.ACTION_UP:
                    main.removeCallbacks(hold);
                    if (dragging[0]) {
                        settle(e.getRawX());
                        main.postDelayed(rest, 1500);
                    }
                    else if (talking[0]) {
                        talking[0] = false;
                        if (dictation.running()) toggle();
                    }
                    else if (!held[0]) {
                        view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                        toggle();
                    }
                    return true;
                case MotionEvent.ACTION_CANCEL:
                    main.removeCallbacks(hold);
                    if (talking[0]) {
                        talking[0] = false;
                        if (dictation.running()) toggle();
                    }
                    main.postDelayed(rest, 1500);
                    return true;
                default:
                    return true;
            }
        });
    }

    /** The picked size, colour and icon. */
    private void applyLook() {
        int i = Math.max(0, Math.min(SIZES.length - 1, Models.prefs(this).getInt("bubble_size", 0)));
        bubble.setCore(SIZES[i]);
        FrameLayout.LayoutParams p = (FrameLayout.LayoutParams) bubble.getLayoutParams();
        p.width = p.height = dp(SIZES[i] * 3.4f);
        bubble.setLayoutParams(p);
        bubble.applyLook();
        cardStatus.setTextColor(Orb.COLORS[Orb.colorChoice(this)]);
    }

    /** Solid while touched, talking or picking a language; see-through otherwise. */
    private void fade(boolean awake) {
        main.removeCallbacks(rest);
        float to = awake || dictation.running() || picking ? 1f : RESTING;
        bubble.animate().alpha(to).setDuration(to == 1f ? 120 : 700).start();
    }

    private void settle(float rawX) {
        boolean right = rawX > getResources().getDisplayMetrics().widthPixels / 2f;
        lp.gravity = Gravity.TOP | (right ? Gravity.END : Gravity.START);
        lp.x = dp(2); // the orb's view already leaves room around the disc
        align(right);
        if (shown) wm.updateViewLayout(panel, lp);
        Models.prefs(this).edit().putBoolean("bubble_right", right).putInt("bubble_y", bubbleY).apply();
    }

    private void show(boolean on) {
        if (wm == null || on == shown) return;
        shown = on;
        if (on) {
            applyLook();
            bubble.setAlpha(RESTING);
            wm.addView(panel, lp);
        }
        else {
            picking = false;
            card.setVisibility(View.GONE);
            wm.removeView(panel);
        }
    }

    // ---- which field has focus ----

    @Override
    public void onAccessibilityEvent(AccessibilityEvent e) {
        if (dictation.running()) return; // keep the bubble while talking, even if focus moves
        AccessibilityNodeInfo f = findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
        show(!hidden(this) && f != null && f.isEditable() && !yapyapKeyboardShowing() && !getPackageName().contentEquals(pkg(f)));
    }

    /** The yapyap keyboard has its own mic: no bubble over it. */
    private boolean yapyapKeyboardShowing() {
        String ime = Settings.Secure.getString(getContentResolver(), Settings.Secure.DEFAULT_INPUT_METHOD);
        return ime != null && ime.startsWith(getPackageName() + "/");
    }

    private static CharSequence pkg(AccessibilityNodeInfo n) {
        return n.getPackageName() == null ? "" : n.getPackageName();
    }

    /** The tile changed {@link #hidden}: follow it now rather than at the next focus change. */
    static void refresh() {
        YapBubble b = running;
        if (b != null) b.main.post(() -> {
            if (hidden(b)) {
                if (!b.dictation.running()) b.show(false);
            } else {
                b.onAccessibilityEvent(null);
            }
        });
    }

    @Override
    public void onInterrupt() {
        dictation.cancel();
    }

    @Override
    public boolean onUnbind(Intent intent) {
        running = null;
        dictation.cancel();
        show(false);
        return super.onUnbind(intent);
    }

    // ---- dictation ----

    private void pickLanguage() {
        if (dictation.running()) return;
        if (chips.refresh() < 2) {
            cardStatus.setText("Pick more languages in yapyap to switch here.");
            cardWords.setVisibility(View.GONE);
            chips.setVisibility(View.GONE);
        } else {
            cardStatus.setText("Dictate in");
            cardWords.setVisibility(View.GONE);
            chips.setVisibility(View.VISIBLE);
        }
        picking = !picking;
        card.setVisibility(picking ? View.VISIBLE : View.GONE);
        fade(picking);
        if (!picking) main.postDelayed(rest, 1500);
    }

    private void toggle() {
        if (dictation.running()) {
            dictation.stop();
            cardStatus.setText("● finishing…");
            bubble.setIcon(R.drawable.ic_mic);
            bubble.setState(Orb.FINISHING);
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED
                || !Models.ready(this, Models.lang(this))) {
            Intent i = new Intent(this, SetupActivity.class);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(i);
            return;
        }
        target = findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
        if (target == null || !target.isEditable()) return;
        secret = target.isPassword();
        app = appName(pkg(target).toString());
        picking = false;
        chips.setVisibility(View.GONE);
        cardWords.setVisibility(View.VISIBLE);
        cardWords.setText("");
        cardStatus.setText("● starting…");
        card.setVisibility(View.VISIBLE);
        dictation.start(this, this);
    }

    @Override
    public void loading() {
        cardStatus.setText("● loading " + Models.name(Models.lang(this)) + "…");
        bubble.setState(Orb.LOADING);
    }

    @Override
    public void words(String text) {
        if (started == 0) {
            started = SystemClock.elapsedRealtime();
            bubble.setIcon(R.drawable.ic_stop);
            bubble.setState(Orb.LISTENING);
            bubble.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
            main.post(tick);
        }
        cardWords.setText(text.isEmpty() ? "…" : text);
    }

    @Override
    public void done(String text) {
        idle();
        if (text.isEmpty()) {
            flash("heard nothing");
            return;
        }
        if (insert(text)) {
            bubble.pop();
            bubble.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        } else {
            flash("Could not type here; copied, paste it with a long press.");
        }
        if (!secret) History.add(this, Models.lang(this), app, text);
        Stats.count(this, text, app, Models.lang(this));
    }

    @Override
    public void level(float rms) {
        bubble.level(rms);
    }

    @Override
    public void failed(String why) {
        idle();
        flash(why);
    }

    private void idle() {
        started = 0;
        main.removeCallbacks(tick);
        bubble.setIcon(R.drawable.ic_mic);
        bubble.setState(Orb.IDLE);
        card.setVisibility(View.GONE);
        main.postDelayed(rest, 1500);
    }

    /** A short note in the card, then it goes away. */
    private void flash(String s) {
        cardStatus.setText(s);
        cardWords.setVisibility(View.GONE);
        chips.setVisibility(View.GONE);
        card.setVisibility(View.VISIBLE);
        main.postDelayed(() -> {
            if (!dictation.running() && !picking) card.setVisibility(View.GONE);
        }, 2500);
    }

    /**
     * Types the words in at the field's cursor (replacing a selection), with a space before them when needed, and puts the
     * cursor after them. If the app does not let its text be set, the words go on the clipboard and are pasted instead.
     */
    /**
     * Some apps, WhatsApp among them, report an empty field's placeholder ("Message") as its text without marking it a
     * hint. When the text is exactly the hint or the field's label, the field is empty.
     */
    static boolean isPlaceholder(AccessibilityNodeInfo n) {
        CharSequence text = n.getText();
        if (text == null || text.length() == 0) return false;
        String t = text.toString().trim();
        return same(t, n.getHintText()) || same(t, n.getContentDescription());
    }

    private static boolean same(String t, CharSequence other) {
        return other != null && t.equalsIgnoreCase(other.toString().trim());
    }

    private boolean insert(String words) {
        AccessibilityNodeInfo n = target;
        if (n == null) return false;
        n.refresh();
        CharSequence cur = n.isShowingHintText() || isPlaceholder(n) || n.getText() == null ? "" : n.getText();
        int a = n.getTextSelectionStart(), b = n.getTextSelectionEnd();
        if (a < 0 || a > cur.length()) a = b = cur.length();
        if (b < a || b > cur.length()) b = a;
        String before = cur.subSequence(0, a).toString(), after = cur.subSequence(b, cur.length()).toString();
        String add = (!before.isEmpty() && !Character.isWhitespace(before.charAt(before.length() - 1)) ? " " : "") + words;
        Bundle set = new Bundle();
        set.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, before + add + after);
        if (n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, set)) {
            Bundle sel = new Bundle();
            int at = before.length() + add.length();
            sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, at);
            sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, at);
            n.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, sel);
            return true;
        }
        ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        cm.setPrimaryClip(ClipData.newPlainText("yapyap", add));
        return n.performAction(AccessibilityNodeInfo.ACTION_PASTE);
    }

    private String appName(String pkg) {
        try {
            PackageManager pm = getPackageManager();
            return pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            return pkg;
        }
    }
}
