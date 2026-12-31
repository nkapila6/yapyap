package io.github.nkapila6.yapyap;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.List;

/** A row of the picked languages that are on the phone; tap one to dictate in it. Used by the keyboard and the bubble. */
final class LangChips extends HorizontalScrollView {
    interface Picked {
        void picked(String code);
    }

    private final LinearLayout row;
    private final Picked picked;
    private boolean locked;

    LangChips(Context c, Picked picked) {
        super(c);
        this.picked = picked;
        setHorizontalScrollBarEnabled(false);
        row = new LinearLayout(c);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER);
        addView(row, new LayoutParams(-2, -2));
        setFillViewport(true);
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    /** How many languages there are to pick from (a row of one is hidden by its owner). */
    int refresh() {
        row.removeAllViews();
        List<String> langs = Models.readyLangs(getContext());
        String now = Models.lang(getContext());
        for (String code : langs) row.addView(chip(code, code.equals(now)));
        return langs.size();
    }

    /** While dictating, the language cannot change: the chips dim and ignore taps. */
    void lock(boolean on) {
        locked = on;
        setAlpha(on ? 0.45f : 1f);
    }

    private TextView chip(String code, boolean on) {
        TextView t = new TextView(getContext());
        t.setText(Models.name(code));
        t.setTextSize(13);
        t.setTypeface(on ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
        t.setTextColor(on ? Color.WHITE : 0xFFE6E6EA);
        t.setGravity(Gravity.CENTER);
        t.setPadding(dp(12), dp(6), dp(12), dp(6));
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(16));
        if (on) bg.setColor(Orb.COLORS[Orb.colorChoice(getContext())]);
        else {
            bg.setColor(YapKeyboard.KEY);
            bg.setStroke(dp(1), 0xFF46464C);
        }
        t.setBackground(bg);
        t.setContentDescription("Dictate in " + Models.name(code) + (on ? ", selected" : ""));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2);
        p.setMargins(dp(3), 0, dp(3), 0);
        t.setLayoutParams(p);
        t.setOnClickListener(v -> {
            if (locked) return;
            v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            Models.setLang(getContext(), code);
            refresh();
            picked.picked(code);
        });
        return t;
    }
}
