#!/bin/sh
# Installs the latest yapyap release for this computer, then asks which languages you speak.
#
#   curl -fsSL https://raw.githubusercontent.com/nkapila6/yapyap/main/install.sh | sh
#
# YAPYAP_VERSION=v0.0.1     install that release instead of the latest
# YAPYAP_INSTALL_DIR=dir    install there instead of ~/.local/bin
# YAPYAP_LANGUAGES="hi en"  these languages, without asking ("keep": leave them as they are)
set -eu

repo=nkapila6/yapyap
dir=${YAPYAP_INSTALL_DIR:-$HOME/.local/bin}
name=${YAPYAP_NAME:-yapyap}

say() { printf 'yapyap: %s\n' "$*"; }
die() { say "$*" >&2; exit 1; }

case "$(uname -s)" in
  Darwin) os=apple-darwin ;;
  Linux) os=unknown-linux-gnu ;;
  *) die "no prebuilt binary for $(uname -s); on Windows download the zip from https://github.com/$repo/releases/latest" ;;
esac
case "$(uname -m)" in
  arm64 | aarch64) arch=aarch64 ;;
  x86_64 | amd64) arch=x86_64 ;;
  *) die "no prebuilt binary for $(uname -m)" ;;
esac
target=$arch-$os
file=yapyap-$target.tar.gz

if [ -n "${YAPYAP_VERSION:-}" ]; then
  base=https://github.com/$repo/releases/download/$YAPYAP_VERSION
else
  base=https://github.com/$repo/releases/latest/download
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

say "downloading $file"
curl -fsSL --retry 3 -o "$tmp/$file" "$base/$file" || die "download failed: $base/$file"
curl -fsSL --retry 3 -o "$tmp/checksums.txt" "$base/checksums.txt" || die "download failed: $base/checksums.txt"

want=$(grep " $file\$" "$tmp/checksums.txt" | cut -d' ' -f1)
[ -n "$want" ] || die "$file is not in checksums.txt"
if command -v sha256sum >/dev/null 2>&1; then
  got=$(sha256sum "$tmp/$file" | cut -d' ' -f1)
else
  got=$(shasum -a 256 "$tmp/$file" | cut -d' ' -f1)
fi
[ "$got" = "$want" ] || die "checksum mismatch for $file"

tar xzf "$tmp/$file" -C "$tmp"
mkdir -p "$dir"
cp "$tmp/yapyap-$target/yapyap" "$dir/$name.new"
chmod 755 "$dir/$name.new"
mv -f "$dir/$name.new" "$dir/$name"
bin=$dir/$name
say "installed $("$bin" version) to $bin"

# macOS: a small yapyap.app, so a hotkey's yapyap asks for the microphone and Accessibility as itself, not as the
# window manager that started it. `yapyap toggle` hands over to it when no terminal runs it.
if [ "$os" = apple-darwin ] && [ -z "${YAPYAP_NO_APP:-}" ]; then
  app=$HOME/Applications/yapyap.app
  version=$("$bin" version | cut -d' ' -f2)
  mkdir -p "$app/Contents/MacOS"
  cp "$bin" "$app/Contents/MacOS/yapyap"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>yapyap</string>
  <key>CFBundleIdentifier</key><string>io.github.nkapila6.yapyap</string>
  <key>CFBundleExecutable</key><string>yapyap</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>yapyap listens only while you dictate. The audio never leaves your Mac.</string>
</dict>
</plist>
PLIST
  codesign --force --sign - "$app" >/dev/null 2>&1 || true
  say "made $app (the first hotkey use asks for the microphone, then Accessibility to type)"
fi

# Permissions: the microphone, and typing (Accessibility on macOS), asked once while someone is at the terminal.
if [ -z "${YAPYAP_NO_SETUP:-}" ] && [ -r /dev/tty ] && ( : < /dev/tty ) 2>/dev/null; then
  say "checking permissions (the microphone, and typing into other apps)…"
  "$bin" setup < /dev/tty || say "run `yapyap setup` again when you are ready"
fi

# Languages: from YAPYAP_LANGUAGES, or asked on the terminal (this script's stdin is the pipe from curl).
langs=${YAPYAP_LANGUAGES:-}
if [ "$langs" != keep ]; then
  if [ -z "$langs" ] && (exec </dev/tty) 2>/dev/null; then
    current=$("$bin" languages --current 2>/dev/null || echo en)
    echo
    "$bin" languages | sed '/^Choose with/d'
    tries=0
    while :; do
      printf 'Which languages do you speak? Codes, separated by spaces [%s]: ' "$current" >/dev/tty
      read -r langs </dev/tty || langs=
      langs=${langs:-$current}
      # shellcheck disable=SC2086 # one argument per code
      if "$bin" languages $langs; then break; fi
      tries=$((tries + 1))
      [ "$tries" -lt 3 ] || die "no languages set; choose later with: yapyap languages hi en"
    done
  else
    # shellcheck disable=SC2086
    "$bin" languages ${langs:-en} || die "could not set the languages; choose later with: yapyap languages hi en"
  fi
fi

case ":$PATH:" in
  *":$dir:"*) ;;
  *) say "add $dir to your PATH, e.g.: echo 'export PATH=\"$dir:\$PATH\"' >> ~/.zshrc" ;;
esac
say "ready: run 'yapyap popup' and talk; 'yapyap languages' changes your languages, 'yapyap update' updates"
