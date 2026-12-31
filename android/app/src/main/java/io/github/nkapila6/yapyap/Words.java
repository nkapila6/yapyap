package io.github.nkapila6.yapyap;

import android.content.Context;
import java.util.ArrayList;
import java.util.List;

/**
 * Your own spellings, such as "yap yap" typed as "yapyap": kept as "heard=typed" lines. The typed side is also handed
 * to the recogniser as words to prefer, which helps with names.
 */
final class Words {
    private Words() {}

    static List<String[]> all(Context c) {
        List<String[]> out = new ArrayList<>();
        for (String line : Models.prefs(c).getString("words", "").split("\n")) {
            int eq = line.indexOf('=');
            if (eq > 0) out.add(new String[] {line.substring(0, eq).trim(), line.substring(eq + 1).trim()});
        }
        return out;
    }

    /** All of them as "heard=typed" lines, for {@link Engine#edit}. */
    static String lines(Context c) {
        return Models.prefs(c).getString("words", "");
    }

    /** The typed sides, one a line, for {@link Engine#phrases}. */
    static String typed(Context c) {
        StringBuilder b = new StringBuilder();
        for (String[] w : all(c)) b.append(w[1]).append('\n');
        return b.toString();
    }

    /** Adds or replaces the spelling for {@code heard}. */
    static void put(Context c, String heard, String typed) {
        heard = heard.trim().replace("=", " ").replace("\n", " ");
        typed = typed.trim().replace("\n", " ");
        if (heard.isEmpty() || typed.isEmpty()) return;
        StringBuilder b = new StringBuilder();
        for (String[] w : all(c)) {
            if (!w[0].equalsIgnoreCase(heard)) b.append(w[0]).append('=').append(w[1]).append('\n');
        }
        b.append(heard).append('=').append(typed).append('\n');
        Models.prefs(c).edit().putString("words", b.toString()).apply();
    }

    static void remove(Context c, String heard) {
        StringBuilder b = new StringBuilder();
        for (String[] w : all(c)) {
            if (!w[0].equalsIgnoreCase(heard)) b.append(w[0]).append('=').append(w[1]).append('\n');
        }
        Models.prefs(c).edit().putString("words", b.toString()).apply();
    }
}
