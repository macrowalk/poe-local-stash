#!/usr/bin/env bash
# Builds the Windows app and makes a DRAFT release on GitHub, which nobody sees until it is published.
# The version is the one in src-tauri/Cargo.toml. It asks for the signing key's password.
# With --build-only it only builds dist-release/poe-local-stash.exe: nothing is signed or sent.
set -euo pipefail
cd "$(dirname "$0")/.."
key=${UPDATER_KEY:-$HOME/.tauri/poe-local-stash-updater.key}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)
out=dist-release
# Only the signing tool is given the password; it is not on a command line, where other programs could see it.
sign() { TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$password" npx tauri signer sign -f "$key" "$1" > /dev/null 2>&1; }
# What CHANGELOG.md says of this version.
changes=$(awk -v v="$version" '/^## /{on = $2 == v; next} on' CHANGELOG.md)
command -v strings > /dev/null || { echo "This needs strings, from binutils."; exit 1; }
[ -n "$changes" ] || { echo "CHANGELOG.md says nothing of $version."; exit 1; }

head=$(git rev-parse HEAD)
if [ "${1:-}" != --build-only ]; then
  # The app shows this heading.
  ! grep -F "## $version " CHANGELOG.md | grep -qi 'not released' || { echo "Put the date of $version in CHANGELOG.md."; exit 1; }
  [ -z "$(git status --porcelain)" ] || { echo "Commit first."; exit 1; }
  git fetch -q origin
  [ "$head" = "$(git rev-parse origin/master)" ] || { echo "Push master first."; exit 1; }
  read -rsp "Password of the signing key: " password
  echo
  mkdir -p "$out"
  # Tried now and not after the build.
  echo try > "$out/try"
  sign "$out/try" || { echo "The password is wrong, or the key cannot be read."; rm -f "$out/try"; exit 1; }
  rm "$out/try" "$out/try.sig"
fi

# The built file must not tell where it was built.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
# The same for the C parts: clang-cl adds what this holds to its options.
export CL="/clang:-ffile-prefix-map=$HOME=/build"
npx tauri build --no-bundle --runner cargo-xwin --target x86_64-pc-windows-msvc
mkdir -p "$out"
cp src-tauri/target/x86_64-pc-windows-msvc/release/poe-local-stash.exe "$out/"
# Windows text has two bytes a letter, so both ways of writing the name are looked for.
if { strings "$out/poe-local-stash.exe"; strings -el "$out/poe-local-stash.exe"; } | grep -F "$HOME" > "$out/paths.txt"; then
  echo "The app holds paths of this machine, see $out/paths.txt."
  exit 1
fi
rm "$out/paths.txt"

sha256=$(sha256sum "$out/poe-local-stash.exe" | cut -d' ' -f1)
echo "Built $version, sha256 $sha256"
if [ "${1:-}" = --build-only ]; then
  # Signed notes of an earlier build do not belong to this app.
  rm -f "$out/latest.json" "$out/latest.json.sig"
  exit 0
fi
printf '{"version":"%s","sha256":"%s"}' "$version" "$sha256" > "$out/latest.json"
sign "$out/latest.json" || { echo "Signing failed."; exit 1; }
# Tauri wraps the signature in base64; the app reads it plain.
base64 -d "$out/latest.json.sig" > "$out/sig" && mv "$out/sig" "$out/latest.json.sig"
env -u RUSTFLAGS -u CL cargo test -q --manifest-path src-tauri/Cargo.toml --lib -- --ignored --exact update::tests::the_built_release_is_one_the_app_takes

# The build takes minutes: what was built must still be what is named.
[ -z "$(git status --porcelain)" ] && [ "$(git rev-parse HEAD)" = "$head" ] || { echo "The code changed during the build."; exit 1; }
gh release create "v$version" --draft --target "$head" --title "$version" \
  --notes "$changes

Commit $head. sha256 of poe-local-stash.exe: $sha256" \
  "$out/poe-local-stash.exe" "$out/latest.json" "$out/latest.json.sig"
