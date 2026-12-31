package io.github.nkapila6.yapyap;

import android.content.Context;
import android.content.SharedPreferences;
import java.io.File;
import java.io.FileOutputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import java.util.zip.GZIPInputStream;

/** The chosen language, and the model files for it: where they live and fetching them (once). */
final class Models {
    static final String VAD = "silero_vad.onnx";
    private static final String BASE = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/";

    interface Progress {
        void at(int percent);
    }

    private Models() {}

    static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("yapyap", Context.MODE_PRIVATE);
    }

    /** The language to dictate in: the one picked in setup, else the phone's language when TinyASR has it, else English. */
    static String lang(Context c) {
        String saved = prefs(c).getString("lang", null);
        if (saved != null && row(saved) != null) return saved;
        String phone = Locale.getDefault().getLanguage();
        return row(phone) != null ? phone : "en";
    }

    static String[] row(String code) {
        for (String[] r : Packs.LANGS) if (r[0].equals(code)) return r;
        return null;
    }

    static String name(String code) {
        String[] r = row(code);
        return r == null ? code : r[1];
    }

    static String pack(String code) {
        String[] r = row(code);
        return r == null ? "en-es-it-pt" : r[2];
    }

    static File dir(Context c) {
        return new File(c.getFilesDir(), "models");
    }

    static File file(Context c, String name) {
        return new File(dir(c), name);
    }

    static boolean ready(Context c, String code) {
        return file(c, VAD).isFile() && file(c, pack(code) + ".tzf").isFile();
    }

    /** Download size of the language's files that are still missing, in bytes. */
    static long missing(Context c, String code) {
        long n = 0;
        for (String f : new String[] {VAD, pack(code) + ".tzf"}) if (!file(c, f).isFile()) n += (Long) info(f)[1];
        return n;
    }

    private static Object[] info(String name) {
        for (Object[] f : Packs.FILES) if (f[0].equals(name)) return f;
        throw new IllegalArgumentException("no model file " + name);
    }

    /** Fetches what the language needs. Runs on a background thread. */
    static void fetch(Context c, String code, Progress p) throws IOException {
        String[] names = {VAD, pack(code) + ".tzf"};
        long total = missing(c, code), before = 0;
        for (String n : names) {
            if (file(c, n).isFile()) continue;
            long size = (Long) info(n)[1];
            final long done = before;
            fetchOne(c, n, got -> p.at((int) Math.min(99, (done + got) * 100 / Math.max(1, total))));
            before += size;
        }
        p.at(100);
    }

    private interface Bytes {
        void got(long n);
    }

    /** Downloads name.gz, checks its SHA-256 against the table, unpacks it next to the others. */
    private static void fetchOne(Context c, String name, Bytes progress) throws IOException {
        Object[] f = info(name);
        File dir = dir(c);
        if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("cannot make " + dir);
        File part = new File(dir, name + ".part");
        MessageDigest sha;
        try {
            sha = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IOException(e);
        }
        HttpURLConnection http = (HttpURLConnection) new URL(BASE + name + ".gz").openConnection();
        http.setConnectTimeout(20000);
        http.setReadTimeout(30000);
        try {
            if (http.getResponseCode() != 200) throw new IOException(name + ": HTTP " + http.getResponseCode());
            long[] count = {0};
            InputStream raw = new FilterInputStream(http.getInputStream()) {
                @Override
                public int read(byte[] b, int off, int len) throws IOException {
                    int n = super.read(b, off, len);
                    if (n > 0) progress.got(count[0] += n);
                    return n;
                }
            };
            try (InputStream in = new GZIPInputStream(new DigestInputStream(raw, sha), 1 << 16);
                    FileOutputStream out = new FileOutputStream(part)) {
                byte[] buf = new byte[1 << 16];
                for (int n; (n = in.read(buf)) > 0; ) out.write(buf, 0, n);
                out.getFD().sync();
            }
        } finally {
            http.disconnect();
        }
        StringBuilder hex = new StringBuilder();
        for (byte b : sha.digest()) hex.append(String.format("%02x", b));
        if (!hex.toString().equals(f[2])) {
            part.delete();
            throw new IOException(name + ": the download is damaged (SHA-256 did not match). Try again.");
        }
        if (!part.renameTo(file(c, name))) throw new IOException("cannot save " + name);
    }
}
