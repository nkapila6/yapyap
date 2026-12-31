package io.github.nkapila6.yapyap;

import android.content.Context;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * What you dictated, kept on the phone only (the app's private storage, not backed up): one JSON line per dictation
 * in history.jsonl, the newest {@link #KEEP} kept. Nothing from password fields is ever written.
 */
final class History {
    static final int KEEP = 500;

    static final class Entry {
        final long time;
        final String lang, app, text;

        Entry(long time, String lang, String app, String text) {
            this.time = time;
            this.lang = lang;
            this.app = app;
            this.text = text;
        }
    }

    private History() {}

    private static File file(Context c) {
        return new File(c.getFilesDir(), "history.jsonl");
    }

    static boolean on(Context c) {
        return Models.prefs(c).getBoolean("history", true);
    }

    static void setOn(Context c, boolean on) {
        Models.prefs(c).edit().putBoolean("history", on).apply();
    }

    static synchronized void add(Context c, String lang, String app, String text) {
        if (!on(c) || text.isEmpty()) return;
        try {
            JSONObject o = new JSONObject();
            o.put("t", System.currentTimeMillis());
            o.put("lang", lang);
            o.put("app", app == null ? "" : app);
            o.put("text", text);
            try (FileOutputStream out = new FileOutputStream(file(c), true)) {
                out.write((o + "\n").getBytes(StandardCharsets.UTF_8));
            }
            trim(c);
        } catch (IOException | JSONException ignored) {
            // History is a convenience: failing to save it must never get in the way of typing.
        }
    }

    /** Newest first. */
    static synchronized List<Entry> all(Context c) {
        List<Entry> out = new ArrayList<>();
        for (String line : lines(c)) {
            try {
                JSONObject o = new JSONObject(line);
                out.add(new Entry(o.getLong("t"), o.optString("lang"), o.optString("app"), o.optString("text")));
            } catch (JSONException ignored) {
                // a damaged line: skip it
            }
        }
        Collections.reverse(out);
        return out;
    }

    static synchronized void remove(Context c, long time) {
        List<String> keep = new ArrayList<>();
        for (String line : lines(c)) {
            try {
                if (new JSONObject(line).getLong("t") == time) continue;
            } catch (JSONException ignored) {
                continue;
            }
            keep.add(line);
        }
        write(c, keep);
    }

    static synchronized void clear(Context c) {
        file(c).delete();
    }

    private static void trim(Context c) {
        List<String> l = lines(c);
        if (l.size() > KEEP + 50) write(c, l.subList(l.size() - KEEP, l.size()));
    }

    private static List<String> lines(Context c) {
        File f = file(c);
        if (!f.isFile()) return new ArrayList<>();
        try {
            List<String> l = new ArrayList<>();
            for (String s : Files.readAllLines(f.toPath(), StandardCharsets.UTF_8)) if (!s.isEmpty()) l.add(s);
            return l;
        } catch (IOException e) {
            return new ArrayList<>();
        }
    }

    private static void write(Context c, List<String> l) {
        File tmp = new File(c.getFilesDir(), "history.jsonl.part");
        try (FileOutputStream out = new FileOutputStream(tmp)) {
            for (String s : l) out.write((s + "\n").getBytes(StandardCharsets.UTF_8));
        } catch (IOException e) {
            return;
        }
        tmp.renameTo(file(c));
    }
}
