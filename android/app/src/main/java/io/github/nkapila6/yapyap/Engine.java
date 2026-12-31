package io.github.nkapila6.yapyap;

/** TinyASR, in libyapyap.so (android/rust). Call it from one thread at a time. */
final class Engine {
    static {
        System.loadLibrary("yapyap");
    }

    private Engine() {}

    /** Loads a pack and the voice detector. 0 when it fails; {@link #error} says why. */
    static native long load(String asr, String vad, int threads);

    static native String error();

    /** Starts a dictation in {@code lang}, such as "en". */
    static native boolean start(long engine, String lang);

    /** Feeds {@code n} samples of 16 kHz mono audio; answers the words so far. */
    static native String push(long engine, float[] pcm, int n);

    /** Ends the dictation; answers the final words. */
    static native String finish(long engine);

    static native void free(long engine);
}
