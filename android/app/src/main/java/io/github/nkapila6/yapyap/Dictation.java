package io.github.nkapila6.yapyap;

import android.content.Context;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.Handler;
import android.os.Looper;

/**
 * Records the microphone at 16 kHz, feeds TinyASR, and reports the words on the main thread. The engine stays loaded
 * between dictations, so only the first one waits for the model. Dictations run one after another, never at once.
 */
final class Dictation {
    interface Listener {
        /** The model is loading (first dictation only). */
        void loading();

        /** Recording; the words so far (may change). */
        void words(String text);

        /** Stopped; the final words (empty when nothing was heard). */
        void done(String text);

        void failed(String why);

        /** How loud the microphone is, about ten times a second while recording (root mean square of the samples). */
        default void level(float rms) {}

        /** The dictation was only "scratch that": take back the one before. */
        default void undone() {
            done("");
        }
    }

    /** One dictation's switches. */
    private static final class Run {
        volatile boolean on = true, cancelled;
    }

    private static final int RATE = 16000;
    private static final Object LOCK = new Object();
    private static long engine;
    private static String enginePack;

    private final Handler main = new Handler(Looper.getMainLooper());
    private volatile Run current;

    boolean running() {
        Run r = current;
        return r != null && r.on;
    }

    void start(Context ctx, Listener l) {
        if (running()) return;
        Context c = ctx.getApplicationContext();
        String lang = Models.lang(c);
        Run r = new Run();
        current = r;
        new Thread(() -> run(r, c, lang, l), "yapyap-dictation").start();
    }

    /** Stops and delivers the final words. */
    void stop() {
        Run r = current;
        if (r != null) r.on = false;
    }

    /** Stops and drops the words. */
    void cancel() {
        Run r = current;
        if (r != null) {
            r.cancelled = true;
            r.on = false;
        }
    }

    private void run(Run r, Context c, String lang, Listener l) {
        AudioRecord rec = null;
        synchronized (LOCK) {
            try {
                if (!r.on) return;
                if (!Models.ready(c, lang)) {
                    fail(r, l, "Open yapyap to download " + Models.name(lang) + " first.");
                    return;
                }
                String pack = Models.pack(lang);
                if (engine == 0 || !pack.equals(enginePack)) {
                    post(r, l::loading);
                    if (engine != 0) Engine.free(engine);
                    engine = Engine.load(Models.file(c, pack + ".tzf").getPath(), Models.file(c, Models.VAD).getPath(),
                            Math.min(4, Runtime.getRuntime().availableProcessors()));
                    enginePack = engine == 0 ? null : pack;
                    if (engine == 0) {
                        fail(r, l, "Could not load the model: " + Engine.error());
                        return;
                    }
                }
                Engine.phrases(engine, Words.typed(c));
                if (!Engine.start(engine, lang)) {
                    fail(r, l, Engine.error());
                    return;
                }
                int min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_FLOAT);
                rec = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, AudioFormat.CHANNEL_IN_MONO,
                        AudioFormat.ENCODING_PCM_FLOAT, Math.max(min, RATE * 4));
                if (rec.getState() != AudioRecord.STATE_INITIALIZED) {
                    fail(r, l, "The microphone is busy or not allowed.");
                    return;
                }
                rec.startRecording();
                post(r, () -> l.words(""));
                float[] buf = new float[RATE / 10];
                String last = "";
                while (r.on) {
                    int n = rec.read(buf, 0, buf.length, AudioRecord.READ_BLOCKING);
                    if (n <= 0) continue;
                    double sum = 0;
                    for (int i = 0; i < n; i++) sum += buf[i] * buf[i];
                    final float rms = (float) Math.sqrt(sum / n);
                    post(r, () -> l.level(rms));
                    String text = Engine.push(engine, buf, n);
                    if (text != null && !text.equals(last)) {
                        last = text;
                        final String t = text;
                        post(r, () -> l.words(t));
                    }
                }
                rec.stop();
                String fin = Engine.finish(engine);
                String edited = Engine.edit(fin == null ? "" : fin, Words.lines(c));
                if (edited == null) edited = fin == null ? "" : fin;
                if (edited.startsWith("\u0001")) {
                    post(r, l::undone);
                } else {
                    final String t = edited;
                    post(r, () -> l.done(t));
                }
            } catch (SecurityException e) {
                fail(r, l, "Open yapyap to allow the microphone.");
            } catch (RuntimeException e) {
                fail(r, l, String.valueOf(e.getMessage()));
            } finally {
                if (rec != null) rec.release();
                r.on = false;
            }
        }
    }

    /** Runs {@code what} on the main thread unless the dictation was cancelled by then. */
    private void post(Run r, Runnable what) {
        main.post(() -> {
            if (!r.cancelled) what.run();
        });
    }

    private void fail(Run r, Listener l, String why) {
        r.on = false;
        post(r, () -> l.failed(why));
    }
}
