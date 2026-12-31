# yapyap for Android

Two ways to dictate in any app, both recognising speech on the phone with the same TinyASR models as the desktop app.
Nothing is sent anywhere; the internet is only used to download your languages once.

- **The keyboard**: a big voice orb. Tap it and talk; your words show up in the text field as you speak and are written
  in when you tap again. Or hold it while you talk and let go to finish. Turn on **Full keyboard** in Settings for
  letters (tap or swipe across them), numbers, symbols and emoji under the orb.
- **The floating bubble** (optional): a small orb over the keyboard you already use, such as Gboard. Tap it and talk,
  and a card above it shows the words as they come; tap again and they are typed into the field. Drag it to either side.
  Hold it to pick a language, or turn on **Hold to talk** to talk while you hold it. A Quick Settings tile hides and shows it.

Pick as many languages as you speak. Switch between them with the chips on the keyboard, or by holding the bubble.

While you talk, "new line", "new paragraph", "full stop", "comma", "question mark" and the like become the marks
themselves, and "scratch that" takes back the last sentence. A dictation you did not mean can be taken back with the
**Undo** pill that shows on the keyboard for a few seconds. **Your words** in Settings fixes names it hears wrong
("yap yap" → "yapyap").

The app itself has a Home page with your totals and a field to try things in, **Stats** (streak, words, minutes saved,
the last 14 days, your languages and hours), **History** (search it, tap to copy, swipe to delete; stays on the phone)
and **Settings**: the orb's animation (pulse, ripple, waveform, aura, ring or calm), its colour and icon, the bubble's
size and see-through, and a dark or light look.

Early, and it has not yet been tried on many phones.

## Install

1. Download `yapyap-android.apk` from the [latest release](https://github.com/nkapila6/yapyap/releases/latest) and
   open it (Android asks you to allow installs from your browser or file manager once).
2. Open **yapyap** and go through the steps: pick your languages, allow the microphone, download the packs (30-40 MB
   each; languages that share a pack download it once), turn on the keyboard.
3. In any text field, switch to yapyap (the keyboard icon in the navigation bar, or 🌐 on your keyboard), tap the mic
   and talk. 🌐 on yapyap takes you back to your usual keyboard; hold it to pick one.
4. For the bubble, step 5 opens Accessibility: tap **yapyap floating bubble** and turn it on. Android warns that it can
   see the screen and act on it. That is what lets it know a text field has focus and type into it; it does not read
   anything else, and nothing leaves the phone. The bubble hides while the yapyap keyboard is up, since that has its
   own mic.

Android 8 or newer, on an ARM64 phone (nearly all of them) or an x86_64 emulator.

## How it is built

| Part | What | Dependencies |
|---|---|---|
| [jni/](jni/) | TinyASR and the shared voice commands behind a few JNI functions (`load`, `start`, `push`, `finish`, `phrases`, `edit`, ...) | `tinyasr` and the shared [core](../core/); the JNI calls are written by hand |
| [app/](app/) | The keyboard (an `InputMethodService`) with its swipe decoder ([Swipe.java](app/src/main/java/io/github/nkapila6/yapyap/Swipe.java), using a list of about 1,500 common words), the bubble (an `AccessibilityService` with its own overlay) and its Quick Settings tile, the app's pages, the model download | the Android SDK only, no libraries |
| [scripts/packs.mjs](scripts/packs.mjs) | Writes `Packs.java` from the model and language tables in [core](../core/) | |

CI builds `libyapyap.so` for arm64-v8a and x86_64 with the NDK, then the APK with Gradle, and attaches it to the
release. To build it yourself you need the Android SDK and NDK, Java 17, Gradle and Rust:

```sh
rustup target add aarch64-linux-android
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/<host>/bin/aarch64-linux-android26-clang
cargo build --release -p yapyap-android --target aarch64-linux-android
mkdir -p android/app/src/main/jniLibs/arm64-v8a
cp target/aarch64-linux-android/release/libyapyap.so android/app/src/main/jniLibs/arm64-v8a/
gradle -p android assembleRelease
```

Release APKs are signed with the key in the repository secrets `YAPYAP_KEYSTORE_B64`, `YAPYAP_KEYSTORE_PASSWORD`,
`YAPYAP_KEY_ALIAS` and `YAPYAP_KEY_PASSWORD` when they are set. Without them each build gets a throwaway debug key,
and a new APK only installs after the old one is uninstalled.

## Next

- Telling the languages apart by ear (tinylid), as on the desktop, instead of switching by hand.
