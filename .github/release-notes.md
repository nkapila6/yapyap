You yap, it types: press a key, talk, and the words land where you were typing. Speech recognition runs on your
computer with Telegram's TinyASR models; nothing is sent to the cloud.

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/REPO/main/install.sh | YAPYAP_VERSION=TAG sh
```

It asks which languages you speak (`hi en` for Hindi and English, any of 75) and downloads only their models
(30-40 MB a pack). `yapyap update` installs a newer release later.

Windows: download `yapyap-x86_64-pc-windows-msvc.zip` below and put `yapyap.exe` on your PATH.

tuios plugin (macOS and Linux):

```sh
tuios plugins install REPO@TAG
```

The plugin uses the yapyap on your computer, and installs it if there is none.

Android (early): download `yapyap-android.apk` below, open yapyap and follow its setup. It adds a keyboard with a
mic key, and an optional floating mic bubble over your usual keyboard; both work in any app, in as many languages
as you pick.

## Use

- `yapyap popup`: a small terminal popup with a live level meter and your words as you talk; Enter to finish,
  Esc to cancel. `yapyap type` then types the words into the app you were in.
- `yapyap toggle`: no window. Run it once to start and again to stop: the words are typed into the field you were in.
  Bind it to a window-manager key.
- `yapyap transcribe file.wav`: transcribe a recording.
- `yapyap languages hi en`: change your languages. With several, each recording works out which one you speak.

On macOS, allow the microphone for your terminal the first time, and Accessibility so yapyap can type the words for you. The
binaries are not signed with an Apple Developer ID: the install script avoids Gatekeeper, but a file downloaded in
a browser needs `xattr -d com.apple.quarantine yapyap` once.

## Files

One archive per OS and chip, `yapyap-android.apk`, and `checksums.txt` with their SHA-256 sums. Each archive holds the binary, the
licence (Apache-2.0), NOTICE and the README.

yapyap is an independent project, not made or endorsed by Telegram.
