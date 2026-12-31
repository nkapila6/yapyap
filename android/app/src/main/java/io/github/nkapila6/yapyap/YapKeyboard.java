package io.github.nkapila6.yapyap;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.inputmethodservice.InputMethodService;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.text.InputType;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The yapyap keyboard: the voice orb. Tap it and talk; the words appear in the field as you speak (underlined, still
 * changing) and are written in for good when you tap again. Above it, the picked languages; beside it, cursor keys for a
 * quick fix. For more, a plain letters page, numbers and symbols, and emoji, with no prediction or autocorrect.
 */
public class YapKeyboard extends InputMethodService implements Dictation.Listener {
    static final int CORAL = 0xFFE24B4A, BG = 0xFF1E1E20, KEY = 0xFF2C2C30, DIM = 0xFF9A9AA0;

    private final Dictation dictation = new Dictation();
    private final Handler main = new Handler(Looper.getMainLooper());
    private TextView status;
    /** "Undo" for a few seconds after a dictation is typed; what it would take back. */
    private TextView undoChip;
    private String lastTyped;
    private final Runnable hideUndo = () -> showUndo(false);
    /** The orb is held down: push-to-talk, finish when it is let go. */
    private boolean held;
    /** Swipe typing: the layer over the letters, the word it last typed, and the chips with the next guesses. */
    private Swipe swipe;
    private String lastSwiped;
    private LinearLayout guesses;
    private LangChips chips;
    private Orb mic;
    private long started;
    private String prefix = "";
    private boolean composing;
    /** The length of a placeholder the field holds as text, which the first words replace; 0 when there is none. */
    private int placeholder;
    /** Where this dictation is going: the app (for the history), and whether it is a password field (never logged). */
    private String app = "";
    private boolean secret;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (!dictation.running() || started == 0) return;
            long s = (SystemClock.elapsedRealtime() - started) / 1000;
            setStatus(String.format("● listening  %d:%02d   %s", s / 60, s % 60, Models.name(Models.lang(YapKeyboard.this))));
            main.postDelayed(this, 250);
        }
    };

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    /** The pages in the middle of the keyboard: the orb, letters, numbers and symbols, emoji. */
    private static final int VOICE = 0, LETTERS = 1, SYMBOLS = 2, EMOJI = 3;
    private static final String[] LETTER_ROWS = {"qwertyuiop", "asdfghjkl", "zxcvbnm"};
    private static final String[][] SYMBOL_ROWS = {
        {"1", "2", "3", "4", "5", "6", "7", "8", "9", "0"},
        {"@", "#", "₹", "_", "&", "-", "+", "(", ")", "/"},
        {"*", "\"", "'", ":", ";", "!", "?", "%", "=", "…"},
    };
    private static final String[] EMOJIS = {
        "😂", "❤️", "😍", "🤣", "😊", "🙏", "😭", "😘", "👍", "😅", "👏", "😁", "🔥", "🥰", "💔", "😢",
        "🤔", "😆", "🙄", "💪", "😉", "👌", "🤗", "😔", "😎", "😇", "🎉", "✨", "🤷", "😱", "😌", "🙌",
        "😋", "🙂", "🤩", "😄", "😀", "💯", "🙈", "😒", "🤭", "😜", "👀", "😴", "😬", "🙃", "🥺", "😈",
        "🤦", "✅", "❌", "👋", "🤝", "🥳", "😳", "😡", "🤯", "💀", "👑", "⭐", "☕", "🍕", "🎂", "🚀",
    };
    /** Letter keys, function keys, and either when pressed. */
    private static final int FN = 0xFF38383E, PRESSED = 0xFF4A4A52, INK = 0xFFE6E6EA;

    private android.widget.FrameLayout middle;
    private final View[] pages = new View[4];
    private int page = VOICE;
    private final java.util.List<TextView> letterKeys = new java.util.ArrayList<>();
    private boolean shift, caps;
    private long shiftTapped;
    private View abcKey, voiceKey, emojiKey;
    private TextView numKey;
    private View enterKey;

    @Override
    public View onCreateInputView() {
        letterKeys.clear();
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);
        root.setPadding(dp(6), dp(6), dp(6), dp(6));

        // Top: what is happening, and the button to switch to another keyboard.
        android.widget.FrameLayout top = new android.widget.FrameLayout(this);
        status = new TextView(this);
        status.setTextColor(DIM);
        status.setTextSize(13);
        status.setGravity(Gravity.CENTER);
        status.setSingleLine(true);
        status.setEllipsize(TextUtils.TruncateAt.END);
        status.setPadding(dp(44), 0, dp(44), 0);
        top.addView(status, new android.widget.FrameLayout.LayoutParams(-1, dp(34), Gravity.CENTER));
        undoChip = new TextView(this);
        undoChip.setText("↶  Undo");
        undoChip.setTextSize(13);
        undoChip.setTypeface(android.graphics.Typeface.create("sans-serif-medium", android.graphics.Typeface.NORMAL));
        undoChip.setGravity(Gravity.CENTER);
        undoChip.setPadding(dp(14), 0, dp(14), 0);
        undoChip.setContentDescription("Undo the last dictation");
        undoChip.setVisibility(View.GONE);
        undoChip.setOnClickListener(v -> {
            v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            undoLast();
        });
        top.addView(undoChip, new android.widget.FrameLayout.LayoutParams(-2, dp(28), Gravity.CENTER));
        guesses = new LinearLayout(this);
        guesses.setGravity(Gravity.CENTER);
        guesses.setVisibility(View.GONE);
        top.addView(guesses, new android.widget.FrameLayout.LayoutParams(-2, dp(30), Gravity.CENTER));
        View emoji = emojiKey = icon(R.drawable.ic_emoji, "Emoji", v -> setPage(page == EMOJI ? VOICE : EMOJI));
        top.addView(emoji, new android.widget.FrameLayout.LayoutParams(dp(40), dp(34), Gravity.START | Gravity.CENTER_VERTICAL));
        View other = icon(R.drawable.ic_kb_switch, "Switch keyboard", v -> nextKeyboard());
        other.setOnLongClickListener(v -> {
            imm().showInputMethodPicker();
            return true;
        });
        top.addView(other, new android.widget.FrameLayout.LayoutParams(dp(40), dp(34), Gravity.END | Gravity.CENTER_VERTICAL));
        root.addView(top, new LinearLayout.LayoutParams(-1, dp(34)));

        // With more than one language picked, a row to switch between them.
        chips = new LangChips(this, code -> idle());
        LinearLayout.LayoutParams cp = new LinearLayout.LayoutParams(-2, -2);
        cp.gravity = Gravity.CENTER_HORIZONTAL;
        cp.topMargin = dp(2);
        root.addView(chips, cp);

        middle = new android.widget.FrameLayout(this);
        pages[VOICE] = voicePage();
        swipe = new Swipe(this, keysPage(null), letterKeys, this::swiped);
        swipe.setColor(accent());
        pages[LETTERS] = swipe;
        pages[SYMBOLS] = keysPage(SYMBOL_ROWS);
        pages[EMOJI] = emojiPage();
        for (View p : pages) middle.addView(p, new android.widget.FrameLayout.LayoutParams(-1, -1));
        LinearLayout.LayoutParams mp = new LinearLayout.LayoutParams(-1, dp(176));
        mp.topMargin = dp(4);
        root.addView(middle, mp);

        // Bottom, on every page: voice or letters, numbers, comma, space, full stop, delete, enter.
        LinearLayout bottom = row();
        abcKey = key("ABC", 1.3f, FN, v -> setPage(LETTERS));
        voiceKey = iconKey(R.drawable.ic_wave, "Dictate", 1.3f, v -> setPage(VOICE));
        bottom.addView(abcKey);
        bottom.addView(voiceKey);
        numKey = key("123", 1.2f, FN, v -> setPage(page == SYMBOLS ? LETTERS : SYMBOLS));
        bottom.addView(numKey);
        bottom.addView(key(",", 1, FN, v -> typeKey(",")));
        bottom.addView(key("space", 3.4f, KEY, v -> typeKey(" ")));
        bottom.addView(key(".", 1, FN, v -> typeKey(".")));
        View del = iconKey(R.drawable.ic_backspace, "Delete", 1.3f, null);
        repeat(del, this::backspace);
        bottom.addView(del);
        enterKey = iconKey(R.drawable.ic_return, "Enter", 1.5f, v -> enter());
        bottom.addView(enterKey);
        LinearLayout.LayoutParams bp = new LinearLayout.LayoutParams(-1, dp(48));
        bp.topMargin = dp(6);
        root.addView(bottom, bp);

        setPage(VOICE);
        idle();
        // Android 15 draws keyboards under the navigation bar, where the system puts its own
        // hide and switch buttons: keep the keys above it.
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(dp(6), dp(6), dp(6), dp(6) + insets.getSystemWindowInsetBottom());
            return insets;
        });
        return root;
    }

    /** The orb, with keys on either side to move the cursor for a quick fix. */
    private View voicePage() {
        LinearLayout p = new LinearLayout(this);
        p.setGravity(Gravity.CENTER);
        View left = round(R.drawable.ic_left, "Cursor left");
        repeat(left, () -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_LEFT));
        p.addView(left, new LinearLayout.LayoutParams(dp(52), dp(52)));
        mic = new Orb(this, 46, false);
        mic.setContentDescription("Dictate");
        mic.setOnClickListener(v -> {
            v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            toggle();
        });
        // Hold the orb to talk, let go to finish.
        mic.setOnLongClickListener(v -> {
            if (dictation.running()) return false;
            held = true;
            v.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            toggle();
            if (dictation.running()) setStatus("● listening, let go to finish");
            return true;
        });
        mic.setOnTouchListener((v, e) -> {
            int a = e.getActionMasked();
            if (held && (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL)) {
                held = false;
                if (dictation.running()) toggle();
            }
            return false;
        });
        LinearLayout.LayoutParams op = new LinearLayout.LayoutParams(dp(156), dp(156));
        op.leftMargin = op.rightMargin = dp(18);
        p.addView(mic, op);
        View right = round(R.drawable.ic_right, "Cursor right");
        repeat(right, () -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DPAD_RIGHT));
        p.addView(right, new LinearLayout.LayoutParams(dp(52), dp(52)));
        return p;
    }

    /** Three rows of keys: the letters (with shift) when {@code rows} is null, else those rows. */
    private View keysPage(String[][] rows) {
        LinearLayout p = new LinearLayout(this);
        p.setOrientation(LinearLayout.VERTICAL);
        for (int r = 0; r < 3; r++) {
            LinearLayout row = row();
            String[] keys = rows != null ? rows[r] : LETTER_ROWS[r].split("");
            if (rows == null && r == 1) row.addView(space(0.5f));
            if (rows == null && r == 2) {
                View s = iconKey(R.drawable.ic_shift, "Shift", 1.5f, v -> tapShift());
                row.addView(s);
            }
            for (String k : keys) {
                TextView t = key(k, 1, KEY, v -> typeKey(((TextView) v).getText().toString()));
                t.setTextSize(20);
                if (rows == null) letterKeys.add(t);
                row.addView(t);
            }
            if (rows == null && r == 1) row.addView(space(0.5f));
            if (rows == null && r == 2) row.addView(key("'", 1.5f, FN, v -> typeKey("'")));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, 0, 1);
            lp.topMargin = lp.bottomMargin = dp(3);
            p.addView(row, lp);
        }
        return p;
    }

    private View emojiPage() {
        android.widget.ScrollView s = new android.widget.ScrollView(this);
        s.setVerticalScrollBarEnabled(false);
        LinearLayout p = new LinearLayout(this);
        p.setOrientation(LinearLayout.VERTICAL);
        for (int i = 0; i < EMOJIS.length; i += 8) {
            LinearLayout row = row();
            for (int j = i; j < i + 8 && j < EMOJIS.length; j++) {
                TextView t = key(EMOJIS[j], 1, 0, v -> typeKey(((TextView) v).getText().toString()));
                t.setTextSize(24);
                row.addView(t);
            }
            p.addView(row, new LinearLayout.LayoutParams(-1, dp(46)));
        }
        s.addView(p);
        return s;
    }

    /** With the full keyboard off, the keyboard is the orb alone: no letters, numbers or emoji. */
    static boolean full(android.content.Context c) {
        return Models.prefs(c).getBoolean("full_keyboard", true);
    }

    private void setPage(int p) {
        boolean all = full(this);
        if (!all) p = VOICE;
        boolean changed = p != page;
        page = p;
        for (int i = 0; i < pages.length; i++) {
            View v = pages[i];
            if (i == p) {
                if (changed && v.getVisibility() != View.VISIBLE) {
                    // The new page fades up and settles; quick enough not to slow typing down.
                    v.setAlpha(0f);
                    v.setTranslationY(dp(6));
                    v.animate().alpha(1f).translationY(0).setDuration(160)
                            .setInterpolator(new android.view.animation.DecelerateInterpolator(2f)).start();
                }
                v.setVisibility(View.VISIBLE);
            } else {
                v.animate().cancel();
                v.setVisibility(View.GONE);
            }
        }
        abcKey.setVisibility(all && p == VOICE ? View.VISIBLE : View.GONE);
        voiceKey.setVisibility(p == VOICE ? View.GONE : View.VISIBLE);
        numKey.setVisibility(all ? View.VISIBLE : View.GONE);
        emojiKey.setVisibility(all ? View.VISIBLE : View.INVISIBLE);
        numKey.setText(p == SYMBOLS ? "ABC" : "123");
        if (chips != null && chips.getVisibility() != View.GONE) chips.setVisibility(p == VOICE ? View.VISIBLE : View.INVISIBLE);
        if (p == LETTERS) followField();
    }

    /** A swiped word: typed with a space before it when it follows another word, in the shift the keys show. */
    private void swiped(String word, java.util.List<String> others) {
        if (dictation.running()) return;
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        String w = cased(word);
        CharSequence before = ic.getTextBeforeCursor(1, 0);
        String pre = before != null && before.length() > 0 && !Character.isWhitespace(before.charAt(0)) ? " " : "";
        ic.commitText(pre + w, 1);
        lastTyped = null;
        showUndo(false);
        lastSwiped = w;
        swipe.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
        showGuesses(others);
        if (shift && !caps) setShift(false, false);
    }

    private String cased(String w) {
        if (caps) return w.toUpperCase();
        if (shift && !w.isEmpty()) return Character.toUpperCase(w.charAt(0)) + w.substring(1);
        return w.equals("i") || w.startsWith("i'") ? "I" + w.substring(1) : w;
    }

    /** The next guesses for the last swipe; tapping one puts it in the swiped word's place. */
    private void showGuesses(java.util.List<String> others) {
        guesses.removeAllViews();
        if (others.isEmpty() || lastSwiped == null) {
            hideGuesses();
            return;
        }
        boolean upper = Character.isUpperCase(lastSwiped.charAt(0));
        for (String o : others) {
            String alt = caps ? o.toUpperCase() : upper ? Character.toUpperCase(o.charAt(0)) + o.substring(1) : cased(o);
            TextView t = new TextView(this);
            t.setText(alt);
            t.setTextSize(14);
            t.setTextColor(INK);
            t.setGravity(Gravity.CENTER);
            t.setPadding(dp(14), 0, dp(14), 0);
            android.graphics.drawable.GradientDrawable bg = new android.graphics.drawable.GradientDrawable();
            bg.setCornerRadius(dp(15));
            bg.setColor(FN);
            t.setBackground(bg);
            t.setOnClickListener(v -> {
                InputConnection ic = getCurrentInputConnection();
                String last = lastSwiped;
                if (ic == null || last == null) return;
                CharSequence b = ic.getTextBeforeCursor(last.length(), 0);
                if (b != null && b.toString().equals(last)) {
                    ic.deleteSurroundingText(last.length(), 0);
                    ic.commitText(alt, 1);
                    lastSwiped = alt;
                }
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                hideGuesses();
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-2, dp(30));
            lp.leftMargin = lp.rightMargin = dp(3);
            guesses.addView(t, lp);
        }
        status.animate().alpha(0f).setDuration(100).start();
        guesses.setVisibility(View.VISIBLE);
        guesses.setAlpha(0f);
        guesses.setTranslationY(dp(4));
        guesses.animate().alpha(1f).translationY(0).setDuration(180)
                .setInterpolator(new android.view.animation.DecelerateInterpolator(2.2f)).start();
    }

    private void hideGuesses() {
        if (guesses == null || guesses.getVisibility() != View.VISIBLE) return;
        guesses.animate().alpha(0f).setDuration(120).withEndAction(() -> guesses.setVisibility(View.GONE)).start();
        status.animate().alpha(1f).setDuration(120).start();
    }

    private void typeKey(String s) {
        if (dictation.running()) return; // the words are still coming in
        // A letter right after a swiped word joins it; anything else (space, punctuation) ends the guesses.
        hideGuesses();
        lastSwiped = null;
        type(s);
        if (page == LETTERS && shift && !caps) setShift(false, false);
        followField();
    }

    /** Capitals where the field wants them: at the start, and after a full stop. */
    private void followField() {
        if (page != LETTERS || caps) return;
        InputConnection ic = getCurrentInputConnection();
        EditorInfo ei = getCurrentInputEditorInfo();
        boolean want = ic != null && ei != null && ic.getCursorCapsMode(ei.inputType) != 0;
        if (want != shift) setShift(want, false);
    }

    /** Tap for one capital, tap twice quickly for all capitals. */
    private void tapShift() {
        long now = SystemClock.uptimeMillis();
        if (caps) setShift(false, false);
        else if (shift && now - shiftTapped < 350) setShift(true, true);
        else setShift(!shift, false);
        shiftTapped = now;
    }

    private void setShift(boolean on, boolean lock) {
        shift = on;
        caps = lock;
        for (TextView t : letterKeys) {
            String s = t.getText().toString();
            t.setText(on ? s.toUpperCase() : s.toLowerCase());
        }
    }

    private LinearLayout row() {
        LinearLayout r = new LinearLayout(this);
        r.setOrientation(LinearLayout.HORIZONTAL);
        return r;
    }

    private View space(float weight) {
        View v = new View(this);
        v.setLayoutParams(new LinearLayout.LayoutParams(0, -1, weight));
        return v;
    }

    /** A rounded key's background, lighter while pressed. */
    private android.graphics.drawable.Drawable keyBg(int color) {
        android.graphics.drawable.StateListDrawable s = new android.graphics.drawable.StateListDrawable();
        s.addState(new int[] {android.R.attr.state_pressed}, fill(color == FN || color == KEY ? PRESSED : darker(color), dp(9)));
        s.addState(new int[0], fill(color, dp(9)));
        return s;
    }

    /** The colour picked for the orb, which the enter key and the status line share. */
    private int accent() {
        return Orb.COLORS[Orb.colorChoice(this)];
    }

    private static int darker(int c) {
        return Color.rgb(Color.red(c) * 4 / 5, Color.green(c) * 4 / 5, Color.blue(c) * 4 / 5);
    }

    private GradientDrawable fill(int color, float radius) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(radius);
        return g;
    }

    private TextView key(String label, float weight, int color, View.OnClickListener click) {
        TextView k = new TextView(this);
        k.setText(label);
        k.setTextColor(INK);
        k.setTextSize(label.length() > 1 ? 14 : 18);
        k.setGravity(Gravity.CENTER);
        if (color != 0) k.setBackground(keyBg(color));
        if (click != null) {
            k.setOnClickListener(v -> {
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                click.onClick(v);
            });
        }
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, weight);
        p.setMargins(dp(3), 0, dp(3), 0);
        k.setLayoutParams(p);
        return k;
    }

    private android.widget.ImageView iconKey(int res, String what, float weight, View.OnClickListener click) {
        android.widget.ImageView k = icon(res, what, click);
        k.setBackground(keyBg(FN));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, weight);
        p.setMargins(dp(3), 0, dp(3), 0);
        k.setLayoutParams(p);
        return k;
    }

    /** A bare icon button. */
    private android.widget.ImageView icon(int res, String what, View.OnClickListener click) {
        android.widget.ImageView k = new android.widget.ImageView(this);
        k.setImageResource(res);
        k.setScaleType(android.widget.ImageView.ScaleType.CENTER);
        k.setContentDescription(what);
        if (click != null) {
            k.setOnClickListener(v -> {
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                click.onClick(v);
            });
        }
        return k;
    }

    /** A round, quiet key beside the orb. */
    private View round(int res, String what) {
        android.widget.ImageView k = icon(res, what, null);
        android.graphics.drawable.StateListDrawable s = new android.graphics.drawable.StateListDrawable();
        GradientDrawable on = new GradientDrawable();
        on.setShape(GradientDrawable.OVAL);
        on.setColor(PRESSED);
        GradientDrawable off = new GradientDrawable();
        off.setShape(GradientDrawable.OVAL);
        off.setColor(KEY);
        s.addState(new int[] {android.R.attr.state_pressed}, on);
        s.addState(new int[0], off);
        k.setBackground(s);
        return k;
    }

    /** Runs {@code what} on press, then again and again while the key is held. */
    private void repeat(View v, Runnable what) {
        Runnable[] again = new Runnable[1];
        again[0] = () -> {
            what.run();
            main.postDelayed(again[0], 60);
        };
        v.setOnTouchListener((view, e) -> {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                    what.run();
                    main.postDelayed(again[0], 400);
                    return true;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_CANCEL:
                    main.removeCallbacks(again[0]);
                    return true;
                default:
                    return true;
            }
        });
    }

    private InputMethodManager imm() {
        return (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
    }

    private void setStatus(String s) {
        if (status == null) return;
        status.setText(s);
        status.setTextColor(s.startsWith("●") ? accent() : DIM);
    }

    private void idle() {
        started = 0;
        if (chips != null) {
            chips.setVisibility(chips.refresh() > 1 ? (page == VOICE ? View.VISIBLE : View.INVISIBLE) : View.GONE);
            chips.lock(false);
        }
        if (mic != null) {
            mic.setIcon(R.drawable.ic_mic);
            mic.setState(Orb.IDLE);
        }
        if (!allowed()) setStatus("Tap to allow the microphone");
        else if (!Models.ready(this, Models.lang(this))) setStatus("Tap to download " + Models.name(Models.lang(this)));
        else setStatus("Tap and talk");
    }

    private boolean allowed() {
        return checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
    }

    private void openSetup() {
        Intent i = new Intent(this, SetupActivity.class);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        startActivity(i);
    }

    private void toggle() {
        if (dictation.running()) {
            dictation.stop();
            setStatus("● finishing…");
            mic.setIcon(R.drawable.ic_mic);
            mic.setState(Orb.FINISHING);
            return;
        }
        if (!allowed() || !Models.ready(this, Models.lang(this))) {
            openSetup();
            return;
        }
        InputConnection ic = getCurrentInputConnection();
        EditorInfo ei = getCurrentInputEditorInfo();
        placeholder = placeholderLength(ic, ei);
        CharSequence before = ic == null || placeholder > 0 ? null : ic.getTextBeforeCursor(1, 0);
        prefix = before != null && before.length() > 0 && !Character.isWhitespace(before.charAt(0)) ? " " : "";
        secret = ei != null && isPassword(ei.inputType);
        app = ei == null ? "" : appName(ei.packageName);
        composing = false;
        chips.lock(true);
        showUndo(false);
        dictation.start(this, this);
    }

    // ---- Dictation.Listener (main thread) ----

    @Override
    public void loading() {
        setStatus("● loading " + Models.name(Models.lang(this)) + ", keep talking in a moment…");
        if (mic != null) mic.setState(Orb.LOADING);
    }

    @Override
    public void words(String text) {
        if (started == 0) {
            started = SystemClock.elapsedRealtime();
            mic.setIcon(R.drawable.ic_stop);
            mic.setState(Orb.LISTENING);
            mic.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
            main.post(tick);
        }
        InputConnection ic = getCurrentInputConnection();
        if (ic == null || text.isEmpty()) return;
        if (placeholder > 0) {
            // The field holds only its placeholder: the words replace it.
            ic.setComposingRegion(0, placeholder);
            placeholder = 0;
        }
        ic.setComposingText(prefix + text, 1);
        composing = true;
    }

    @Override
    public void done(String text) {
        InputConnection ic = getCurrentInputConnection();
        if (ic != null) {
            if (text.isEmpty()) {
                if (composing) ic.setComposingText("", 1);
            } else {
                ic.setComposingText(prefix + text, 1);
            }
            ic.finishComposingText();
        }
        composing = false;
        idle();
        if (!text.isEmpty() && mic != null) {
            mic.pop();
            mic.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        }
        if (text.isEmpty()) setStatus("heard nothing, tap and talk");
        else {
            lastTyped = prefix + text;
            showUndo(true);
            if (!secret) History.add(this, Models.lang(this), app, text);
        }
        Stats.count(this, text, app, Models.lang(this));
    }

    /** "Scratch that" on its own: drop what this dictation showed, and take back the one before. */
    @Override
    public void undone() {
        InputConnection ic = getCurrentInputConnection();
        if (ic != null && composing) {
            ic.setComposingText("", 1);
            ic.finishComposingText();
        }
        composing = false;
        idle();
        if (!undoLast()) setStatus("nothing to take back");
    }

    /** Takes back the last dictation if it is still right before the cursor. */
    private boolean undoLast() {
        showUndo(false);
        InputConnection ic = getCurrentInputConnection();
        String t = lastTyped;
        lastTyped = null;
        if (ic == null || t == null || t.isEmpty()) return false;
        CharSequence before = ic.getTextBeforeCursor(t.length(), 0);
        if (before == null || !before.toString().equals(t)) {
            setStatus("the words have changed, nothing taken back");
            return false;
        }
        ic.deleteSurroundingText(t.length(), 0);
        setStatus("taken back");
        return true;
    }

    private void showUndo(boolean on) {
        if (undoChip == null) return;
        main.removeCallbacks(hideUndo);
        if (on) {
            android.graphics.drawable.GradientDrawable bg = new android.graphics.drawable.GradientDrawable();
            bg.setCornerRadius(dp(14));
            bg.setColor((accent() & 0x00FFFFFF) | 0x33000000);
            undoChip.setBackground(bg);
            undoChip.setTextColor(accent());
            status.animate().alpha(0f).setDuration(120).start();
            undoChip.setVisibility(View.VISIBLE);
            undoChip.setAlpha(0f);
            undoChip.setScaleX(0.9f);
            undoChip.setScaleY(0.9f);
            undoChip.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(220)
                    .setInterpolator(new android.view.animation.OvershootInterpolator(1.6f)).start();
            main.postDelayed(hideUndo, 6000);
        } else if (undoChip.getVisibility() == View.VISIBLE) {
            undoChip.animate().alpha(0f).setDuration(160).withEndAction(() -> undoChip.setVisibility(View.GONE)).start();
            status.animate().alpha(1f).setDuration(160).start();
        }
    }

    @Override
    public void level(float rms) {
        if (mic != null) mic.level(rms);
    }

    @Override
    public void failed(String why) {
        InputConnection ic = getCurrentInputConnection();
        if (ic != null && composing) ic.finishComposingText();
        composing = false;
        idle();
        setStatus(why);
    }

    /**
     * The length of the field's text when that text is only its placeholder, or 0. Some apps, WhatsApp among them, put
     * the placeholder ("Message") in the field as real text.
     */
    private static int placeholderLength(InputConnection ic, EditorInfo ei) {
        if (ic == null || ei == null || ei.hintText == null) return 0;
        android.view.inputmethod.ExtractedText et = ic.getExtractedText(new android.view.inputmethod.ExtractedTextRequest(), 0);
        if (et == null || et.text == null || et.text.length() == 0) return 0;
        String t = et.text.toString();
        return t.trim().equalsIgnoreCase(ei.hintText.toString().trim()) ? t.length() : 0;
    }

    private static boolean isPassword(int type) {
        int cls = type & InputType.TYPE_MASK_CLASS, var = type & InputType.TYPE_MASK_VARIATION;
        return (cls == InputType.TYPE_CLASS_TEXT && (var == InputType.TYPE_TEXT_VARIATION_PASSWORD
                        || var == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
                        || var == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD))
                || (cls == InputType.TYPE_CLASS_NUMBER && var == InputType.TYPE_NUMBER_VARIATION_PASSWORD);
    }

    /** The app's name as the launcher shows it, or its package name when Android does not let us see it. */
    private String appName(String pkg) {
        if (pkg == null) return "";
        try {
            PackageManager pm = getPackageManager();
            return pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            return pkg;
        }
    }

    // ---- the other keys ----

    private void type(String s) {
        lastTyped = null;
        showUndo(false);
        InputConnection ic = getCurrentInputConnection();
        if (ic != null) ic.commitText(s, 1);
    }

    private void backspace() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        // Right after a swipe, delete takes back the whole word, as other keyboards do.
        String last = lastSwiped;
        lastSwiped = null;
        hideGuesses();
        if (last != null) {
            CharSequence b = ic.getTextBeforeCursor(last.length() + 1, 0);
            if (b != null && b.toString().endsWith(last)) {
                boolean space = b.length() > last.length() && b.charAt(0) == ' ';
                ic.deleteSurroundingText(last.length() + (space ? 1 : 0), 0);
                return;
            }
        }
        CharSequence sel = ic.getSelectedText(0);
        if (sel != null && sel.length() > 0) ic.commitText("", 1);
        else sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL);
    }

    private void enter() {
        EditorInfo ei = getCurrentInputEditorInfo();
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        int action = ei == null ? EditorInfo.IME_ACTION_NONE : ei.imeOptions & EditorInfo.IME_MASK_ACTION;
        boolean noAction = ei == null || (ei.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0;
        if (!noAction && action != EditorInfo.IME_ACTION_NONE && action != EditorInfo.IME_ACTION_UNSPECIFIED) {
            ic.performEditorAction(action);
        } else {
            sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER);
        }
    }

    private void nextKeyboard() {
        boolean switched = Build.VERSION.SDK_INT >= 28
                ? switchToNextInputMethod(false)
                : imm().switchToNextInputMethod(getWindow().getWindow().getAttributes().token, false);
        if (!switched) imm().showInputMethodPicker();
    }

    // ---- lifecycle ----

    @Override
    public void onStartInputView(EditorInfo info, boolean restarting) {
        super.onStartInputView(info, restarting);
        if (enterKey != null) enterKey.setBackground(keyBg(accent()));
        if (abcKey != null) setPage(page); // the full keyboard may have been turned on or off
        if (page == LETTERS) followField();
        if (!dictation.running()) idle();
    }

    @Override
    public void onFinishInputView(boolean finishingInput) {
        // Leaving the field: stop listening, keep the words heard so far in this field, and type nothing into the next.
        if (dictation.running()) {
            dictation.cancel();
            InputConnection ic = getCurrentInputConnection();
            if (ic != null && composing) ic.finishComposingText();
            composing = false;
            idle();
        }
        main.removeCallbacks(tick);
        super.onFinishInputView(finishingInput);
    }
}
