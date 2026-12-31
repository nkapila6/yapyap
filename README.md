<p align="center"><img src="assets/logo.svg" width="112" alt="yapyap logo: two speech bubbles with sound bars"></p>

# yapyap

**You yap, it types.** Press a key, talk, and the words land where you were typing: your editor, your chat, or your
coding agent's prompt. Speech recognition runs on your machine with Telegram's open
[TinyASR](https://github.com/dkaraush/tinyasr) models (75 languages, 30-40 MB a pack). Nothing leaves your computer.

yapyap is one small binary for macOS, Linux and Windows, with a [tuios](https://tuios.dev) plugin in the same repo.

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

Bind one key to `yapyap toggle`: press it in any text field, talk, press it again, and the words are typed there. No
window opens. On macOS you hear a sound and see a notification when it starts listening, and a second sound when it
stops. A key per language (`--lang en`, `--lang hi`) starts faster than having yapyap work out the language.

Window managers start programs without your shell's `PATH`, so give the full path: `which yapyap` prints it (usually
`/Users/you/.local/bin/yapyap`).

[Rift](https://github.com/acsandmann/rift), in the key bindings of its config:

```toml
"Alt + 9" = { exec = ["/Users/you/.local/bin/yapyap", "toggle", "--lang", "en"] }
"Alt + 8" = { exec = ["/Users/you/.local/bin/yapyap", "toggle", "--lang", "hi"] }
```

[AeroSpace](https://github.com/nikitabobko/AeroSpace):

```toml
# ~/.aerospace.toml
[mode.main.binding]
alt-9 = 'exec-and-forget /Users/you/.local/bin/yapyap toggle --lang en'
alt-8 = 'exec-and-forget /Users/you/.local/bin/yapyap toggle --lang hi'
```

To see the words while you talk, use `yapyap popup --window`: it remembers the app you are in, opens the popup in a
small Ghostty window, and when you press Enter goes back to that app and types the words into its field. They are on
the clipboard too. `--terminal=kitty` (or WezTerm, Alacritty) uses another terminal.

```toml
# Rift
"Alt + Shift + 9" = { exec = ["/Users/you/.local/bin/yapyap", "popup", "--window"] }

# AeroSpace
alt-shift-9 = 'exec-and-forget /Users/you/.local/bin/yapyap popup --window'

[[on-window-detected]]
if.window-title-regex-substring = 'yapyap'
run = 'layout floating'
```

In Rift, add a rule that floats windows titled `yapyap`. Errors from a hotkey show as a notification and go to
`yapyap.log` in the state folder (`yapyap config` prints where).

On macOS, allow the microphone the first time, for the app that runs yapyap (Rift or AeroSpace for a hotkey, your
terminal otherwise). Typing the words needs Accessibility for that same app, which a window manager already has
(System Settings > Privacy & Security).

## tuios

```sh
tuios plugins install nkapila6/yapyap
```

The plugin uses the yapyap on your computer (and installs it if there is none), so it shares your languages and
models. It adds:

- **Dictate (start / stop)**: run it from the palette or a key; the dock shows a red dot and the last words while you
  talk; run it again and the words are typed into the focused pane, without pressing Enter, so you can read them first.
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
herdr plugin install nkapila6/yapyap/herdr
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

## Dependencies

Two crates: `tinyasr` (the recogniser, which has none of its own) and `cpal` (the microphone). Downloads use the
system's `curl`; gzip, SHA-256, WAV and the config are read by a few hundred lines of code in [src/util.rs](src/util.rs)
and [src/config.rs](src/config.rs). `cargo build --no-default-features` leaves out the microphone (and `cpal`)
for a build that only transcribes files.

To build it yourself: `cargo build --release` (on Linux the microphone needs `libasound2-dev` or `alsa-lib-devel`).

## License

Apache-2.0. TinyASR's library and models are Apache-2.0 too; see [NOTICE](NOTICE) for their attribution.
