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
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.text.format.DateUtils;
import java.util.List;

/** Setup, once: the language, the microphone, the language pack, then turning the keyboard on. */
public class SetupActivity extends Activity {
    private static final int MIC = 1;

    private Button micButton, downloadButton, enableButton, switchButton;
    private LinearLayout historyList;
    private TextView historyEmpty;
    private Button clearButton;
    private TextView downloadNote;
    private boolean downloading;

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onCreate(Bundle saved) {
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
        head.addView(title);
        col.addView(head);
        col.addView(text("you yap, it types. Your voice is turned into words on this phone; nothing is sent anywhere.", 16, 0xFF444448));

        col.addView(step("1  Language"));
        Spinner langs = new Spinner(this);
        String[] names = new String[Packs.LANGS.length];
        int pick = 0;
        String lang = Models.lang(this);
        for (int i = 0; i < names.length; i++) {
            names[i] = Packs.LANGS[i][1];
            if (Packs.LANGS[i][0].equals(lang)) pick = i;
        }
        ArrayAdapter<String> adapter = new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item, names);
        langs.setAdapter(adapter);
        langs.setSelection(pick);
        langs.setOnItemSelectedListener(new AdapterView.OnItemSelectedListener() {
            @Override
            public void onItemSelected(AdapterView<?> parent, View view, int pos, long id) {
                Models.prefs(SetupActivity.this).edit().putString("lang", Packs.LANGS[pos][0]).apply();
                refresh();
            }

            @Override
            public void onNothingSelected(AdapterView<?> parent) {}
        });
        col.addView(langs);

        col.addView(step("2  Microphone"));
        micButton = button(v -> requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MIC));
        col.addView(micButton);

        col.addView(step("3  Language pack"));
        downloadButton = button(v -> download());
        col.addView(downloadButton);
        downloadNote = text("", 14, 0xFF6B6B70);
        col.addView(downloadNote);

        col.addView(step("4  Keyboard"));
        enableButton = button(v -> startActivity(new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)));
        col.addView(enableButton);
        switchButton = button(v -> imm().showInputMethodPicker());
        col.addView(switchButton);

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
        keep.setTextColor(0xFF1D1D1F);
        keep.setChecked(History.on(this));
        keep.setOnCheckedChangeListener((b, on) -> History.setOn(this, on));
        col.addView(keep);
        TextView why = text("Saved only here, never sent or backed up. Password fields are never kept. Tap an entry to copy it, hold it to delete it.", 13, 0xFF6B6B70);
        why.setPadding(0, dp(4), 0, dp(8));
        col.addView(why);
        historyEmpty = text("Nothing yet. What you dictate shows up here.", 15, 0xFF8A8A8F);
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
        clearButton.setTextColor(0xFFB3261E);
        clearButton.setBackgroundColor(Color.TRANSPARENT);
        col.addView(clearButton);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(Color.WHITE);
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
        String lang = Models.lang(this);
        boolean mic = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
        done(micButton, mic, "✓  Microphone allowed", "Allow the microphone");

        boolean ready = Models.ready(this, lang);
        if (!downloading) {
            long mb = Math.max(1, Models.missing(this, lang) / 1_000_000);
            done(downloadButton, ready, "✓  " + Models.name(lang) + " is ready", "Download " + Models.name(lang) + " (" + mb + " MB, once)");
            downloadNote.setText(ready ? "" : "Pack " + Models.pack(lang) + ". Wi-Fi is a good idea.");
        }

        boolean on = enabled();
        done(enableButton, on, "✓  yapyap keyboard is on", "Turn on the yapyap keyboard");
        switchButton.setText("Switch to yapyap now");
        GradientDrawable outline = new GradientDrawable();
        outline.setCornerRadius(dp(10));
        outline.setStroke(dp(2), YapKeyboard.CORAL);
        switchButton.setBackground(outline);
        switchButton.setTextColor(YapKeyboard.CORAL);
        switchButton.setVisibility(on ? View.VISIBLE : View.GONE);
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
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(0xFFF6F5F2);
        bg.setCornerRadius(dp(12));
        card.setBackground(bg);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.bottomMargin = dp(8);
        card.setLayoutParams(p);

        String when = DateUtils.getRelativeDateTimeString(this, e.time, DateUtils.MINUTE_IN_MILLIS, DateUtils.WEEK_IN_MILLIS, 0).toString();
        StringBuilder meta = new StringBuilder(when);
        if (!e.app.isEmpty()) meta.append("  ·  ").append(e.app);
        meta.append("  ·  ").append(Models.name(e.lang));
        card.addView(text(meta.toString(), 12, 0xFF8A8A8F));
        TextView words = text(e.text, 16, 0xFF1D1D1F);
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

    private void download() {
        if (downloading) return;
        downloading = true;
        String lang = Models.lang(this);
        downloadButton.setEnabled(false);
        downloadButton.setText("Downloading " + Models.name(lang) + "…  0%");
        new Thread(() -> {
            String error = null;
            try {
                Models.fetch(this, lang, p -> runOnUiThread(() -> downloadButton.setText("Downloading " + Models.name(lang) + "…  " + p + "%")));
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

    private TextView step(String s) {
        TextView t = text(s, 18, 0xFF1D1D1F);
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
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(10));
        bg.setColor(ok ? 0xFFE7F4EA : YapKeyboard.CORAL);
        b.setBackground(bg);
        b.setTextColor(ok ? 0xFF1E7B34 : Color.WHITE);
    }
}
