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
