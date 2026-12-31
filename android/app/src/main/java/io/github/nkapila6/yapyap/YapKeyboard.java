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
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The yapyap keyboard: a big mic key. Tap it and talk; the words appear in the field as you speak (underlined, still
 * changing) and are written in for good when you tap again. Above it, the picked languages to switch between; below it:
 * switch keyboard, space, delete, enter.
 */
public class YapKeyboard extends InputMethodService implements Dictation.Listener {
    static final int CORAL = 0xFFE24B4A, BG = 0xFF1E1E20, KEY = 0xFF2C2C30, DIM = 0xFF9A9AA0;

    private final Dictation dictation = new Dictation();
    private final Handler main = new Handler(Looper.getMainLooper());
    private TextView status;
    private LangChips chips;
    private ImageView mic;
    private GradientDrawable micBg;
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

    @Override
    public View onCreateInputView() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);
        root.setPadding(dp(10), dp(10), dp(10), dp(8));

        status = new TextView(this);
        status.setTextColor(CORAL);
        status.setTypeface(Typeface.DEFAULT_BOLD);
        status.setTextSize(14);
        status.setGravity(Gravity.CENTER);
        status.setSingleLine(true);
        status.setEllipsize(TextUtils.TruncateAt.END);
        root.addView(status, new LinearLayout.LayoutParams(-1, -2));

        // With more than one language picked, a row to switch between them.
        chips = new LangChips(this, code -> idle());
        LinearLayout.LayoutParams cp = new LinearLayout.LayoutParams(-1, -2);
        cp.topMargin = dp(8);
        root.addView(chips, cp);

        mic = new ImageView(this);
        micBg = new GradientDrawable();
        micBg.setShape(GradientDrawable.OVAL);
        micBg.setColor(CORAL);
        mic.setBackground(micBg);
        mic.setImageResource(R.drawable.ic_mic);
        mic.setScaleType(ImageView.ScaleType.CENTER);
        mic.setContentDescription("Dictate");
        mic.setOnClickListener(v -> {
            v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            toggle();
        });
        LinearLayout.LayoutParams mp = new LinearLayout.LayoutParams(dp(92), dp(92));
        mp.gravity = Gravity.CENTER_HORIZONTAL;
        mp.topMargin = dp(12);
        mp.bottomMargin = dp(14);
        root.addView(mic, mp);

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.addView(key("🌐", 1, v -> nextKeyboard(), v -> {
            imm().showInputMethodPicker();
            return true;
        }));
        row.addView(key("space", 4, v -> type(" "), null));
        TextView del = key("⌫", 1.4f, null, null);
        repeat(del, this::backspace);
        row.addView(del);
        row.addView(key("⏎", 1.4f, v -> enter(), null));
        root.addView(row, new LinearLayout.LayoutParams(-1, dp(50)));

        idle();
        // Android 15 draws keyboards under the navigation bar, where the system puts its own
        // hide and switch buttons: keep the keys above it.
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            v.setPadding(dp(10), dp(10), dp(10), dp(8) + insets.getSystemWindowInsetBottom());
            return insets;
        });
        return root;
    }

    private TextView key(String label, float weight, View.OnClickListener click, View.OnLongClickListener longClick) {
        TextView k = new TextView(this);
        k.setText(label);
        k.setTextColor(Color.WHITE);
        k.setTextSize(label.length() > 2 ? 15 : 20);
        k.setGravity(Gravity.CENTER);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(KEY);
        bg.setCornerRadius(dp(8));
        k.setBackground(bg);
        if (click != null) {
            k.setOnClickListener(v -> {
                v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                click.onClick(v);
            });
        }
        if (longClick != null) k.setOnLongClickListener(longClick);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, weight);
        p.setMargins(dp(3), 0, dp(3), 0);
        k.setLayoutParams(p);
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
        if (status != null) status.setText(s);
    }

    private void idle() {
        started = 0;
        if (chips != null) {
            chips.setVisibility(chips.refresh() > 1 ? View.VISIBLE : View.GONE);
            chips.lock(false);
        }
        if (mic != null) {
            mic.setImageResource(R.drawable.ic_mic);
            micBg.setColor(CORAL);
        }
        if (!allowed()) setStatus("Tap to allow the microphone");
        else if (!Models.ready(this, Models.lang(this))) setStatus("Tap to download " + Models.name(Models.lang(this)));
        else setStatus("yapyap   tap and talk");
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
            mic.setImageResource(R.drawable.ic_mic);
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
        dictation.start(this, this);
    }

    // ---- Dictation.Listener (main thread) ----

    @Override
    public void loading() {
        setStatus("● loading " + Models.name(Models.lang(this)) + ", keep talking in a moment…");
    }

    @Override
    public void words(String text) {
        if (started == 0) {
            started = SystemClock.elapsedRealtime();
            mic.setImageResource(R.drawable.ic_stop);
            micBg.setColor(0xFFB83A39);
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
        if (text.isEmpty()) setStatus("heard nothing, tap and talk");
        else if (!secret) History.add(this, Models.lang(this), app, text);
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
        InputConnection ic = getCurrentInputConnection();
        if (ic != null) ic.commitText(s, 1);
    }

    private void backspace() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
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
