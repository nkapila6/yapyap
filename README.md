<p align="center"><img src="assets/logo.svg" width="112" alt="yapyap logo: two speech bubbles with sound bars"></p>

# yapyap

**You yap, it types.** Press a key, talk, and the words land where you were typing: your editor, your chat, or your
coding agent's prompt. Speech recognition runs on your machine with Telegram's open
[TinyASR](https://github.com/dkaraush/tinyasr) models (75 languages, 30-40 MB a pack). Nothing leaves your computer.

yapyap is one small binary for macOS, Linux and Windows, with plugins for [tuios](https://tuios.dev) and herdr, and an
early [Android keyboard](android/), all in this repo.

> yapyap is an independent project. It is not made or endorsed by Telegram. See [NOTICE](NOTICE).

## Three ways to use it

| Command | What you see | Where the words go |
|---|---|---|
| `yapyap popup` | A small terminal popup: a pulsing dot, a level meter and the words as you say them. Enter finishes, Esc cancels. | In tuios: typed into the pane you came from. Elsewhere: printed, and kept for `yapyap type`, which types them into the app you were in (`--copy` copies them, `--paste` pastes). |
| `yapyap toggle` | Nothing, or the tuios dock cell with the live words. Run it again to stop. | Typed straight into the field you were in (no clipboard), or into the tuios pane. |
| `yapyap transcribe FILE.wav` | | stdout |

The models for your languages (30-40 MB a pack) come from Hugging Face once, are checked against their SHA-256,
and stay on your computer. After that yapyap works offline.

## Install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/nkapila6/yapyap/main/install.sh | sh
```

It asks which languages you speak (say `hi en` for Hindi and English) and downloads only what those need.

The script picks the latest release for your OS and chip, checks it against the release's `checksums.txt`, and
puts `yapyap` in `~/.local/bin`. Set `YAPYAP_VERSION=v0.0.1` for a particular release, or `YAPYAP_INSTALL_DIR`
for another folder, and `YAPYAP_LANGUAGES="hi en"` to skip the question. `yapyap update` runs it again later and
keeps your languages. It is short; [read it](install.sh) before you pipe it to `sh`.

Windows: download `yapyap-x86_64-pc-windows-msvc.zip` from the
[latest release](https://github.com/nkapila6/yapyap/releases/latest) and put `yapyap.exe` on your PATH.

Linux binaries need the ALSA library at run time (`libasound2`), which most desktops
already have.

## Permissions

The install script runs `yapyap setup` once, which asks for what yapyap needs. Run it again any time something is
blocked; no system lets a program grant these to itself, so setup shows the system's own prompt or opens the page.

| System  | Microphone | Typing into other apps |
|---------|------------|------------------------|
| macOS   | Allow **yapyap** when asked (Privacy & Security > Microphone) | Switch on **yapyap** in Privacy & Security > Accessibility |
| Windows | "Let desktop apps access your microphone" in Settings > Privacy & security > Microphone | nothing needed |
| Linux   | nothing needed (check it is not muted) | install `wtype` (Wayland) or `xdotool` (X11) |

On macOS hotkeys run yapyap as `~/Applications/yapyap.app`, so the permissions belong to it and not to your window
manager. After `yapyap update` macOS may want Accessibility again: if typing stops, remove yapyap from that list with
− and run `yapyap setup`.

## Languages

```sh
yapyap languages          # all of them; * marks yours
yapyap languages hi en    # speak these, and download what they need
yapyap popup --lang en    # this language only, this once
```

With one language, recognition starts at once. With several, yapyap listens to the first second or two, works out
which of your languages it is (with TinyASR's language detector, 4 MB), and transcribes the rest in that one. Mixing
languages inside one sentence (Hinglish) goes to the language it hears most; TinyASR does not switch mid-sentence.

## A hotkey from your window manager

Bind one key to `yapyap toggle`: press it in any text field, talk, press it again, and the words are typed there. A
small card floats near the bottom of the screen with the live words while you talk; it never takes the keyboard, so
the words go into the field you were in. You also hear a sound when it starts and when it stops. Bind a second key to
`yapyap cancel` to throw a recording away. A key per language (`--lang en`, `--lang hi`) starts faster than having
yapyap work out the language.

Window managers start programs without your shell's `PATH`, so give the full path: `which yapyap` prints it (usually
`/Users/you/.local/bin/yapyap`).

[Rift](https://github.com/acsandmann/rift), in the key bindings of its config:

```toml
"Alt + 9" = { exec = ["/Users/you/.local/bin/yapyap", "toggle", "--lang", "en"] }
"Alt + 8" = { exec = ["/Users/you/.local/bin/yapyap", "toggle", "--lang", "hi"] }
"Alt + Shift + 9" = { exec = ["/Users/you/.local/bin/yapyap", "cancel"] }
```

[AeroSpace](https://github.com/nikitabobko/AeroSpace):

```toml
# ~/.aerospace.toml
[mode.main.binding]
alt-9 = 'exec-and-forget /Users/you/.local/bin/yapyap toggle --lang en'
alt-8 = 'exec-and-forget /Users/you/.local/bin/yapyap toggle --lang hi'
alt-shift-9 = 'exec-and-forget /Users/you/.local/bin/yapyap cancel'
```

On macOS the hotkey runs yapyap as `~/Applications/yapyap.app`, so the microphone and typing permissions are
yapyap's own (see Permissions). Errors from a hotkey show as a notification and go to `yapyap.log` in the state folder
(`yapyap config` prints where). On Linux the card needs X11 (or XWayland); on pure Wayland you get the sounds and a
notification instead.

`yapyap popup --window` still works if you prefer the terminal popup in its own window (Enter types, Esc cancels).

## tuios

```sh
tuios plugins install nkapila6/yapyap
```

The plugin uses the yapyap on your computer (and installs it if there is none), so it shares your languages and
models. It adds:

- **Dictate (start / stop)**: run it from the palette or a key; the floating card shows your live words (and the
  dock a red dot) while you talk; run it again and the words are typed into the focused pane, without pressing Enter, so you can read them first.
- **Dictate in a popup**: the popup, as a tuios popup.
- A microphone cell in the dock; click it to start or stop.

Bind keys in tuios's `config.toml`:

```toml
[[keybindings.command]]
key = "prefix+alt+v"
type = "plugin_action"
command = "nkapila6.yapyap.toggle"
description = "Dictate"

# or the popup, with any yapyap on PATH
[[keybindings.command]]
key = "alt+v"
type = "popup"
command = "yapyap popup"
width = 72
height = 10
```

tuios runs native plugins on Linux and macOS today.

## herdr

```sh
herdr plugin install nkapila6/yapyap/plugins/herdr
```

The plugin runs the yapyap on your PATH (install it first), and puts the words straight into the pane with
`herdr pane send-text`, without pressing Enter. It adds three actions:

- **Dictate (start / stop)** (`nkapila6.yapyap.toggle`): a floating card shows the live words; run it again and the
  words go into the pane you started in.
- **Dictate in a popup** (`nkapila6.yapyap.popup`): the popup, as a herdr popup; Enter puts the words in your pane.
- **Dictate: cancel** (`nkapila6.yapyap.cancel`).

Bind keys in herdr's `config.toml` (`~/.config/herdr/`, or `%APPDATA%\herdr\` on Windows), then run
`herdr server reload-config`:

```toml
[[keys.command]]
key = "prefix+v"
type = "plugin_action"
command = "nkapila6.yapyap.toggle"
description = "Dictate"

[[keys.command]]
key = "prefix+shift+v"
type = "plugin_action"
command = "nkapila6.yapyap.popup"
description = "Dictate in a popup"
```

Check that the keys are free in your herdr config first. `herdr plugin log list --plugin nkapila6.yapyap` shows
what went wrong if nothing happens.

## Android

An early app with two ways to dictate in any app: a keyboard with one big mic key, or a floating bubble over the
keyboard you already use. Your words appear as you talk, in any of the languages you pick, and switching between them
is one tap. The same TinyASR models run on the phone. Download `yapyap-android.apk` from the
[latest release](https://github.com/nkapila6/yapyap/releases/latest), open yapyap, and follow its setup steps.
More in [android/README.md](android/README.md).

<p>
  <img src="assets/android/setup.png" alt="yapyap setup: three languages, microphone, language packs, keyboard and bubble, all done" width="200">
  <img src="assets/android/keyboard.png" alt="The yapyap keyboard under a message field, with English, Hindi and Spanish to pick from" width="200">
  <img src="assets/android/bubble.png" alt="The floating bubble over Gboard, listening, with the words in a card above it" width="200">
  <img src="assets/android/bubble-languages.png" alt="Holding the bubble to pick the language" width="200">
</p>

## Settings

`yapyap config` prints where the file lives. Every key is optional:

```toml
languages = ["hi", "en"]     # `yapyap languages` lists the codes
hotwords = ["tuios", "Claude"]  # names it should prefer
device = ""                  # part of a microphone's name; `yapyap devices` lists them
max_seconds = 300
submit = false               # tuios: true sends the words to the agent at once
target = "start"             # tuios: "stop" types into the pane focused when you stop
```

## What is where

| Folder | What |
|---|---|
| [core/](core/) | The speech core both apps share: the model table, the languages, the transcript |
| [desktop/](desktop/) | The `yapyap` app for macOS, Windows and Linux: commands, the terminal popup and the floating card ([ui/](desktop/src/ui/)), tuios and herdr support ([integrations/](desktop/src/integrations/)) |
| [android/](android/) | The Android keyboard: the app ([app/](android/app/)) and its Rust layer ([jni/](android/jni/)) |
| [plugins/](plugins/) | The tuios and herdr plugins (`tuios-plugin.toml` stays at the top, where tuios looks for it) |
| [install.sh](install.sh) | The installer for macOS and Linux |

## Dependencies

Two crates: `tinyasr` (the recogniser, which has none of its own) and `cpal` (the microphone). Downloads use the
system's `curl`; gzip, SHA-256, WAV and the config are read by a few hundred lines of code in [desktop/src/util.rs](desktop/src/util.rs)
and [desktop/src/config.rs](desktop/src/config.rs). `cargo build --no-default-features` leaves out the microphone (and `cpal`)
for a build that only transcribes files.

To build it yourself: `cargo build --release` at the top (it builds `desktop/`) (on Linux the microphone needs `libasound2-dev` or `alsa-lib-devel`).

## License

Apache-2.0. TinyASR's library and models are Apache-2.0 too; see [NOTICE](NOTICE) for their attribution.
