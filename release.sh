#!/bin/sh
# One command for a new version: build, sign, Apple's check, website. `./release.sh live` also puts the website online.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd); cd "$here"; . ./release.env
out="$HOME/Library/Caches/splat-build"; app="$out/Splat.app"; pub="$here/site/public"
v=$(plutil -extract CFBundleShortVersionString raw Info.plist)
case "$(sed -n 's/^version = "\(.*\)"/\1/p' rust/Cargo.toml | head -1)" in "$v"|"$v.0") ;; *) echo "Info.plist and rust/Cargo.toml say different versions"; exit 1;; esac
id=$(security find-identity -v -p codesigning | sed -n "s/.*\"\(Developer ID Application: .*($SPLAT_TEAM)\)\".*/\1/p" | head -1)
[ -n "$id" ] || { echo "No Developer ID certificate for team $SPLAT_TEAM in the Keychain"; exit 1; }
check() { xcrun notarytool submit "$1" --keychain-profile splat --wait --timeout 30m | tee "$out/apple.log"; grep -q "status: Accepted" "$out/apple.log" || { echo "Apple said no. Why: xcrun notarytool log ID --keychain-profile splat"; exit 1; }; }

(cd rust && CARGO_TARGET_DIR="$out/cargo" cargo test --quiet --locked)
SPLAT_SIGN_ID="$id" ./build.sh
ditto -c -k --keepParent "$app" "$out/check.zip"; check "$out/check.zip"; xcrun stapler staple -q "$app"; rm "$out/check.zip"
stage="$out/dmg"; rm -rf "$stage"; mkdir -p "$stage"; ditto "$app" "$stage/Splat.app"; ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname Splat -srcfolder "$stage" -ov -format UDZO "$out/Splat.dmg"; rm -rf "$stage"
codesign --force --sign "$id" --timestamp "$out/Splat.dmg"; check "$out/Splat.dmg"; xcrun stapler staple -q "$out/Splat.dmg"
spctl -a -t exec -vv "$app"; spctl -a -t open --context context:primary-signature -vv "$out/Splat.dmg"

# The website: the download, what the updater fetches, and what it reads to know there's something new.
rm -f "$pub"/Splat-*.zip; cp "$out/Splat.dmg" "$here/Splat.dmg"; cp "$out/Splat.dmg" "$pub/Splat.dmg"; ditto -c -k --keepParent "$app" "$pub/Splat-$v.zip"; printf '{"version":"%s"}\n' "$v" > "$pub/latest.json"
sed -i '' "s|<small id=\"version\">[^<]*<|<small id=\"version\">$v<|" "$pub/index.html"
if [ "${1:-}" = "live" ]; then (cd site && ./deploy.sh); else echo "Ready: Splat.dmg, version $v. To put it online: ./release.sh live"; fi
