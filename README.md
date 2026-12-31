<p align="center"><img src="assets/logo.svg" width="112" alt="yapyap logo: two speech bubbles with sound bars"></p>

# yapyap

**You yap, it types.** Press a key, talk, and the words land where you were typing: your editor, your chat, or your
coding agent's prompt. Speech recognition runs on your machine with Telegram's open
[TinyASR](https://github.com/dkaraush/tinyasr) models (75 languages, 30-40 MB a pack). Nothing leaves your computer.

yapyap is one small binary for macOS, Linux and Windows, with plugins for [tuios](https://tuios.dev) and herdr, and an
[Android app](android/) with its own keyboard and a floating bubble, all in this repo.

> yapyap is an independent project. It is not made or endorsed by Telegram. See [NOTICE](NOTICE).

## Four ways to use it

| Command | What you see | Where the words go |
|---|---|---|
| `yapyap listen` | Nothing until you press its key (Ctrl+Alt+Y; Cmd+Shift+Space on macOS) in any app. Then a small card with a braille waveform and the live words floats near the bottom of the screen. Press again to stop, or add `--hold` and hold the key while you talk. | Typed straight into the field you were in. |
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

## Say it

While you talk, these do what they say instead of being typed (English, on the desktop and on Android):

| Say | Get |
|---|---|
| "new line", "new paragraph" | a line break, a blank line |
| "full stop" or "period", "comma", "question mark", "exclamation mark", "colon", "semicolon" | the mark, in place of any the recogniser guessed |
| "scratch that" | the last sentence taken back; said on its own, the dictation before |

Names and words yapyap gets wrong can be fixed once: `yapyap words add "yap yap=yapyap"` types *yapyap* whenever you say
"yap yap", and the spelling you want also nudges the recogniser toward hearing it. On Android it is Settings > Your words.

## Stats, colours and sounds

`yapyap stats` shows what you have dictated: words, minutes saved over typing, your streak, the last two weeks, your
languages and the hours you talk most. Only counts are kept, never the words, in `stats.txt` in the state folder;
`stats = false` stops the counting.

`yapyap color` lists the six accents the Android app has (coral, violet, teal, blue, amber, graphite) and `yapyap color
teal` picks one for the popup, the floating card and the stats. The floating card has the Android app's voice orb, drawn
the same way on every system, and `yapyap orb rings` picks how it moves: aura, bars, rings, orbit or calm, as on the
phone. `yapyap overlay-test` shows the card with a made-up voice. A soft chime, made by yapyap itself, plays when
listening starts and stops; `yapyap sounds off` turns it off.

## Its own hotkey

<p align="center"><img src="assets/desktop/card.png" alt="The floating card on Windows: the voice orb, listening for 5 seconds in English, and the words so far" width="560"></p>

`yapyap listen` stays in the background and waits for one key from any app: press it, talk, press it again, and the
words are typed where you were. `yapyap listen --hold` is push-to-talk: hold the key while you talk and let go to finish.
Pick another key with `yapyap hotkey ctrl+shift+d` (modifiers and a letter, a number, space or F1-F12). Start it with your
login items, a startup shortcut on Windows, or your desktop's autostart.

It uses each system's own call (RegisterHotKey on Windows, Carbon hot keys on macOS, which need no extra permission,
and XGrabKey on X11). Wayland has no global keys for apps, so there, and if you would rather use your window manager's
keys, bind one to `yapyap toggle` as below.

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

Two ways to dictate in any app: the yapyap keyboard, with a big voice orb (and, if you like, letters you can tap or
swipe, numbers and emoji), or a floating bubble over the keyboard you already use. Tap the orb and talk, or hold it and
let go to finish. Your words appear as you talk, in any of the languages you pick, and the voice commands and your own
words work as on the desktop. The app keeps your history (search it, tap to copy) and stats like the desktop's, and
lets you pick the orb's animation, colour, icon and a dark or light look. The same TinyASR models run on the phone.

Download `yapyap-android.apk` from the [latest release](https://github.com/nkapila6/yapyap/releases/latest), open
yapyap, and follow its setup. More in [android/README.md](android/README.md).

<p>
  <img src="assets/android/setup.png" alt="The first screen of yapyap's setup: the voice orb and 'you yap, it types'" width="160">
  <img src="assets/android/home.png" alt="Home: words, dictations and minutes saved, a field to try it, and tips" width="160">
  <img src="assets/android/stats.png" alt="Stats, with sample numbers: a 12-day streak, words spoken, and the last 14 days as bars" width="160">
  <img src="assets/android/settings.png" alt="Settings: languages, your words, voice commands, keyboard and bubble" width="160">
</p>
<p>
  <img src="assets/android/keyboard.png" alt="The yapyap keyboard with just the orb under a message field" width="160">
  <img src="assets/android/swipe.png" alt="Swiping 'Hello world this' on the yapyap keyboard, with the next guesses above the keys" width="160">
  <img src="assets/android/bubble.png" alt="The floating bubble over Gboard" width="160">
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
color = "coral"              # coral, violet, teal, blue, amber or graphite
orb = "aura"                 # how the card's orb moves: aura, bars, rings, orbit or calm
sounds = true                # the chimes when listening starts and stops
hotkey = "ctrl+alt+y"        # for `yapyap listen`; "cmd+shift+space" is the macOS default
stats = true                 # count words for `yapyap stats`
words = ["yap yap=yapyap"]   # your own spellings, "heard=typed"
```

`yapyap color`, `yapyap orb`, `yapyap hotkey`, `yapyap sounds` and `yapyap words` change these for you.

## What is where

| Folder | What |
|---|---|
| [core/](core/) | What both apps share: the model table, the languages, the transcript, and the voice commands |
| [desktop/](desktop/) | The `yapyap` app for macOS, Windows and Linux: commands, the terminal popup and the floating card ([ui/](desktop/src/ui/)), tuios and herdr support ([integrations/](desktop/src/integrations/)) |
| [android/](android/) | The Android keyboard: the app ([app/](android/app/)) and its Rust layer ([jni/](android/jni/)) |
| [plugins/](plugins/) | The tuios and herdr plugins (`tuios-plugin.toml` stays at the top, where tuios looks for it) |
| [install.sh](install.sh) | The installer for macOS and Linux |

## Dependencies

Two crates: `tinyasr` (the recogniser, which has none of its own) and `cpal` (the microphone). Downloads use the
system's `curl`; gzip, SHA-256, WAV and the config are read by a few hundred lines of code in [desktop/src/util.rs](desktop/src/util.rs)
and [desktop/src/config.rs](desktop/src/config.rs). The global hotkey, the floating card, typing and the chimes call
each system's own API directly ([hotkey.rs](desktop/src/hotkey.rs), [ui/overlay.rs](desktop/src/ui/overlay.rs),
[keys.rs](desktop/src/keys.rs), [output.rs](desktop/src/output.rs)). `cargo build --no-default-features` leaves out the microphone (and `cpal`)
for a build that only transcribes files.

To build it yourself: `cargo build --release` at the top (it builds `desktop/`) (on Linux the microphone needs `libasound2-dev` or `alsa-lib-devel`).

## License

Apache-2.0. TinyASR's library and models are Apache-2.0 too; see [NOTICE](NOTICE) for their attribution.
