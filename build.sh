#!/bin/sh
# Builds Splat.app outside Google Drive (Drive adds file tags that break signing), then packs Splat.dmg here.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out="$HOME/Library/Caches/splat-build"; app="$out/Splat.app"
mkdir -p "$out"; rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# What this copy is: its name, our Apple team, and where it lives. No secrets in there.
. "$here/release.env"; export SPLAT_ID SPLAT_TEAM SPLAT_SITE
export CARGO_TARGET_DIR="$out/cargo"; cd "$here/rust"
# Rust writes the full path of every library into the app, and that path has the builder's username in it. Leave it out.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src=lib"
# Apple silicon always. Intel too, once its Rust parts are here: rustup target add x86_64-apple-darwin
bins=""
for a in aarch64 x86_64; do
  [ -d "$(rustc --print sysroot)/lib/rustlib/$a-apple-darwin/lib" ] || { echo "No $a build: its Rust parts aren't installed"; continue; }
  cargo build --quiet --release --locked --target "$a-apple-darwin"; bins="$bins $CARGO_TARGET_DIR/$a-apple-darwin/release/splat"
done
# The folder names have no spaces, so splitting $bins is safe.
lipo -create $bins -output "$app/Contents/MacOS/Splat"
if strings -a "$app/Contents/MacOS/Splat" | grep -qF "$HOME"; then echo "The app has your home folder's path in it"; exit 1; fi
cp "$here/Info.plist" "$app/Contents/Info.plist"
[ -f "$here/Splat.icns" ] && cp "$here/Splat.icns" "$app/Contents/Resources/"
xattr -cr "$app"
stamp=""; [ -n "${SPLAT_SIGN_ID:-}" ] && stamp="--timestamp"
codesign --force --sign "${SPLAT_SIGN_ID:--}" $stamp --options runtime --entitlements "$here/Splat.entitlements" "$app"
if [ "${1:-}" = "dmg" ]; then
  stage="$out/dmg"; rm -rf "$stage"; mkdir -p "$stage"; cp -R "$app" "$stage/"; ln -s /Applications "$stage/Applications"
  hdiutil create -quiet -volname Splat -srcfolder "$stage" -ov -format UDZO "$out/Splat.dmg"; cp "$out/Splat.dmg" "$here/Splat.dmg"; rm -rf "$stage"
fi
echo "$app"
