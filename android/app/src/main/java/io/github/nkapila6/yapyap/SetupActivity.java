package io.github.nkapila6.yapyap;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.text.format.DateUtils;
import java.util.ArrayList;
import java.util.List;

/** Setup, once: the languages, the microphone, the language packs, the keyboard, and the optional floating bubble. */
public class SetupActivity extends Activity {
    private static final int MIC = 1;

    private Button langButton, micButton, downloadButton, enableButton, switchButton, bubbleButton;
    private LinearLayout historyList;
    private TextView historyEmpty;
    private Button clearButton;
    private TextView downloadNote;
    private Orb preview;
    /** Redraws each row of choices, so a new colour shows on all of them. */
    private final List<Runnable> repaints = new ArrayList<>();
    private boolean downloading;
    /** The colours of the light or dark look: background, text, softer text, notes, faint text, cards, outlines, done, danger. */
    private int bg, ink, soft, noteInk, faint, cardBg, line, okBg, okInk, danger;

    /** Dark unless the person picked light. */
    static boolean dark(android.content.Context c) {
        return Models.prefs(c).getBoolean("dark", true);
    }

    private void palette(boolean dark) {
        if (dark) {
            bg = 0xFF121214; ink = 0xFFECECEF; soft = 0xFFB9B9BF; noteInk = 0xFF9A9AA0; faint = 0xFF7E7E85;
            cardBg = 0xFF1E1E22; line = 0xFF3A3A40; okBg = 0xFF173222; okInk = 0xFF7FD493; danger = 0xFFFF8A80;
        } else {
            bg = Color.WHITE; ink = 0xFF1D1D1F; soft = 0xFF444448; noteInk = 0xFF6B6B70; faint = 0xFF8A8A8F;
            cardBg = 0xFFF6F5F2; line = 0xFFD9D9DE; okBg = 0xFFE7F4EA; okInk = 0xFF1E7B34; danger = 0xFFB3261E;
        }
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onCreate(Bundle saved) {
        boolean dark = dark(this);
        setTheme(dark ? R.style.Yap : R.style.Yap_Light);
        palette(dark);
        super.onCreate(saved);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(dp(24), dp(40), dp(24), dp(32));

        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        android.widget.ImageView logo = new android.widget.ImageView(this);
        logo.setImageResource(R.drawable.ic_logo);
        head.addView(logo, new LinearLayout.LayoutParams(dp(52), dp(52)));
        TextView title = text("yapyap", 36, YapKeyboard.CORAL);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setPadding(dp(10), 0, 0, dp(4));
        head.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        // Light or dark: dark is the default, so the screen is easy on the eyes at night.
        TextView look = text(dark ? "☀  Light" : "☾  Dark", 14, soft);
        look.setPadding(dp(14), dp(8), dp(14), dp(8));
        GradientDrawable pill = new GradientDrawable();
        pill.setCornerRadius(dp(18));
        pill.setStroke(dp(1), line);
        look.setBackground(pill);
        look.setContentDescription(dark ? "Use the light look" : "Use the dark look");
        look.setOnClickListener(v -> {
            Models.prefs(this).edit().putBoolean("dark", !dark).apply();
            recreate();
        });
        head.addView(look);
        col.addView(head);
        col.addView(text("you yap, it types. Your voice is turned into words on this phone; nothing is sent anywhere.", 16, soft));

        col.addView(step("1  Languages"));
        langButton = button(v -> pickLangs());
        col.addView(langButton);
        col.addView(note("Pick every language you speak. Switch between them on the keyboard, or by holding the bubble."));

        col.addView(step("2  Microphone"));
        micButton = button(v -> requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MIC));
        col.addView(micButton);

        col.addView(step("3  Language packs"));
        downloadButton = button(v -> download());
        col.addView(downloadButton);
        downloadNote = text("", 14, noteInk);
        col.addView(downloadNote);

        col.addView(step("4  Keyboard"));
        enableButton = button(v -> startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)));
        col.addView(enableButton);
        switchButton = button(v -> imm().showInputMethodPicker());
        col.addView(switchButton);

        col.addView(step("5  Floating bubble (optional)"));
        bubbleButton = button(v -> startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)));
        col.addView(bubbleButton);
        col.addView(note("A mic bubble over any keyboard, like Gboard. Tap it and talk, tap again to type the words into the "
                + "field; hold it to switch language; drag it anywhere. In Accessibility, open yapyap and turn it on. "
                + "Android will warn that it can see the screen: yapyap only looks for the text field you are in so it "
                + "can show the bubble and type into it, and nothing leaves the phone."));

        col.addView(step("Look"));
        preview = new Orb(this, 30, false);
        LinearLayout.LayoutParams pp = new LinearLayout.LayoutParams(dp(96), dp(96));
        pp.gravity = Gravity.CENTER_HORIZONTAL;
        col.addView(preview, pp);
        col.addView(label("Colour"));
        col.addView(choices(Orb.COLOR_NAMES, Orb.COLORS, "orb_color", Orb.colorChoice(this)));
        col.addView(label("Icon"));
        col.addView(choices(Orb.ICON_NAMES, null, "orb_icon", Orb.iconChoice(this)));
        col.addView(label("Bubble size"));
        col.addView(choices(YapBubble.SIZE_NAMES, null, "bubble_size", Models.prefs(this).getInt("bubble_size", 0)));
        col.addView(note("The bubble is see-through until you touch it, so it stays out of the way."));

        col.addView(step("Try it"));
        EditText tryIt = new EditText(this);
        tryIt.setHint("Tap here, switch to yapyap, tap the mic and talk");
        tryIt.setMinLines(3);
        tryIt.setGravity(Gravity.TOP);
        col.addView(tryIt);

        col.addView(step("History"));
        Switch keep = new Switch(this);
        keep.setText("Keep what I dictate on this phone");
        keep.setTextSize(15);
        keep.setTextColor(ink);
        keep.setChecked(History.on(this));
        keep.setOnCheckedChangeListener((b, on) -> History.setOn(this, on));
        col.addView(keep);
        TextView why = text("Saved only here, never sent or backed up. Password fields are never kept. Tap an entry to copy it, hold it to delete it.", 13, noteInk);
        why.setPadding(0, dp(4), 0, dp(8));
        col.addView(why);
        historyEmpty = text("Nothing yet. What you dictate shows up here.", 15, faint);
        col.addView(historyEmpty);
        historyList = new LinearLayout(this);
        historyList.setOrientation(LinearLayout.VERTICAL);
        col.addView(historyList);
        clearButton = button(v -> new AlertDialog.Builder(this)
                .setMessage("Delete everything in the history?")
                .setPositiveButton("Delete all", (d, w) -> {
                    History.clear(this);
                    refreshHistory();
                })
                .setNegativeButton("Cancel", null)
                .show());
        clearButton.setText("Clear history");
        clearButton.setTextColor(danger);
        clearButton.setBackgroundColor(Color.TRANSPARENT);
        col.addView(clearButton);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(bg);
        scroll.addView(col);
        // Android 15 draws apps under the status and gesture bars: keep the content clear of them.
        scroll.setOnApplyWindowInsetsListener((v, insets) -> {
            // The status bar inset goes on the scroll view so text scrolls out of sight below it.
            scroll.setPadding(0, insets.getSystemWindowInsetTop(), 0, 0);
            col.setPadding(dp(24), dp(28), dp(24), dp(32) + insets.getSystemWindowInsetBottom());
            int below = insets.getSystemWindowInsetBottom();
            // When a keyboard opens, scroll the field being typed into just above it.
            View focused = getCurrentFocus();
            if (focused instanceof EditText && focused.getParent() == col) {
                v.postDelayed(() -> {
                    int want = focused.getBottom() + dp(24) - (scroll.getHeight() - scroll.getPaddingTop() - below);
                    if (want > scroll.getScrollY()) scroll.smoothScrollTo(0, want);
                }, 150);
            }
            return insets;
        });
        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh();
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) refresh(); // back from the keyboard picker
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] perms, int[] results) {
        refresh();
    }

    private void refresh() {
        if (micButton == null) return;
        List<String> langs = Models.langs(this);
        StringBuilder names = new StringBuilder();
        for (String code : langs) names.append(names.length() == 0 ? "" : ", ").append(Models.name(code));
        langButton.setText(names + "   ▾");
        GradientDrawable outline = new GradientDrawable();
        outline.setCornerRadius(dp(10));
        outline.setStroke(dp(2), line);
        langButton.setBackground(outline);
        langButton.setTextColor(ink);

        boolean mic = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
        done(micButton, mic, "✓  Microphone allowed", "Allow the microphone");

        boolean ready = Models.allReady(this);
        if (!downloading) {
            long mb = Math.max(1, Models.missingAll(this) / 1_000_000);
            StringBuilder need = new StringBuilder();
            for (String code : langs) {
                if (!Models.ready(this, code)) need.append(need.length() == 0 ? "" : ", ").append(Models.name(code));
            }
            String all = langs.size() == 1 ? Models.name(langs.get(0)) + " is" : "All " + langs.size() + " languages are";
            done(downloadButton, ready, "✓  " + all + " ready", "Download " + need + " (" + mb + " MB, once)");
            downloadNote.setText(ready ? "" : "Languages that share a pack download it once. Wi-Fi is a good idea.");
        }

        boolean on = enabled();
        done(enableButton, on, "✓  yapyap keyboard is on", "Turn on the yapyap keyboard");
        switchButton.setText("Switch to yapyap now");
        GradientDrawable coral = new GradientDrawable();
        coral.setCornerRadius(dp(10));
        coral.setStroke(dp(2), accent());
        switchButton.setBackground(coral);
        switchButton.setTextColor(accent());
        switchButton.setVisibility(on ? View.VISIBLE : View.GONE);
        done(bubbleButton, YapBubble.on(this), "✓  Floating bubble is on", "Turn on the floating bubble");
        refreshHistory();
    }

    private void refreshHistory() {
        historyList.removeAllViews();
        List<History.Entry> all = History.all(this);
        historyEmpty.setVisibility(all.isEmpty() ? View.VISIBLE : View.GONE);
        clearButton.setVisibility(all.isEmpty() ? View.GONE : View.VISIBLE);
        int shown = 0;
        for (History.Entry e : all) {
            if (shown++ == 200) break;
            historyList.addView(entry(e));
        }
    }

    /** One past dictation: when, where and in which language, then the words. */
    private View entry(History.Entry e) {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(dp(14), dp(12), dp(14), dp(12));
        GradientDrawable fill = new GradientDrawable();
        fill.setColor(cardBg);
        fill.setCornerRadius(dp(12));
        card.setBackground(fill);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.bottomMargin = dp(8);
        card.setLayoutParams(p);

        String when = DateUtils.getRelativeDateTimeString(this, e.time, DateUtils.MINUTE_IN_MILLIS, DateUtils.WEEK_IN_MILLIS, 0).toString();
        StringBuilder meta = new StringBuilder(when);
        if (!e.app.isEmpty()) meta.append("  ·  ").append(e.app);
        meta.append("  ·  ").append(Models.name(e.lang));
        card.addView(text(meta.toString(), 12, faint));
        TextView words = text(e.text, 16, ink);
        words.setPadding(0, dp(4), 0, 0);
        card.addView(words);

        card.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            cm.setPrimaryClip(ClipData.newPlainText("yapyap", e.text));
            Toast.makeText(this, "Copied", Toast.LENGTH_SHORT).show();
        });
        card.setOnLongClickListener(v -> {
            new AlertDialog.Builder(this)
                    .setMessage("Delete this from the history?")
                    .setPositiveButton("Delete", (d, w) -> {
                        History.remove(this, e.time);
                        refreshHistory();
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
            return true;
        });
        return card;
    }

    /** The languages to dictate in: any number, at least one. The picked ones are listed first. */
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
        new AlertDialog.Builder(this)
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
                    refresh();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void download() {
        if (downloading) return;
        downloading = true;
        downloadButton.setEnabled(false);
        downloadButton.setText("Downloading…  0%");
        new Thread(() -> {
            String error = null;
            try {
                Models.fetchAll(this, p -> runOnUiThread(() -> downloadButton.setText("Downloading…  " + p + "%")));
            } catch (Exception e) {
                error = e.getMessage();
            }
            final String err = error;
            runOnUiThread(() -> {
                downloading = false;
                refresh();
                if (err != null) downloadNote.setText("Download failed: " + err);
            });
        }, "yapyap-download").start();
    }

    private boolean enabled() {
        for (InputMethodInfo i : imm().getEnabledInputMethodList()) {
            if (i.getPackageName().equals(getPackageName())) return true;
        }
        return false;
    }

    private InputMethodManager imm() {
        return (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
    }

    private TextView text(String s, float size, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setLineSpacing(0, 1.15f);
        return t;
    }

    /** The colour picked for the orb: the app's buttons and choices use it too. */
    private int accent() {
        return Orb.COLORS[Orb.colorChoice(this)];
    }

    private TextView label(String s) {
        TextView t = text(s, 14, soft);
        t.setPadding(0, dp(12), 0, dp(6));
        return t;
    }

    /** A row of choices saved as a number under {@code pref}; with {@code swatches}, each shows its colour. */
    private View choices(String[] names, int[] swatches, String pref, int current) {
        android.widget.HorizontalScrollView scroll = new android.widget.HorizontalScrollView(this);
        scroll.setHorizontalScrollBarEnabled(false);
        LinearLayout row = new LinearLayout(this);
        scroll.addView(row);
        TextView[] all = new TextView[names.length];
        for (int i = 0; i < names.length; i++) {
            final int pick = i;
            TextView c = text(names[i], 14, ink);
            c.setPadding(dp(14), dp(8), dp(14), dp(8));
            c.setGravity(Gravity.CENTER_VERTICAL);
            if (swatches != null) {
                GradientDrawable dot = new GradientDrawable();
                dot.setShape(GradientDrawable.OVAL);
                dot.setColor(swatches[i]);
                dot.setSize(dp(14), dp(14));
                c.setCompoundDrawablesRelativeWithIntrinsicBounds(dot, null, null, null);
                c.setCompoundDrawablePadding(dp(8));
            }
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2);
            p.rightMargin = dp(8);
            row.addView(c, p);
            all[i] = c;
            c.setOnClickListener(v -> {
                Models.prefs(this).edit().putInt(pref, pick).apply();
                v.performHapticFeedback(android.view.HapticFeedbackConstants.KEYBOARD_TAP);
                for (Runnable r : repaints) r.run();
                preview.applyLook();
                preview.pop();
                refresh(); // the buttons take the new colour too
            });
            chip(c, i == current);
        }
        repaints.add(() -> {
            int now = Models.prefs(this).getInt(pref, 0);
            for (int j = 0; j < all.length; j++) chip(all[j], j == now);
        });
        return scroll;
    }

    private void chip(TextView c, boolean on) {
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(18));
        if (on) bg.setColor(cardBg);
        bg.setStroke(dp(on ? 2 : 1), on ? accent() : line);
        c.setBackground(bg);
        c.setTypeface(on ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
    }

    private TextView note(String s) {
        TextView t = text(s, 13, noteInk);
        t.setPadding(0, dp(6), 0, 0);
        return t;
    }

    private TextView step(String s) {
        TextView t = text(s, 18, ink);
        t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setPadding(0, dp(28), 0, dp(8));
        return t;
    }

    private Button button(View.OnClickListener click) {
        Button b = new Button(this);
        b.setAllCaps(false);
        b.setTextSize(16);
        b.setOnClickListener(click);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.topMargin = dp(4);
        b.setLayoutParams(p);
        return b;
    }

    /** A step's button: green and inert once done, coral and tappable while not. */
    private void done(Button b, boolean ok, String yes, String no) {
        b.setText(ok ? yes : no);
        b.setEnabled(!ok);
        GradientDrawable fill = new GradientDrawable();
        fill.setCornerRadius(dp(10));
        fill.setColor(ok ? okBg : accent());
        b.setBackground(fill);
        b.setTextColor(ok ? okInk : Color.WHITE);
    }
}
