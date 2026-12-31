package io.github.nkapila6.yapyap;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Numbers about dictation for the Stats tab: how much, on which days, in which apps and languages, at what hour.
 * Only counts are kept, never the words, and they are kept even when the history is off. All of it stays on the phone.
 */
final class Stats {
    private static final int DAYS = 90;
    /** Typing on a phone runs about 40 words a minute, speaking about 150. */
    static final double TYPE_WPM = 40, SPEAK_WPM = 150;

    private Stats() {}

    private static SharedPreferences p(Context c) {
        return Models.prefs(c);
    }

    static synchronized void count(Context c, String text, String app, String lang) {
        String t = text.trim();
        if (t.isEmpty()) return;
        int words = t.split("\\s+").length;
        SharedPreferences p = p(c);
        Map<String, Long> days = map(p.getString("stat_days", ""));
        String today = day(Calendar.getInstance());
        days.put(today, days.getOrDefault(today, 0L) + words);
        // Keep the last 90 days.
        List<String> keys = new ArrayList<>(days.keySet());
        Collections.sort(keys);
        while (keys.size() > DAYS) days.remove(keys.remove(0));
        Map<String, Long> apps = map(p.getString("stat_apps", ""));
        if (app != null) app = app.replace(':', ' ').replace(',', ' ').trim();
        if (app != null && !app.isEmpty()) apps.put(app, apps.getOrDefault(app, 0L) + words);
        Map<String, Long> langs = map(p.getString("stat_langs", ""));
        langs.put(lang, langs.getOrDefault(lang, 0L) + words);
        long[] hours = hours(c);
        hours[Calendar.getInstance().get(Calendar.HOUR_OF_DAY)] += words;
        StringBuilder h = new StringBuilder();
        for (long n : hours) h.append(h.length() == 0 ? "" : ",").append(n);
        p.edit().putLong("stat_words", p.getLong("stat_words", 0) + words)
                .putLong("stat_dictations", p.getLong("stat_dictations", 0) + 1)
                .putLong("stat_longest", Math.max(p.getLong("stat_longest", 0), words))
                .putString("stat_days", join(days))
                .putString("stat_apps", join(apps))
                .putString("stat_langs", join(langs))
                .putString("stat_hours", h.toString())
                .apply();
    }

    static long words(Context c) {
        return p(c).getLong("stat_words", 0);
    }

    static long dictations(Context c) {
        return p(c).getLong("stat_dictations", 0);
    }

    static long longest(Context c) {
        return p(c).getLong("stat_longest", 0);
    }

    static long minutesSaved(Context c) {
        return Math.round(words(c) * (1 / TYPE_WPM - 1 / SPEAK_WPM));
    }

    /** Words on each of the last {@code n} days, oldest first, today last. */
    static long[] lastDays(Context c, int n) {
        Map<String, Long> days = map(p(c).getString("stat_days", ""));
        long[] out = new long[n];
        Calendar d = Calendar.getInstance();
        for (int i = n - 1; i >= 0; i--) {
            out[i] = days.getOrDefault(day(d), 0L);
            d.add(Calendar.DAY_OF_YEAR, -1);
        }
        return out;
    }

    /** Days in a row with any dictation, up to today (or yesterday, if today has none yet). */
    static int streak(Context c) {
        Map<String, Long> days = map(p(c).getString("stat_days", ""));
        Calendar d = Calendar.getInstance();
        if (!days.containsKey(day(d))) d.add(Calendar.DAY_OF_YEAR, -1);
        int n = 0;
        while (days.containsKey(day(d))) {
            n++;
            d.add(Calendar.DAY_OF_YEAR, -1);
        }
        return n;
    }

    static List<Map.Entry<String, Long>> apps(Context c) {
        return sorted(map(p(c).getString("stat_apps", "")));
    }

    static List<Map.Entry<String, Long>> langs(Context c) {
        return sorted(map(p(c).getString("stat_langs", "")));
    }

    static long[] hours(Context c) {
        long[] h = new long[24];
        String[] s = p(c).getString("stat_hours", "").split(",");
        for (int i = 0; i < 24 && i < s.length; i++) {
            try {
                h[i] = Long.parseLong(s[i]);
            } catch (NumberFormatException e) {
                h[i] = 0;
            }
        }
        return h;
    }

    private static String day(Calendar d) {
        return String.format(java.util.Locale.ROOT, "%04d%02d%02d", d.get(Calendar.YEAR), d.get(Calendar.MONTH) + 1,
                d.get(Calendar.DAY_OF_MONTH));
    }

    private static List<Map.Entry<String, Long>> sorted(Map<String, Long> m) {
        List<Map.Entry<String, Long>> l = new ArrayList<>(m.entrySet());
        l.sort((a, b) -> Long.compare(b.getValue(), a.getValue()));
        return l;
    }

    /** "key:n,key:n" to a map. Keys are package names, language codes or dates, which hold no ':' or ','. */
    private static Map<String, Long> map(String s) {
        Map<String, Long> m = new LinkedHashMap<>();
        for (String part : s.split(",")) {
            int i = part.lastIndexOf(':');
            if (i <= 0) continue;
            try {
                m.put(part.substring(0, i), Long.parseLong(part.substring(i + 1)));
            } catch (NumberFormatException ignored) {
                // skip a broken entry
            }
        }
        return m;
    }

    private static String join(Map<String, Long> m) {
        StringBuilder s = new StringBuilder();
        for (Map.Entry<String, Long> e : m.entrySet()) {
            s.append(s.length() == 0 ? "" : ",").append(e.getKey()).append(':').append(e.getValue());
        }
        return s.toString();
    }
}
