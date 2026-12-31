# yapyap for Android

Two ways to dictate in any app, both recognising speech on the phone with the same TinyASR models as the desktop app.
Nothing is sent anywhere; the internet is only used to download your languages once.

- **The keyboard**: one big mic key. Tap it and talk; your words show up in the text field as you speak and are written
  in when you tap again.
- **The floating bubble** (optional): a mic over the keyboard you already use, such as Gboard. Tap it and talk, and a
  card above it shows the words as they come; tap again and they are typed into the field. Drag it to either side.

Pick as many languages as you speak. Switch between them with the chips on the keyboard, or by holding the bubble.

Early: version 0.0.1, and it has not yet been tried on many phones.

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
| [jni/](jni/) | TinyASR behind six JNI functions (`load`, `start`, `push`, `finish`, `free`, `error`) | `tinyasr` and the shared [core](../core/); the JNI calls are written by hand |
| [app/](app/) | The keyboard (an `InputMethodService`), the bubble (an `AccessibilityService` with its own overlay), the setup screen, the model download | the Android SDK only, no libraries |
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
