You yap, it types: press a key, talk, and the words land where you were typing. Speech recognition runs on your
computer with Telegram's TinyASR models; nothing is sent to the cloud.

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/REPO/main/install.sh | YAPYAP_VERSION=TAG sh
yapyap fetch   # downloads the speech model once (~34 MB)
```

Windows: download `yapyap-x86_64-pc-windows-msvc.zip` below and put `yapyap.exe` on your PATH.

tuios plugin (macOS and Linux):

```sh
tuios plugins install REPO@TAG
```

## Use

- `yapyap popup`: a small terminal popup with a live level meter and your words as you talk; Enter to finish,
  Esc to cancel. The text goes to the clipboard, or `--paste` pastes it, or `--print` prints it.
- `yapyap toggle`: no window. Run it once to start and again to stop; bind it to a window-manager key.
- `yapyap transcribe file.wav`: transcribe a recording.

On macOS, allow the microphone for your terminal the first time, and Accessibility if you use `--paste`. The
binaries are not signed with an Apple Developer ID: the install script avoids Gatekeeper, but a file downloaded in
a browser needs `xattr -d com.apple.quarantine yapyap` once.

## Files

One archive per OS and chip, and `checksums.txt` with their SHA-256 sums. Each archive holds the binary, the
licence (Apache-2.0), NOTICE and the README.

yapyap is an independent project, not made or endorsed by Telegram.
