package io.github.nkapila6.yapyap;

import android.Manifest;
import android.animation.ValueAnimator;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.StateListDrawable;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.text.Editable;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.text.format.DateFormat;
import android.text.format.DateUtils;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.animation.DecelerateInterpolator;
import android.view.animation.OvershootInterpolator;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;
import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.List;

/**
 * The yapyap app. The first time, a short setup: languages, the microphone, the language packs, then the keyboard or
 * the bubble. After that, three tabs: Home (anything that needs fixing, stats, a field to try it), History, Settings.
 * Plain Android views, drawn here, with no libraries.
 */
public class SetupActivity extends Activity {
    private static final int MIC = 1;
    private static final int HOME = 0, STATS = 1, HISTORY = 2, SETTINGS = 3;
    private static final int WELCOME = 0, LANGUAGES = 1, MICROPHONE = 2, PACKS = 3, HOW = 4, DONE = 5;
    /** Motion: quick, and slowing to a stop, so things settle rather than snap. */
    private static final DecelerateInterpolator SETTLE = new DecelerateInterpolator(2.2f);

    private static final int[] ACCENTS = {R.style.Accent0, R.style.Accent1, R.style.Accent2, R.style.Accent3,
            R.style.Accent4, R.style.Accent5};

    private boolean dark;
    private int bg, surface, field, line, ink, soft, faint, okInk, danger, selected;

    private LinearLayout root;
    private View nav;
    private int tab, step;
    /** What the screen last showed, so coming back to it redraws only when something changed. */
    private String shownState = "", shownScreen = "";
    /** The step or tab shown last, to slide the next one in from the side it comes from. */
    private int shownIndex = -1;
    /** Count the stats up only the first time Home shows. */
    private boolean counted;
    private boolean downloading;
    private int downloadPct;
    /** The views a download updates as it goes. */
    private TextView downloadLabel;
    private ProgressBar downloadBar;
    private Orb preview;

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    // ---- lifecycle ----

    @Override
    protected void onCreate(Bundle saved) {
        dark = Models.prefs(this).getBoolean("dark", true);
        setTheme(dark ? R.style.Yap : R.style.Yap_Light);
        getTheme().applyStyle(ACCENTS[Orb.colorChoice(this)], true);
        palette();
        super.onCreate(saved);
        tab = Models.prefs(this).getInt("tab", HOME);
        // Coming back from a theme change: keep the place, and skip the entrance.
        counted = saved != null || getIntent().getBooleanExtra("quiet", false);
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(bg);
        // Android 15 draws apps under the status and gesture bars: keep the content clear of them. With a keyboard
        // up, the bottom bar would sit on top of it: hide it until the keyboard goes.
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(0, insets.getSystemWindowInsetTop(), 0, insets.getSystemWindowInsetBottom());
            boolean typing = Build.VERSION.SDK_INT >= 30 && insets.isVisible(WindowInsets.Type.ime());
            if (nav != null) nav.setVisibility(typing ? View.GONE : View.VISIBLE);
            return insets;
        });
        setContentView(root);
    }

    @Override
    protected void onResume() {
        super.onResume();
        render(false);
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) render(false); // back from the keyboard picker or a settings page
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] perms, int[] results) {
        if (onboarding() && step == MICROPHONE && micAllowed()) step = PACKS;
        render(true);
    }

    @Override
    public void onBackPressed() {
        if (onboarding() && step > WELCOME) {
            go(step - 1);
        } else if (!onboarding() && tab != HOME) {
            openTab(HOME);
        } else {
            super.onBackPressed();
        }
    }

    private void palette() {
        if (dark) {
            bg = 0xFF0E0E11; surface = 0xFF18181D; field = 0xFF222228; line = 0xFF2A2A31; selected = 0xFF34343D;
            ink = 0xFFF2F2F5; soft = 0xFFB3B3BC; faint = 0xFF7D7D87; okInk = 0xFF7FD493; danger = 0xFFFF8A80;
        } else {
            bg = 0xFFF5F5F7; surface = Color.WHITE; field = 0xFFEFEFF2; line = 0xFFE3E3E8; selected = Color.WHITE;
            ink = 0xFF141418; soft = 0xFF55555E; faint = 0xFF8D8D96; okInk = 0xFF1E7B34; danger = 0xFFC4321F;
        }
    }

    private int accent() {
        return Orb.COLORS[Orb.colorChoice(this)];
    }

    /** The accent, see-through: for washes behind accent-coloured things. */
    private int tint(int alpha) {
        return (accent() & 0x00FFFFFF) | (alpha << 24);
    }

    // ---- state ----

    private boolean onboarding() {
        return !Models.prefs(this).getBoolean("onboarded", false);
    }

    private boolean micAllowed() {
        return checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
    }

    private boolean keyboardOn() {
        for (InputMethodInfo i : imm().getEnabledInputMethodList()) {
            if (i.getPackageName().equals(getPackageName())) return true;
        }
        return false;
    }

    private InputMethodManager imm() {
        return (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
    }

    private String screen() {
        return onboarding() ? "setup" + step : "tab" + tab;
    }

    private String state() {
        return screen() + "/" + micAllowed() + "/" + keyboardOn() + "/" + YapBubble.on(this) + "/"
                + Models.allReady(this) + "/" + Models.langs(this) + "/" + Orb.colorChoice(this) + "/"
                + Stats.dictations(this);
    }

    /**
     * Draws the screen again, unless {@code force} is false and nothing it shows has changed. A new screen slides in;
     * the same screen redrawn (a setting changed) keeps its place and does not move.
     */
    private void render(boolean force) {
        String now = state();
        if (!force && now.equals(shownState)) return;
        shownState = now;
        String which = screen();
        boolean moved = !which.equals(shownScreen);
        int scrollY = 0;
        if (!moved) {
            ScrollView old = findScroll(root);
            if (old != null) scrollY = old.getScrollY();
        }
        int index = onboarding() ? step : tab;
        int from = shownIndex;
        shownScreen = which;
        shownIndex = index;

        root.removeAllViews();
        nav = null;
        downloadLabel = null;
        downloadBar = null;
        preview = null;
        View body;
        if (onboarding()) {
            body = setupScreen();
            root.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));
        } else {
            body = tab == HOME ? homeTab() : tab == STATS ? statsTab() : tab == HISTORY ? historyTab() : settingsTab();
            root.addView(body, new LinearLayout.LayoutParams(-1, 0, 1));
            nav = navBar(moved && from >= 0);
            root.addView(nav, new LinearLayout.LayoutParams(-1, -2));
        }
        if (moved && from >= 0) {
            // In from the side it comes from, a short way, fading up: reads as moving, without a whoosh.
            int dir = index >= from ? 1 : -1;
            View content = onboarding() ? ((LinearLayout) body).getChildAt(1) : body;
            content.setAlpha(0f);
            content.setTranslationX(dp(onboarding() ? 28 : 12) * dir);
            content.animate().alpha(1f).translationX(0).setDuration(280).setInterpolator(SETTLE).start();
        } else if (moved && getIntent().getIntExtra("scroll", 0) > 0) {
            // Back from a theme change: stay where the person was, with no entrance.
            final int y = getIntent().getIntExtra("scroll", 0);
            getIntent().removeExtra("scroll");
            ScrollView s = findScroll(body);
            if (s != null) s.post(() -> s.scrollTo(0, y));
        } else if (moved) {
            body.setAlpha(0f);
            body.setTranslationY(dp(10));
            body.animate().alpha(1f).translationY(0).setDuration(360).setInterpolator(SETTLE).start();
        } else if (scrollY > 0) {
            final int y = scrollY;
            ScrollView s = findScroll(body);
            if (s != null) s.post(() -> s.scrollTo(0, y));
        }
    }

    private static ScrollView findScroll(View v) {
        if (v instanceof ScrollView) return (ScrollView) v;
        if (v instanceof android.view.ViewGroup) {
            android.view.ViewGroup g = (android.view.ViewGroup) v;
            for (int i = 0; i < g.getChildCount(); i++) {
                ScrollView s = findScroll(g.getChildAt(i));
                if (s != null) return s;
            }
        }
        return null;
    }

    private void openTab(int t) {
        tab = t;
        Models.prefs(this).edit().putInt("tab", t).apply();
        render(true);
    }

    // ---- first-run setup ----

    private View setupScreen() {
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(dp(24), dp(16), dp(24), dp(20));

        // Progress: one segment per step after the welcome; the current one fills in.
        LinearLayout dots = new LinearLayout(this);
        dots.setGravity(Gravity.CENTER_VERTICAL);
        for (int i = LANGUAGES; i <= DONE; i++) {
            FrameLayout seg = new FrameLayout(this);
            seg.setBackground(round(line, dp(2)));
            View fill = new View(this);
            fill.setBackground(round(accent(), dp(2)));
            fill.setPivotX(0);
            seg.addView(fill, new FrameLayout.LayoutParams(-1, -1));
            if (i > step) fill.setScaleX(0f);
            else if (i == step && step > shownIndex) {
                fill.setScaleX(0f);
                fill.animate().scaleX(1f).setStartDelay(120).setDuration(420).setInterpolator(SETTLE).start();
            }
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, dp(4), 1);
            p.rightMargin = i < DONE ? dp(6) : 0;
            dots.addView(seg, p);
        }
        dots.setVisibility(step == WELCOME ? View.INVISIBLE : View.VISIBLE);
        page.addView(dots, new LinearLayout.LayoutParams(-1, dp(24)));

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setVerticalScrollBarEnabled(false);
        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setGravity(step == WELCOME || step == DONE ? Gravity.CENTER : Gravity.TOP);
        body.setPadding(0, dp(24), 0, dp(16));
        scroll.addView(body);
        page.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));

        TextView next;
        switch (step) {
            case WELCOME:
                body.addView(bigOrb(60));
                body.addView(centered(title("you yap, it types", 32)));
                body.addView(centered(para("Dictation that runs on your phone. Your voice is turned into words right "
                        + "here and never leaves it.")));
                next = primary("Get started", v -> go(LANGUAGES));
                break;
            case LANGUAGES:
                body.addView(title("Which languages do you speak?", 28));
                body.addView(para("Pick all of them. While you dictate, one tap switches between them."));
                body.addView(space(24));
                LinearLayout chosen = new LinearLayout(this);
                chosen.setOrientation(LinearLayout.VERTICAL);
                for (String code : Models.langs(this)) chosen.addView(checkRow(Models.name(code), true));
                body.addView(card(chosen));
                body.addView(space(12));
                body.addView(secondary("Add or change languages", v -> pickLangs()));
                next = primary("Continue", v -> go(micAllowed() ? PACKS : MICROPHONE));
                break;
            case MICROPHONE:
                body.addView(bigOrb(44));
                body.addView(title("yapyap listens only when you tap", 28));
                body.addView(para("It needs the microphone to hear you while you dictate. The sound is turned into "
                        + "words on this phone; it is never saved or sent anywhere."));
                next = primary(micAllowed() ? "Continue" : "Allow the microphone", v -> {
                    if (micAllowed()) go(PACKS);
                    else requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MIC);
                });
                break;
            case PACKS:
                body.addView(title("Download your languages", 28));
                body.addView(para("Each language needs its speech model, once. After that yapyap works with no "
                        + "internet at all."));
                body.addView(space(24));
                LinearLayout packs = new LinearLayout(this);
                packs.setOrientation(LinearLayout.VERTICAL);
                for (String code : Models.langs(this)) packs.addView(checkRow(Models.name(code), Models.ready(this, code)));
                body.addView(card(packs));
                body.addView(space(16));
                downloadBar = bar();
                body.addView(downloadBar);
                next = primary(Models.allReady(this) ? "Continue" : downloadText(), v -> {
                    if (Models.allReady(this)) go(HOW);
                    else download();
                });
                downloadLabel = next;
                progress();
                break;
            case HOW:
                body.addView(title("How do you want to dictate?", 28));
                body.addView(para("Use either or both. You can change this later in Settings."));
                body.addView(space(24));
                body.addView(option(R.drawable.ic_kb_switch, "The yapyap keyboard", "A keyboard built around the orb, "
                        + "with letters, numbers and emoji for quick fixes.", keyboardOn(),
                        v -> startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))));
                body.addView(space(12));
                body.addView(option(R.drawable.ic_wave, "The floating bubble", "A small orb over the keyboard you "
                        + "already use. Android will warn that it can see the screen: yapyap uses that only to find "
                        + "the field you are in and type into it.", YapBubble.on(this),
                        v -> startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))));
                next = primary(keyboardOn() || YapBubble.on(this) ? "Continue" : "Skip for now", v -> go(DONE));
                break;
            default:
                Orb o = bigOrb(60);
                body.addView(o);
                o.postDelayed(o::pop, 380);
                body.addView(centered(title("You're all set", 32)));
                body.addView(centered(para(keyboardOn() || YapBubble.on(this)
                        ? "yapyap now works in every app. Tap a text field, tap the orb, and talk."
                        : "Turn on the keyboard or the bubble in Settings whenever you are ready.")));
                next = primary("Start using yapyap", v -> {
                    Models.prefs(this).edit().putBoolean("onboarded", true).apply();
                    tab = HOME;
                    shownIndex = -1; // Home comes up from below, not from the side
                    render(true);
                });
                break;
        }
        page.addView(next);
        return page;
    }

    private void go(int s) {
        step = s;
        render(true);
    }

    private String downloadText() {
        if (downloading) return "Downloading…  " + downloadPct + "%";
        long mb = Math.max(1, Models.missingAll(this) / 1_000_000);
        return "Download " + mb + " MB";
    }

    /** A choice in the setup: what it is, and whether it is on yet. */
    private View option(int icon, String name, String what, boolean on, View.OnClickListener turnOn) {
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        LinearLayout head = new LinearLayout(this);
        head.setGravity(Gravity.CENTER_VERTICAL);
        ImageView i = new ImageView(this);
        i.setImageResource(icon);
        i.setImageTintList(ColorStateList.valueOf(accent()));
        i.setScaleType(ImageView.ScaleType.CENTER);
        i.setBackground(round(tint(0x2E), dp(12)));
        head.addView(i, new LinearLayout.LayoutParams(dp(40), dp(40)));
        TextView n = label(name, 17, ink, true);
        n.setPadding(dp(12), 0, 0, 0);
        head.addView(n, new LinearLayout.LayoutParams(0, -2, 1));
        if (on) {
            ImageView ok = new ImageView(this);
            ok.setImageResource(R.drawable.ic_check);
            ok.setImageTintList(ColorStateList.valueOf(okInk));
            head.addView(ok, new LinearLayout.LayoutParams(dp(24), dp(24)));
        }
        c.addView(head);
        TextView t = label(what, 14, soft, false);
        t.setPadding(0, dp(12), 0, on ? 0 : dp(14));
        c.addView(t);
        if (!on) c.addView(secondary("Turn on", turnOn));
        return card(c);
    }

    // ---- Home ----

    private View homeTab() {
        LinearLayout col = column();
        col.addView(header("yapyap", greeting()));

        // Anything that stops dictation from working comes first.
        if (!micAllowed()) {
            col.addView(alert("The microphone is off", "yapyap cannot hear you until it is allowed.", "Allow",
                    v -> requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MIC), false));
        }
        if (!Models.allReady(this)) {
            col.addView(alert("Some languages are not downloaded", missingNames() + " cannot be used yet.",
                    downloadText(), v -> download(), true));
        }
        if (!keyboardOn() && !YapBubble.on(this)) {
            col.addView(alert("Nothing to dictate with yet", "Turn on the yapyap keyboard or the floating bubble.",
                    "Open Settings", v -> openTab(SETTINGS), false));
        }

        // Stats. Typing on a phone runs about 40 words a minute, speaking about 150.
        long words = Stats.words(this), times = Stats.dictations(this);
        long saved = Math.round(words * (1 / 40.0 - 1 / 150.0));
        LinearLayout stats = new LinearLayout(this);
        stats.addView(stat(words, "", "words"), new LinearLayout.LayoutParams(0, -2, 1));
        stats.addView(divide(), new LinearLayout.LayoutParams(dp(1), dp(36)));
        stats.addView(stat(times, "", "dictations"), new LinearLayout.LayoutParams(0, -2, 1));
        stats.addView(divide(), new LinearLayout.LayoutParams(dp(1), dp(36)));
        stats.addView(stat(saved, " min", "saved"), new LinearLayout.LayoutParams(0, -2, 1));
        stats.setGravity(Gravity.CENTER_VERTICAL);
        View statsCard = card(stats);
        statsCard.setOnClickListener(v -> openTab(STATS));
        press(statsCard);
        col.addView(statsCard);
        counted = true;
        col.addView(space(12));

        // A field to try it.
        LinearLayout tryIt = new LinearLayout(this);
        tryIt.setOrientation(LinearLayout.VERTICAL);
        tryIt.addView(label("Try it", 17, ink, true));
        TextView how = label(keyboardOn() || YapBubble.on(this)
                ? "Tap below, then tap the orb and say something." : "Turn on the keyboard or the bubble first.",
                14, soft, false);
        how.setPadding(0, dp(4), 0, dp(12));
        tryIt.addView(how);
        EditText e = input("Say something…");
        e.setMinLines(3);
        e.setGravity(Gravity.TOP);
        tryIt.addView(e);
        col.addView(card(tryIt));
        col.addView(space(12));

        LinearLayout tips = new LinearLayout(this);
        tips.setOrientation(LinearLayout.VERTICAL);
        tips.addView(label("Good to know", 17, ink, true));
        tips.addView(tip("Hold the orb to talk and let go to finish, or tap it to start and stop."));
        tips.addView(tip("Say \u201Cnew line\u201D, \u201Ccomma\u201D or \u201Cscratch that\u201D as you talk."));
        tips.addView(tip("Tap a language above the orb, or hold the bubble, to switch language."));
        tips.addView(tip("Leave the field while talking and nothing is typed anywhere else."));
        tips.addView(tip("Everything runs on this phone, even with no internet."));
        col.addView(card(tips));
        return scrolled(col);
    }

    private String greeting() {
        int h = Calendar.getInstance().get(Calendar.HOUR_OF_DAY);
        return h < 5 ? "Up late" : h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
    }

    private String missingNames() {
        StringBuilder need = new StringBuilder();
        for (String code : Models.langs(this)) {
            if (!Models.ready(this, code)) need.append(need.length() == 0 ? "" : ", ").append(Models.name(code));
        }
        return need.toString();
    }

    /** A number with what it counts; the first time Home shows, it counts up to it. */
    private View stat(long number, String unit, String what) {
        LinearLayout s = new LinearLayout(this);
        s.setOrientation(LinearLayout.VERTICAL);
        s.setGravity(Gravity.CENTER);
        NumberFormat f = NumberFormat.getIntegerInstance();
        TextView n = label(f.format(number) + unit, 24, ink, true);
        n.setGravity(Gravity.CENTER);
        n.setFontFeatureSettings("tnum"); // digits keep their width while counting
        s.addView(n);
        if (!counted && number > 0) {
            ValueAnimator a = ValueAnimator.ofFloat(0, number);
            a.setDuration(900);
            a.setStartDelay(150);
            a.setInterpolator(SETTLE);
            a.addUpdateListener(x -> n.setText(f.format(Math.round((float) x.getAnimatedValue())) + unit));
            n.setText(f.format(0) + unit);
            a.start();
        }
        TextView w = label(what, 13, faint, false);
        w.setGravity(Gravity.CENTER);
        s.addView(w);
        return s;
    }

    private View divide() {
        View d = new View(this);
        d.setBackgroundColor(line);
        return d;
    }

    private View tip(String s) {
        LinearLayout r = new LinearLayout(this);
        r.setPadding(0, dp(10), 0, 0);
        View dot = new View(this);
        GradientDrawable g = new GradientDrawable();
        g.setShape(GradientDrawable.OVAL);
        g.setColor(accent());
        dot.setBackground(g);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(6), dp(6));
        p.topMargin = dp(8);
        p.rightMargin = dp(12);
        r.addView(dot, p);
        r.addView(label(s, 14, soft, false), new LinearLayout.LayoutParams(0, -2, 1));
        return r;
    }

    private View alert(String what, String why, String action, View.OnClickListener click, boolean isDownload) {
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        c.addView(label(what, 16, ink, true));
        TextView t = label(why, 14, soft, false);
        t.setPadding(0, dp(4), 0, dp(14));
        c.addView(t);
        TextView b = primary(action, click);
        if (isDownload) {
            downloadLabel = b;
            downloadBar = bar();
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, dp(4));
            p.bottomMargin = dp(12);
            c.addView(downloadBar, p);
        }
        c.addView(b);
        if (isDownload) progress();
        FrameLayout card = new FrameLayout(this);
        GradientDrawable g = round(surface, dp(16));
        g.setStroke(dp(1), tint(0x99));
        card.setBackground(g);
        card.setPadding(dp(16), dp(16), dp(16), dp(16));
        card.addView(c);
        LinearLayout wrap = new LinearLayout(this);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.addView(card);
        wrap.addView(space(12));
        return wrap;
    }

    // ---- Stats ----

    private View statsTab() {
        LinearLayout col = column();
        col.addView(header("Stats", "Your voice, in numbers"));
        long words = Stats.words(this), times = Stats.dictations(this);
        if (times == 0) {
            col.addView(emptyState(R.drawable.ic_stats, "No numbers yet",
                    "Dictate something and your words, streak and favourite apps show up here. Only counts are kept, "
                            + "never what you said."));
            return scrolled(col);
        }
        boolean first = !statsShown;
        statsShown = true;

        // The streak, with this week as dots: the bit that brings people back.
        int streak = Stats.streak(this);
        long[] week = Stats.lastDays(this, 7);
        LinearLayout hero = new LinearLayout(this);
        hero.setOrientation(LinearLayout.VERTICAL);
        TextView big = title(streak == 1 ? "1 day in a row" : streak + " days in a row", 26);
        big.setTextColor(streak > 0 ? accent() : ink);
        hero.addView(big);
        TextView sub = label(streak > 1 ? "Keep it going: dictate something today." : streak == 1
                ? "A start. Come back tomorrow to make it two." : "Dictate something today to start a streak.",
                14, soft, false);
        sub.setPadding(0, dp(4), 0, dp(16));
        hero.addView(sub);
        LinearLayout dots = new LinearLayout(this);
        String[] dayLetters = new String[7];
        Calendar d = Calendar.getInstance();
        d.add(Calendar.DAY_OF_YEAR, -6);
        for (int i = 0; i < 7; i++) {
            dayLetters[i] = d.getDisplayName(Calendar.DAY_OF_WEEK, Calendar.SHORT, java.util.Locale.getDefault())
                    .substring(0, 1);
            d.add(Calendar.DAY_OF_YEAR, 1);
        }
        for (int i = 0; i < 7; i++) {
            LinearLayout c = new LinearLayout(this);
            c.setOrientation(LinearLayout.VERTICAL);
            c.setGravity(Gravity.CENTER_HORIZONTAL);
            View dot = new View(this);
            boolean on = week[i] > 0;
            GradientDrawable g = oval(on ? accent() : Color.TRANSPARENT);
            if (!on) g.setStroke(dp(2), line);
            if (i == 6 && !on) g.setStroke(dp(2), tint(0x99));
            dot.setBackground(g);
            c.addView(dot, new LinearLayout.LayoutParams(dp(26), dp(26)));
            TextView l = label(dayLetters[i], 12, i == 6 ? ink : faint, i == 6);
            l.setGravity(Gravity.CENTER);
            l.setPadding(0, dp(6), 0, 0);
            c.addView(l);
            dots.addView(c, new LinearLayout.LayoutParams(0, -2, 1));
            if (first && on) {
                dot.setScaleX(0f);
                dot.setScaleY(0f);
                dot.animate().scaleX(1f).scaleY(1f).setStartDelay(200 + i * 60L).setDuration(380)
                        .setInterpolator(new OvershootInterpolator(2f)).start();
            }
        }
        hero.addView(dots);
        col.addView(card(hero));
        col.addView(space(12));

        // Four numbers.
        LinearLayout grid1 = new LinearLayout(this), grid2 = new LinearLayout(this);
        grid1.addView(tile(words, "", "words spoken", first), tileParams(true));
        grid1.addView(tile(Stats.minutesSaved(this), " min", "saved vs typing", first), tileParams(false));
        grid2.addView(tile(times, "", "dictations", first), tileParams(true));
        grid2.addView(tile(Stats.longest(this), "", "words, longest", first), tileParams(false));
        col.addView(grid1);
        col.addView(space(12));
        col.addView(grid2);
        col.addView(space(12));

        // The last two weeks.
        long[] days = Stats.lastDays(this, 14);
        long sum = 0;
        for (long n : days) sum += n;
        LinearLayout chart = new LinearLayout(this);
        chart.setOrientation(LinearLayout.VERTICAL);
        chart.addView(label("Last 14 days", 17, ink, true));
        TextView avg = label(NumberFormat.getIntegerInstance().format(sum / 14) + " words a day on average", 14, soft, false);
        avg.setPadding(0, dp(4), 0, dp(16));
        chart.addView(avg);
        String[] dayLabels = new String[14];
        Calendar c14 = Calendar.getInstance();
        c14.add(Calendar.DAY_OF_YEAR, -13);
        for (int i = 0; i < 14; i++) {
            dayLabels[i] = i % 2 == 1 ? c14.getDisplayName(Calendar.DAY_OF_WEEK, Calendar.SHORT,
                    java.util.Locale.getDefault()).substring(0, 1) : "";
            c14.add(Calendar.DAY_OF_YEAR, 1);
        }
        chart.addView(new Bars(this, days, dayLabels, 13, first), new LinearLayout.LayoutParams(-1, dp(140)));
        col.addView(card(chart));
        col.addView(space(12));

        // Where.
        List<java.util.Map.Entry<String, Long>> apps = Stats.apps(this);
        if (!apps.isEmpty()) {
            LinearLayout where = new LinearLayout(this);
            where.setOrientation(LinearLayout.VERTICAL);
            where.addView(label("Where you talk", 17, ink, true));
            long top = apps.get(0).getValue();
            for (int i = 0; i < Math.min(5, apps.size()); i++) {
                where.addView(meter(apps.get(i).getKey(), apps.get(i).getValue(), top, words, first, i));
            }
            col.addView(card(where));
            col.addView(space(12));
        }

        // Languages, when there is more than one.
        List<java.util.Map.Entry<String, Long>> langs = Stats.langs(this);
        if (langs.size() > 1) {
            LinearLayout lang = new LinearLayout(this);
            lang.setOrientation(LinearLayout.VERTICAL);
            lang.addView(label("Languages", 17, ink, true));
            long top = langs.get(0).getValue();
            for (int i = 0; i < Math.min(5, langs.size()); i++) {
                lang.addView(meter(Models.name(langs.get(i).getKey()), langs.get(i).getValue(), top, words, first, i));
            }
            col.addView(card(lang));
            col.addView(space(12));
        }

        // When.
        long[] hours = Stats.hours(this);
        int peak = 0;
        for (int i = 1; i < 24; i++) if (hours[i] > hours[peak]) peak = i;
        LinearLayout when = new LinearLayout(this);
        when.setOrientation(LinearLayout.VERTICAL);
        when.addView(label("When you talk", 17, ink, true));
        Calendar ph = Calendar.getInstance();
        ph.set(Calendar.HOUR_OF_DAY, peak);
        ph.set(Calendar.MINUTE, 0);
        TextView most = label("Most around " + DateFormat.getTimeFormat(this).format(ph.getTime()), 14, soft, false);
        most.setPadding(0, dp(4), 0, dp(16));
        when.addView(most);
        String[] hourLabels = new String[24];
        for (int i = 0; i < 24; i++) hourLabels[i] = i % 6 == 0 ? (DateFormat.is24HourFormat(this) ? String.valueOf(i)
                : (i == 0 ? "12a" : i < 12 ? i + "a" : i == 12 ? "12p" : (i - 12) + "p")) : "";
        when.addView(new Bars(this, hours, hourLabels, peak, first), new LinearLayout.LayoutParams(-1, dp(110)));
        col.addView(card(when));
        col.addView(space(12));

        // How much that is, in things people know.
        LinearLayout fun = new LinearLayout(this);
        fun.setOrientation(LinearLayout.VERTICAL);
        fun.setGravity(Gravity.CENTER_HORIZONTAL);
        TextView f1 = label("So far you've said about", 14, soft, false);
        f1.setGravity(Gravity.CENTER);
        fun.addView(f1);
        TextView f2 = title(milestone(words), 22);
        f2.setGravity(Gravity.CENTER);
        f2.setPadding(0, dp(6), 0, 0);
        fun.addView(f2);
        col.addView(card(fun));
        return scrolled(col);
    }

    private boolean statsShown;

    private static String milestone(long words) {
        if (words < 280) return words < 60 ? "a text message" : "an email";
        if (words < 1500) return Math.max(1, words / 280) + " emails";
        if (words < 7500) return "a " + (words / 300) + "-page essay";
        if (words < 20000) return "a short story";
        if (words < 60000) return "a novella";
        return (words / 60000 > 1 ? words / 60000 + " novels" : "a whole novel");
    }

    private LinearLayout.LayoutParams tileParams(boolean left) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
        if (left) p.rightMargin = dp(6);
        else p.leftMargin = dp(6);
        return p;
    }

    private View tile(long n, String unit, String what, boolean animate) {
        LinearLayout t = new LinearLayout(this);
        t.setOrientation(LinearLayout.VERTICAL);
        t.setBackground(round(surface, dp(16)));
        t.setPadding(dp(16), dp(16), dp(16), dp(16));
        NumberFormat f = NumberFormat.getIntegerInstance();
        TextView num = title(f.format(n) + unit, 26);
        num.setFontFeatureSettings("tnum");
        t.addView(num);
        if (animate && n > 0) countUp(num, n, unit);
        TextView w = label(what, 13, faint, false);
        w.setPadding(0, dp(2), 0, 0);
        t.addView(w);
        return t;
    }

    private void countUp(TextView v, long n, String unit) {
        NumberFormat f = NumberFormat.getIntegerInstance();
        ValueAnimator a = ValueAnimator.ofFloat(0, n);
        a.setDuration(900);
        a.setStartDelay(150);
        a.setInterpolator(SETTLE);
        a.addUpdateListener(x -> v.setText(f.format(Math.round((float) x.getAnimatedValue())) + unit));
        v.setText(f.format(0) + unit);
        a.start();
    }

    /** A name, a share of the total, and a bar that fills to its size next to the biggest. */
    private View meter(String name, long n, long top, long total, boolean animate, int order) {
        LinearLayout m = new LinearLayout(this);
        m.setOrientation(LinearLayout.VERTICAL);
        m.setPadding(0, dp(14), 0, 0);
        LinearLayout head = new LinearLayout(this);
        head.addView(label(name, 15, ink, false), new LinearLayout.LayoutParams(0, -2, 1));
        head.addView(label(Math.round(100.0 * n / Math.max(1, total)) + "%", 14, faint, false));
        m.addView(head);
        FrameLayout track = new FrameLayout(this);
        track.setBackground(round(field, dp(4)));
        View fill = new View(this);
        fill.setBackground(round(accent(), dp(4)));
        fill.setPivotX(0);
        float share = Math.max(0.03f, (float) n / Math.max(1, top));
        track.addView(fill, new FrameLayout.LayoutParams(-1, -1));
        fill.setScaleX(share);
        if (animate) {
            fill.setScaleX(0f);
            fill.animate().scaleX(share).setStartDelay(250 + order * 70L).setDuration(700).setInterpolator(SETTLE).start();
        }
        LinearLayout.LayoutParams tp = new LinearLayout.LayoutParams(-1, dp(8));
        tp.topMargin = dp(8);
        m.addView(track, tp);
        return m;
    }

    /** Bar chart: one rounded bar per value, the highlighted one in the accent; bars grow up one after another. */
    private final class Bars extends View {
        private final long[] values;
        private final String[] labels;
        private final int highlight;
        private final android.graphics.Paint bar = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        private final android.graphics.Paint text = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        private final android.graphics.RectF r = new android.graphics.RectF();
        private float grow = 1f;

        Bars(android.content.Context c, long[] values, String[] labels, int highlight, boolean animate) {
            super(c);
            this.values = values;
            this.labels = labels;
            this.highlight = highlight;
            text.setTextSize(dp(11));
            text.setColor(faint);
            text.setTextAlign(android.graphics.Paint.Align.CENTER);
            if (animate) {
                grow = 0f;
                ValueAnimator a = ValueAnimator.ofFloat(0f, 1f);
                a.setDuration(1000);
                a.setStartDelay(200);
                a.addUpdateListener(x -> {
                    grow = (float) x.getAnimatedValue();
                    invalidate();
                });
                a.start();
            }
            long max = 0, sum = 0;
            for (long v : values) {
                max = Math.max(max, v);
                sum += v;
            }
            setContentDescription("Chart, highest " + max + ", total " + sum);
        }

        @Override
        protected void onDraw(android.graphics.Canvas canvas) {
            long max = 1;
            for (long v : values) max = Math.max(max, v);
            int n = values.length;
            float labelH = dp(18), w = getWidth(), h = getHeight() - labelH;
            float slot = w / n, bw = Math.min(slot * 0.62f, dp(22)), rad = Math.min(bw / 2, dp(5));
            for (int i = 0; i < n; i++) {
                // Each bar starts a little after the one before it, and eases to a stop.
                float t = Math.max(0f, Math.min(1f, grow * 1.6f - i * (0.6f / n)));
                t = 1 - (1 - t) * (1 - t) * (1 - t);
                float bh = values[i] == 0 ? dp(3) : Math.max(dp(6), h * values[i] / max);
                bh *= values[i] == 0 ? 1 : t;
                float cx = slot * i + slot / 2;
                r.set(cx - bw / 2, h - bh, cx + bw / 2, h);
                bar.setColor(values[i] == 0 ? line : i == highlight ? accent() : tint(0x66));
                canvas.drawRoundRect(r, rad, rad, bar);
                if (!labels[i].isEmpty()) canvas.drawText(labels[i], cx, getHeight() - dp(3), text);
            }
        }
    }

    private View emptyState(int icon, String head, String body) {
        LinearLayout e = new LinearLayout(this);
        e.setOrientation(LinearLayout.VERTICAL);
        e.setGravity(Gravity.CENTER_HORIZONTAL);
        e.setPadding(dp(24), dp(64), dp(24), 0);
        ImageView i = new ImageView(this);
        i.setImageResource(icon);
        i.setImageTintList(ColorStateList.valueOf(accent()));
        i.setScaleType(ImageView.ScaleType.CENTER);
        i.setBackground(oval(tint(0x2E)));
        e.addView(i, new LinearLayout.LayoutParams(dp(64), dp(64)));
        TextView t = label(head, 18, ink, true);
        t.setPadding(0, dp(20), 0, dp(6));
        t.setGravity(Gravity.CENTER);
        e.addView(t);
        TextView s = label(body, 14, soft, false);
        s.setGravity(Gravity.CENTER);
        e.addView(s);
        return e;
    }

    // ---- History ----

    private View historyTab() {
        LinearLayout col = column();
        List<History.Entry> all = History.all(this);
        col.addView(header("History", all.isEmpty() ? null : all.size() + (all.size() == 1 ? " dictation" : " dictations")));
        if (!History.on(this)) {
            col.addView(alert("History is off", "New dictations are not kept.", "Turn on", v -> {
                History.setOn(this, true);
                render(true);
            }, false));
        }
        if (all.isEmpty()) {
            col.addView(emptyState(R.drawable.ic_history, "Nothing here yet", "What you dictate shows up here, so you can copy it again later. It stays on this phone."));
            return scrolled(col);
        }
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        EditText search = input("Search");
        search.setSingleLine(true);
        search.setCompoundDrawablePadding(dp(10));
        android.graphics.drawable.Drawable glass = getDrawable(R.drawable.ic_search);
        if (glass != null) {
            glass.setTint(faint);
            glass.setBounds(0, 0, dp(20), dp(20));
            search.setCompoundDrawablesRelative(glass, null, null, null);
        }
        search.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

            @Override
            public void onTextChanged(CharSequence s, int a, int b, int c) {}

            @Override
            public void afterTextChanged(Editable s) {
                fillHistory(list, all, s.toString());
            }
        });
        col.addView(search);
        col.addView(list);
        fillHistory(list, all, "");
        TextView hint = label("Tap to copy. Hold to delete.", 13, faint, false);
        hint.setGravity(Gravity.CENTER);
        hint.setPadding(0, dp(16), 0, 0);
        col.addView(hint);
        return scrolled(col);
    }

    /** The entries matching {@code query}, under a heading for each day. */
    private void fillHistory(LinearLayout list, List<History.Entry> all, String query) {
        list.removeAllViews();
        String q = query.trim().toLowerCase();
        String day = null;
        int shown = 0;
        for (History.Entry e : all) {
            if (!q.isEmpty() && !e.text.toLowerCase().contains(q) && !e.app.toLowerCase().contains(q)) continue;
            if (shown++ == 200) break;
            String d = dayName(e.time);
            if (!d.equals(day)) {
                day = d;
                list.addView(section(d));
            }
            list.addView(entry(e));
        }
        if (shown == 0) {
            TextView none = label("Nothing matches “" + query.trim() + "”.", 15, faint, false);
            none.setGravity(Gravity.CENTER);
            none.setPadding(0, dp(32), 0, 0);
            list.addView(none);
        }
    }

    private String dayName(long t) {
        if (DateUtils.isToday(t)) return "Today";
        if (DateUtils.isToday(t + DateUtils.DAY_IN_MILLIS)) return "Yesterday";
        return DateUtils.formatDateTime(this, t, DateUtils.FORMAT_SHOW_DATE | DateUtils.FORMAT_SHOW_WEEKDAY);
    }

    private View entry(History.Entry e) {
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        TextView words = label(e.text, 16, ink, false);
        words.setMaxLines(6);
        words.setEllipsize(TextUtils.TruncateAt.END);
        c.addView(words);
        StringBuilder meta = new StringBuilder(DateFormat.getTimeFormat(this).format(e.time));
        if (!e.app.isEmpty()) meta.append("  ·  ").append(appName(e.app));
        meta.append("  ·  ").append(Models.name(e.lang));
        TextView m = label(meta.toString(), 13, faint, false);
        m.setPadding(0, dp(6), 0, 0);
        c.addView(m);
        View card = card(c);
        card.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            cm.setPrimaryClip(ClipData.newPlainText("yapyap", e.text));
            v.performHapticFeedback(HapticFeedbackConstants.CONFIRM);
            // Android 13 and later show their own "copied" note.
            if (Build.VERSION.SDK_INT < 33) Toast.makeText(this, "Copied", Toast.LENGTH_SHORT).show();
        });
        card.setOnLongClickListener(v -> {
            dialog(new AlertDialog.Builder(themed())
                    .setMessage("Delete this from the history?")
                    .setPositiveButton("Delete", (d, w) -> {
                        History.remove(this, e.time);
                        View row = (View) v.getParent();
                        row.animate().alpha(0f).translationX(-dp(24)).setDuration(200).setInterpolator(SETTLE)
                                .withEndAction(() -> render(true)).start();
                    })
                    .setNegativeButton("Cancel", null)
                    );
            return true;
        });
        press(card);
        LinearLayout wrap = new LinearLayout(this);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.addView(card);
        wrap.addView(space(8));
        return wrap;
    }

    /** The app's name for a package, or the package if it cannot be looked up. */
    private String appName(String pkg) {
        try {
            PackageManager pm = getPackageManager();
            return pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            return pkg;
        }
    }

    // ---- Settings ----

    private View settingsTab() {
        LinearLayout col = column();
        col.addView(header("Settings", null));

        col.addView(section("Dictation"));
        LinearLayout g = group();
        g.addView(row("Languages", names(Models.langs(this)), v -> pickLangs()));
        divider(g);
        boolean ready = Models.allReady(this);
        View packs = row("Language packs", ready ? "All downloaded" : downloadText(), ready ? null : v -> download());
        g.addView(packs);
        if (!ready) downloadLabel = (TextView) packs.findViewWithTag("value");
        divider(g);
        List<String[]> words = Words.all(this);
        g.addView(row("Your words", words.isEmpty() ? "None yet" : words.size() + (words.size() == 1 ? " word" : " words"),
                v -> editWords()));
        divider(g);
        g.addView(row("Voice commands", null, v -> showCommands()));
        col.addView(g);

        col.addView(section("Keyboard"));
        g = group();
        boolean kb = keyboardOn();
        g.addView(row("yapyap keyboard", kb ? "On" : "Off",
                v -> startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))));
        if (kb) {
            divider(g);
            g.addView(row("Switch to yapyap now", null, v -> imm().showInputMethodPicker()));
        }
        divider(g);
        g.addView(toggle("Full keyboard", "Letters, numbers and emoji next to the orb. Off: just the orb.",
                YapKeyboard.full(this), on -> Models.prefs(this).edit().putBoolean("full_keyboard", on).apply()));
        col.addView(g);

        col.addView(section("Floating bubble"));
        g = group();
        g.addView(row("Floating bubble", YapBubble.on(this) ? "On" : "Off",
                v -> startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))));
        divider(g);
        g.addView(labelled("Size", segmented(YapBubble.SIZE_NAMES, Models.prefs(this).getInt("bubble_size", 0),
                i -> Models.prefs(this).edit().putInt("bubble_size", i).apply())));
        divider(g);
        g.addView(toggle("Hold to talk", "Hold the bubble while you talk and let go to finish. Off: holding it "
                + "switches language.", YapBubble.holdToTalk(this),
                on -> Models.prefs(this).edit().putBoolean("bubble_hold", on).apply()));
        g.addView(note("A small orb over any keyboard. Tap it and talk; drag it to either side. It stays "
                + "see-through until you touch it. Add the yapyap bubble tile to quick settings to hide it for a while."));
        col.addView(g);

        col.addView(section("Look"));
        g = group();
        preview = new Orb(this, 26, false);
        preview.preview(Orb.styleChoice(this));
        LinearLayout.LayoutParams pp = new LinearLayout.LayoutParams(dp(96), dp(96));
        pp.gravity = Gravity.CENTER_HORIZONTAL;
        pp.topMargin = dp(12);
        g.addView(preview, pp);
        g.addView(labelled("Theme", segmented(new String[] {"Dark", "Light"}, dark ? 0 : 1, i -> {
            if ((i == 0) == dark) return;
            Models.prefs(this).edit().putBoolean("dark", i == 0).apply();
            // Let the pill finish sliding, then swap the look without the screen jumping.
            root.postDelayed(() -> {
                ScrollView sv = findScroll(root);
                getIntent().putExtra("quiet", true).putExtra("scroll", sv == null ? 0 : sv.getScrollY());
                recreate();
            }, 180);
        })));
        g.addView(labelled("Animation", styles()));
        g.addView(labelled("Colour", swatches()));
        g.addView(labelled("Icon", segmented(Orb.ICON_NAMES, Orb.iconChoice(this), i -> {
            Models.prefs(this).edit().putInt("orb_icon", i).apply();
            preview.applyLook();
            preview.pop();
        })));
        g.addView(space(8));
        col.addView(g);

        col.addView(section("Privacy"));
        g = group();
        g.addView(toggle("Keep history", "Saved only on this phone and never backed up. Password fields are never "
                + "kept.", History.on(this), on -> History.setOn(this, on)));
        divider(g);
        View clear = row("Clear history", null, v -> dialog(new AlertDialog.Builder(themed())
                .setMessage("Delete everything in the history?")
                .setPositiveButton("Delete all", (d, w) -> History.clear(this))
                .setNegativeButton("Cancel", null)
                ));
        ((TextView) clear.findViewWithTag("title")).setTextColor(danger);
        g.addView(clear);
        col.addView(g);

        col.addView(section("About"));
        g = group();
        g.addView(row("Version", version(), null));
        divider(g);
        g.addView(row("Source code", "GitHub", v -> startActivity(new Intent(Intent.ACTION_VIEW,
                Uri.parse("https://github.com/nkapila6/yapyap")))));
        g.addView(note("Speech is recognised on this phone with TinyASR. Nothing you say is sent anywhere."));
        col.addView(g);
        return scrolled(col);
    }

    private String version() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException e) {
            return "";
        }
    }

    private static String names(List<String> codes) {
        StringBuilder s = new StringBuilder();
        for (String code : codes) s.append(s.length() == 0 ? "" : ", ").append(Models.name(code));
        return s.toString();
    }

    /** The orb's animations, each as a small live orb listening to a made-up voice. */
    private View styles() {
        LinearLayout row = new LinearLayout(this);
        int now = Orb.styleChoice(this);
        List<View> tiles = new ArrayList<>();
        for (int i = 0; i < Orb.STYLE_NAMES.length; i++) {
            final int pick = i;
            LinearLayout t = new LinearLayout(this);
            t.setOrientation(LinearLayout.VERTICAL);
            t.setGravity(Gravity.CENTER_HORIZONTAL);
            t.setPadding(0, dp(6), 0, dp(8));
            Orb o = new Orb(this, 14, false);
            o.preview(i);
            t.addView(o, new LinearLayout.LayoutParams(dp(52), dp(52)));
            TextView l = label(Orb.STYLE_NAMES[i], 12, i == now ? ink : faint, i == now);
            l.setPadding(0, dp(2), 0, 0);
            l.setGravity(Gravity.CENTER);
            t.addView(l);
            t.setBackground(styleBg(i == now));
            t.setContentDescription(Orb.STYLE_NAMES[i] + " animation");
            t.setOnClickListener(v -> {
                if (pick == Orb.styleChoice(this)) return;
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                Models.prefs(this).edit().putInt("orb_style", pick).apply();
                for (int j = 0; j < tiles.size(); j++) {
                    LinearLayout tile = (LinearLayout) tiles.get(j);
                    tile.setBackground(styleBg(j == pick));
                    TextView name = (TextView) tile.getChildAt(1);
                    name.setTextColor(j == pick ? ink : faint);
                    name.setTypeface(j == pick ? Typeface.create("sans-serif-medium", Typeface.NORMAL) : Typeface.DEFAULT);
                }
                preview.preview(pick);
                preview.pop();
            });
            press(t);
            tiles.add(t);
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
            p.rightMargin = i < Orb.STYLE_NAMES.length - 1 ? dp(6) : 0;
            row.addView(t, p);
        }
        return row;
    }

    private Drawable styleBg(boolean on) {
        GradientDrawable g = round(field, dp(14));
        if (on) g.setStroke(dp(2), accent());
        return g;
    }

    /** The orb colours. Picking one recolours the whole screen in place, with a ring around the pick. */
    private View swatches() {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        int now = Orb.colorChoice(this);
        for (int i = 0; i < Orb.COLORS.length; i++) {
            final int pick = i;
            FrameLayout ring = new FrameLayout(this);
            if (i == now) {
                GradientDrawable r = new GradientDrawable();
                r.setShape(GradientDrawable.OVAL);
                r.setStroke(dp(2), Orb.COLORS[i]);
                ring.setBackground(r);
            }
            View s = new View(this);
            s.setBackground(oval(Orb.COLORS[i]));
            FrameLayout.LayoutParams sp = new FrameLayout.LayoutParams(dp(28), dp(28), Gravity.CENTER);
            ring.addView(s, sp);
            ring.setContentDescription(Orb.COLOR_NAMES[i]);
            ring.setOnClickListener(v -> {
                if (pick == Orb.colorChoice(this)) return;
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                Models.prefs(this).edit().putInt("orb_color", pick).apply();
                s.animate().scaleX(0.8f).scaleY(0.8f).setDuration(90).withEndAction(() -> render(true)).start();
            });
            FrameLayout cell = new FrameLayout(this); // spread evenly across the row
            cell.addView(ring, new FrameLayout.LayoutParams(dp(40), dp(40), Gravity.CENTER));
            row.addView(cell, new LinearLayout.LayoutParams(0, dp(44), 1));
        }
        return row;
    }

    // ---- the bottom bar ----

    private View navBar(boolean animate) {
        LinearLayout bar = new LinearLayout(this);
        bar.setBackgroundColor(surface);
        bar.setPadding(dp(8), dp(10), dp(8), dp(10));
        bar.addView(navItem(R.drawable.ic_home, "Home", HOME, animate), new LinearLayout.LayoutParams(0, -2, 1));
        bar.addView(navItem(R.drawable.ic_stats, "Stats", STATS, animate), new LinearLayout.LayoutParams(0, -2, 1));
        bar.addView(navItem(R.drawable.ic_history, "History", HISTORY, animate), new LinearLayout.LayoutParams(0, -2, 1));
        bar.addView(navItem(R.drawable.ic_settings, "Settings", SETTINGS, animate), new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout wrap = new LinearLayout(this);
        wrap.setOrientation(LinearLayout.VERTICAL);
        View top = new View(this);
        top.setBackgroundColor(line);
        wrap.addView(top, new LinearLayout.LayoutParams(-1, dp(1)));
        wrap.addView(bar);
        return wrap;
    }

    private View navItem(int icon, String name, int which, boolean animate) {
        boolean on = tab == which;
        LinearLayout item = new LinearLayout(this);
        item.setOrientation(LinearLayout.VERTICAL);
        item.setGravity(Gravity.CENTER);
        FrameLayout holder = new FrameLayout(this);
        View pill = new View(this);
        pill.setBackground(round(tint(0x2E), dp(16)));
        pill.setVisibility(on ? View.VISIBLE : View.INVISIBLE);
        holder.addView(pill, new FrameLayout.LayoutParams(-1, -1));
        ImageView i = new ImageView(this);
        i.setImageResource(icon);
        i.setImageTintList(ColorStateList.valueOf(on ? accent() : faint));
        i.setScaleType(ImageView.ScaleType.CENTER);
        holder.addView(i, new FrameLayout.LayoutParams(-1, -1));
        item.addView(holder, new LinearLayout.LayoutParams(dp(64), dp(32)));
        if (on && animate) {
            // The pill grows out from the icon with a little give at the end.
            pill.setScaleX(0.4f);
            pill.setAlpha(0f);
            pill.animate().scaleX(1f).alpha(1f).setDuration(320).setInterpolator(new OvershootInterpolator(1.6f)).start();
        }
        TextView t = label(name, 12, on ? ink : faint, true); // one weight for all, so names never shift
        t.setGravity(Gravity.CENTER);
        t.setPadding(0, dp(4), 0, 0);
        item.addView(t);
        item.setContentDescription(name);
        item.setOnClickListener(v -> {
            if (on) {
                ScrollView s = findScroll(root);
                if (s != null) s.smoothScrollTo(0, 0); // tapping the open tab goes back to its top
                return;
            }
            v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            openTab(which);
        });
        return item;
    }

    // ---- languages and downloads ----

    /** The languages to dictate in: any number, at least one. The picked ones are listed first. */
    /** Your own spellings: a list to remove from, and a way to add. */
    private void editWords() {
        List<String[]> words = Words.all(this);
        String[] items = new String[words.size()];
        for (int i = 0; i < items.length; i++) items[i] = words.get(i)[0] + "  →  " + words.get(i)[1];
        AlertDialog.Builder b = new AlertDialog.Builder(themed())
                .setTitle("Your words")
                .setPositiveButton("Add a word", (d, w) -> addWord())
                .setNegativeButton("Done", null);
        if (items.length == 0) {
            b.setMessage("Names, brands and words yapyap gets wrong. Say \"yap yap\" and have it type \"yapyap\". "
                    + "The spelling you want also helps yapyap hear it.");
        } else {
            b.setItems(items, (d, i) -> dialog(new AlertDialog.Builder(themed())
                    .setTitle("Remove \u201C" + words.get(i)[1] + "\u201D?")
                    .setPositiveButton("Remove", (dd, w) -> {
                        Words.remove(this, words.get(i)[0]);
                        render(true);
                    })
                    .setNegativeButton("Keep", null)));
        }
        dialog(b);
    }

    private void addWord() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(22), dp(8), dp(22), 0);
        EditText heard = input("When I say, like \u201Cyap yap\u201D");
        EditText typed = input("Type, like \u201Cyapyap\u201D");
        heard.setSingleLine(true);
        typed.setSingleLine(true);
        box.addView(heard, new LinearLayout.LayoutParams(-1, -2));
        LinearLayout.LayoutParams tp = new LinearLayout.LayoutParams(-1, -2);
        tp.topMargin = dp(10);
        box.addView(typed, tp);
        dialog(new AlertDialog.Builder(themed())
                .setTitle("Add a word")
                .setView(box)
                .setPositiveButton("Add", (d, w) -> {
                    String h = heard.getText().toString(), t = typed.getText().toString();
                    if (t.trim().isEmpty()) return;
                    // Only the spelling: a name to listen for, typed as it is.
                    Words.put(this, h.trim().isEmpty() ? t : h, t);
                    render(true);
                })
                .setNegativeButton("Cancel", null));
        heard.requestFocus();
    }

    private void showCommands() {
        dialog(new AlertDialog.Builder(themed())
                .setTitle("Voice commands")
                .setMessage("Say these while you dictate, in English:\n\n"
                        + "\u201Cnew line\u201D, \u201Cnew paragraph\u201D\n"
                        + "\u201Cfull stop\u201D or \u201Cperiod\u201D, \u201Ccomma\u201D, \u201Cquestion mark\u201D, "
                        + "\u201Cexclamation mark\u201D, \u201Ccolon\u201D\n"
                        + "\u201Cscratch that\u201D takes back the last sentence; said on its own, the last dictation.\n\n"
                        + "After a dictation the keyboard shows Undo for a few seconds.")
                .setPositiveButton("Got it", null));
    }

    private void pickLangs() {
        List<String> picked = Models.langs(this);
        List<String> codes = new ArrayList<>(picked);
        for (String[] r : Packs.LANGS) if (!codes.contains(r[0])) codes.add(r[0]);
        String[] names = new String[codes.size()];
        boolean[] on = new boolean[names.length];
        for (int i = 0; i < names.length; i++) {
            names[i] = Models.name(codes.get(i));
            on[i] = i < picked.size();
        }
        dialog(new AlertDialog.Builder(themed())
                .setTitle("Languages you speak")
                .setMultiChoiceItems(names, on, (d, i, checked) -> on[i] = checked)
                .setPositiveButton("Done", (d, w) -> {
                    List<String> chosen = new ArrayList<>();
                    for (int i = 0; i < names.length; i++) if (on[i]) chosen.add(codes.get(i));
                    if (chosen.isEmpty()) {
                        Toast.makeText(this, "Pick at least one language", Toast.LENGTH_SHORT).show();
                        return;
                    }
                    Models.setLangs(this, chosen);
                    render(true);
                })
                .setNegativeButton("Cancel", null));
    }

    private void download() {
        if (downloading) return;
        downloading = true;
        downloadPct = 0;
        progress();
        new Thread(() -> {
            String error = null;
            try {
                Models.fetchAll(this, p -> runOnUiThread(() -> {
                    downloadPct = p;
                    progress();
                }));
            } catch (Exception e) {
                error = e.getMessage();
            }
            final String err = error;
            runOnUiThread(() -> {
                downloading = false;
                if (err != null) Toast.makeText(this, "Download failed: " + err, Toast.LENGTH_LONG).show();
                render(true);
            });
        }, "yapyap-download").start();
    }

    private void progress() {
        if (downloadLabel != null && !Models.allReady(this)) downloadLabel.setText(downloadText());
        if (downloadBar != null) {
            downloadBar.setVisibility(downloading ? View.VISIBLE : View.INVISIBLE);
            downloadBar.setProgress(downloadPct, true);
        }
    }

    // ---- building blocks ----

    /** This screen's look with the colour picked now (it may have changed since the screen opened). */
    private android.content.Context themed() {
        android.view.ContextThemeWrapper w = new android.view.ContextThemeWrapper(this, dark ? R.style.Yap : R.style.Yap_Light);
        w.getTheme().applyStyle(ACCENTS[Orb.colorChoice(this)], true);
        return w;
    }

    /** Shows a dialog in the picked colour: its buttons and its checkmarks, instead of the system's red. */
    private AlertDialog dialog(AlertDialog.Builder b) {
        AlertDialog d = b.create();
        // The app's rounded card instead of the system's square box, with the screen's margin around it.
        if (d.getWindow() != null) {
            d.getWindow().setBackgroundDrawable(new android.graphics.drawable.InsetDrawable(round(surface, dp(24)), dp(16)));
        }
        d.setOnShowListener(x -> {
            for (int w : new int[] {AlertDialog.BUTTON_POSITIVE, AlertDialog.BUTTON_NEGATIVE}) {
                android.widget.Button btn = d.getButton(w);
                if (btn == null) continue;
                btn.setTextColor(accent());
                btn.setAllCaps(false);
                btn.setTextSize(15);
                btn.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            }
        });
        d.show();
        return d;
    }

    private TextView label(String s, float size, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setLineSpacing(0, 1.2f);
        if (bold) t.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        return t;
    }

    private TextView title(String s, float size) {
        TextView t = label(s, size, ink, true);
        t.setLineSpacing(0, 1.05f);
        t.setLetterSpacing(-0.02f);
        return t;
    }

    private TextView para(String s) {
        TextView t = label(s, 16, soft, false);
        t.setPadding(0, dp(12), 0, 0);
        return t;
    }

    private TextView centered(TextView t) {
        t.setGravity(Gravity.CENTER);
        return t;
    }

    private View header(String title, String sub) {
        LinearLayout h = new LinearLayout(this);
        h.setOrientation(LinearLayout.VERTICAL);
        h.setPadding(dp(4), dp(28), 0, dp(20));
        if (sub != null) {
            TextView s = label(sub, 14, faint, false);
            s.setPadding(0, 0, 0, dp(2));
            h.addView(s);
        }
        h.addView(title(title, 30));
        return h;
    }

    private TextView section(String s) {
        TextView t = label(s.toUpperCase(), 12, faint, true);
        t.setLetterSpacing(0.08f);
        t.setPadding(dp(4), dp(24), 0, dp(8));
        return t;
    }

    private LinearLayout column() {
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        c.setPadding(dp(16), 0, dp(16), dp(32));
        return c;
    }

    private View scrolled(View v) {
        ScrollView s = new ScrollView(this);
        s.setVerticalScrollBarEnabled(false);
        s.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
        s.addView(v);
        return s;
    }

    private View space(int h) {
        View v = new View(this);
        v.setLayoutParams(new LinearLayout.LayoutParams(1, dp(h)));
        return v;
    }

    private GradientDrawable round(int color, float radius) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(radius);
        return g;
    }

    private GradientDrawable oval(int color) {
        GradientDrawable g = new GradientDrawable();
        g.setShape(GradientDrawable.OVAL);
        g.setColor(color);
        return g;
    }

    private View card(View inside) {
        FrameLayout c = new FrameLayout(this);
        c.setBackground(round(surface, dp(16)));
        c.setPadding(dp(16), dp(16), dp(16), dp(16));
        c.addView(inside);
        return c;
    }

    /** Pressed, a thing sinks in a touch; let go, it springs back. Feels like a real button under the finger. */
    private void press(View v) {
        v.setOnTouchListener((x, e) -> {
            if (e.getActionMasked() == MotionEvent.ACTION_DOWN) {
                x.animate().scaleX(0.97f).scaleY(0.97f).setDuration(90).setInterpolator(SETTLE).start();
            } else if (e.getActionMasked() == MotionEvent.ACTION_UP || e.getActionMasked() == MotionEvent.ACTION_CANCEL) {
                x.animate().scaleX(1f).scaleY(1f).setDuration(260).setInterpolator(new OvershootInterpolator(2.5f)).start();
            }
            return false;
        });
    }

    /** A card holding settings rows. */
    private LinearLayout group() {
        LinearLayout g = new LinearLayout(this);
        g.setOrientation(LinearLayout.VERTICAL);
        g.setBackground(round(surface, dp(16)));
        g.setPadding(0, dp(4), 0, dp(4));
        g.setClipToOutline(true);
        return g;
    }

    private void divider(LinearLayout g) {
        View d = new View(this);
        d.setBackgroundColor(line);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, dp(1));
        p.leftMargin = dp(16);
        g.addView(d, p);
    }

    /** A settings row: a name, and a value or nothing, with a chevron when it opens something. */
    private View row(String name, String value, View.OnClickListener click) {
        LinearLayout r = new LinearLayout(this);
        r.setGravity(Gravity.CENTER_VERTICAL);
        r.setPadding(dp(16), dp(14), dp(10), dp(14));
        r.setMinimumHeight(dp(54));
        TextView n = label(name, 16, ink, false);
        n.setTag("title");
        r.addView(n, new LinearLayout.LayoutParams(0, -2, 1));
        if (value != null) {
            TextView v = label(value, 15, faint, false);
            v.setTag("value");
            v.setMaxWidth(dp(180));
            v.setSingleLine(true);
            v.setEllipsize(TextUtils.TruncateAt.END);
            r.addView(v);
        }
        if (click != null) {
            ImageView c = new ImageView(this);
            c.setImageResource(R.drawable.ic_chevron);
            c.setImageTintList(ColorStateList.valueOf(faint));
            r.addView(c, new LinearLayout.LayoutParams(dp(24), dp(24)));
            r.setOnClickListener(click);
            r.setBackground(pressable());
        } else {
            r.setPadding(dp(16), dp(14), dp(16), dp(14));
        }
        return r;
    }

    private Drawable pressable() {
        StateListDrawable s = new StateListDrawable();
        s.addState(new int[] {android.R.attr.state_pressed}, new ColorDrawable(field));
        s.addState(new int[0], new ColorDrawable(Color.TRANSPARENT));
        s.setExitFadeDuration(220); // the press fades out rather than blinking off
        return s;
    }

    interface Flip {
        void set(boolean on);
    }

    interface Pick {
        void picked(int i);
    }

    private View toggle(String name, String what, boolean on, Flip flip) {
        LinearLayout r = new LinearLayout(this);
        r.setGravity(Gravity.CENTER_VERTICAL);
        r.setPadding(dp(16), dp(12), dp(16), dp(12));
        LinearLayout text = new LinearLayout(this);
        text.setOrientation(LinearLayout.VERTICAL);
        text.addView(label(name, 16, ink, false));
        TextView w = label(what, 13, faint, false);
        w.setPadding(0, dp(2), dp(12), 0);
        text.addView(w);
        r.addView(text, new LinearLayout.LayoutParams(0, -2, 1));
        Switch s = new Switch(this);
        s.setChecked(on);
        int[][] states = {{android.R.attr.state_checked}, {}};
        s.setThumbTintList(new ColorStateList(states, new int[] {Color.WHITE, dark ? 0xFFB9B9C2 : Color.WHITE}));
        s.setTrackTintList(new ColorStateList(states, new int[] {accent(), dark ? 0xFF3A3A43 : 0xFFD5D5DC}));
        s.setTrackTintMode(android.graphics.PorterDuff.Mode.SRC);
        s.setOnCheckedChangeListener((b, v) -> {
            b.performHapticFeedback(v ? HapticFeedbackConstants.TOGGLE_ON : HapticFeedbackConstants.TOGGLE_OFF);
            flip.set(v);
        });
        r.addView(s);
        r.setOnClickListener(v -> s.toggle());
        r.setBackground(pressable());
        return r;
    }

    /** A small heading over a control inside a group. */
    private View labelled(String name, View control) {
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        l.setPadding(dp(16), dp(12), dp(16), dp(8));
        TextView t = label(name, 14, soft, false);
        t.setPadding(0, 0, 0, dp(8));
        l.addView(t);
        l.addView(control);
        return l;
    }

    private View note(String s) {
        TextView t = label(s, 13, faint, false);
        t.setPadding(dp(16), dp(4), dp(16), dp(14));
        return t;
    }

    /** Side-by-side choices, one picked: the picked one sits on a pill that slides to whatever is tapped. */
    private View segmented(String[] names, int now, Pick pick) {
        FrameLayout box = new FrameLayout(this);
        box.setBackground(round(field, dp(12)));
        box.setPadding(dp(3), dp(3), dp(3), dp(3));
        View thumb = new View(this);
        GradientDrawable tb = round(selected, dp(10));
        if (!dark) tb.setStroke(dp(1), line); // a hairline, not a shadow: a shadow would lift it over the words
        thumb.setBackground(tb);
        box.addView(thumb, new FrameLayout.LayoutParams(0, -1));
        LinearLayout row = new LinearLayout(this);
        box.addView(row, new FrameLayout.LayoutParams(-1, -2));
        TextView[] all = new TextView[names.length];
        int[] at = {now};
        for (int i = 0; i < names.length; i++) {
            final int which = i;
            TextView t = label(names[i], 14, i == now ? ink : soft, i == now);
            t.setGravity(Gravity.CENTER);
            t.setPadding(0, dp(9), 0, dp(9));
            all[i] = t;
            t.setOnClickListener(v -> {
                if (which == at[0]) return;
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                at[0] = which;
                thumb.animate().translationX(v.getLeft()).setDuration(240).setInterpolator(SETTLE).start();
                for (int j = 0; j < all.length; j++) {
                    all[j].setTextColor(j == which ? ink : soft);
                    all[j].setTypeface(j == which ? Typeface.create("sans-serif-medium", Typeface.NORMAL) : Typeface.DEFAULT);
                }
                pick.picked(which);
            });
            row.addView(t, new LinearLayout.LayoutParams(0, -2, 1));
        }
        // Size and place the pill once the row knows how wide each choice is.
        row.addOnLayoutChangeListener((v, l, tp, r, b, ol, ot, or, ob) -> {
            View cur = all[at[0]];
            FrameLayout.LayoutParams p = (FrameLayout.LayoutParams) thumb.getLayoutParams();
            if (p.width != cur.getWidth()) {
                p.width = cur.getWidth();
                thumb.setLayoutParams(p);
            }
            if (thumb.animate() != null && thumb.getTranslationX() == 0) thumb.setTranslationX(cur.getLeft());
        });
        return box;
    }

    private TextView primary(String s, View.OnClickListener click) {
        TextView b = label(s, 16, Color.WHITE, true);
        b.setGravity(Gravity.CENTER);
        b.setMinHeight(dp(54));
        StateListDrawable st = new StateListDrawable();
        st.addState(new int[] {android.R.attr.state_pressed}, round(darker(accent()), dp(16)));
        st.addState(new int[0], round(accent(), dp(16)));
        st.setExitFadeDuration(200);
        b.setBackground(st);
        b.setOnClickListener(v -> {
            if (downloading && v == downloadLabel) return;
            v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            click.onClick(v);
        });
        press(b);
        b.setLayoutParams(new LinearLayout.LayoutParams(-1, -2));
        return b;
    }

    private TextView secondary(String s, View.OnClickListener click) {
        TextView b = label(s, 15, ink, true);
        b.setGravity(Gravity.CENTER);
        b.setMinHeight(dp(48));
        StateListDrawable st = new StateListDrawable();
        st.addState(new int[] {android.R.attr.state_pressed}, round(selected, dp(14)));
        st.addState(new int[0], round(field, dp(14)));
        st.setExitFadeDuration(200);
        b.setBackground(st);
        b.setOnClickListener(click);
        press(b);
        b.setLayoutParams(new LinearLayout.LayoutParams(-1, -2));
        return b;
    }

    private static int darker(int c) {
        return Color.rgb(Color.red(c) * 4 / 5, Color.green(c) * 4 / 5, Color.blue(c) * 4 / 5);
    }

    private EditText input(String hint) {
        EditText e = new EditText(this);
        e.setHint(hint);
        e.setTextSize(16);
        e.setTextColor(ink);
        e.setHintTextColor(faint);
        e.setBackground(round(field, dp(12)));
        e.setPadding(dp(14), dp(12), dp(14), dp(12));
        return e;
    }

    private View checkRow(String name, boolean done) {
        LinearLayout r = new LinearLayout(this);
        r.setGravity(Gravity.CENTER_VERTICAL);
        r.setPadding(0, dp(8), 0, dp(8));
        r.addView(label(name, 16, ink, false), new LinearLayout.LayoutParams(0, -2, 1));
        if (done) {
            ImageView c = new ImageView(this);
            c.setImageResource(R.drawable.ic_check);
            c.setImageTintList(ColorStateList.valueOf(okInk));
            r.addView(c, new LinearLayout.LayoutParams(dp(22), dp(22)));
        } else {
            TextView t = label("Not downloaded", 13, faint, false);
            r.addView(t);
        }
        return r;
    }

    private ProgressBar bar() {
        ProgressBar b = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        b.setMax(100);
        b.setProgressTintList(ColorStateList.valueOf(accent()));
        b.setProgressBackgroundTintList(ColorStateList.valueOf(line));
        b.setLayoutParams(new LinearLayout.LayoutParams(-1, dp(4)));
        return b;
    }

    private Orb bigOrb(float core) {
        Orb o = new Orb(this, core, false);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(core * 3.2f), dp(core * 3.2f));
        p.gravity = Gravity.CENTER_HORIZONTAL;
        p.bottomMargin = dp(20);
        o.setLayoutParams(p);
        return o;
    }
}
