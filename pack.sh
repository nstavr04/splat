#!/bin/sh
# ./pack.sh APP DMG: the disk people download. One painted window with only Splat in it; opening Splat is what moves it in.
# Where things sit in that window is saved in disk.layout. `./pack.sh layout APP` has Finder make it again.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd); work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
fill() { mkdir -p "$work/disk/.background"; "$1/Contents/MacOS/Splat" --disk "$work"; tiffutil -cathidpicheck "$work/disk.png" "$work/disk@2x.png" -out "$work/disk/.background/disk.tiff" >/dev/null 2>&1; ditto "$1" "$work/disk/Splat.app"; }
if [ "$1" = "layout" ]; then
  [ ! -e /Volumes/Splat ] || { echo "Eject the Splat disk first"; exit 1; }
  fill "$2"; hdiutil create -quiet -volname Splat -srcfolder "$work/disk" -fs HFS+ -format UDRW "$work/rw.dmg"; hdiutil attach -quiet -noautoopen "$work/rw.dmg"
  osascript <<'S'
tell application "Finder"
  tell disk "Splat"
    open
    set w to container window
    set current view of w to icon view
    set toolbar visible of w to false
    set statusbar visible of w to false
    set bounds of w to {300, 160, 860, 588}
    set o to icon view options of w
    set arrangement of o to not arranged
    set icon size of o to 144
    set text size of o to 14
    set background picture of o to file ".background:disk.tiff"
    set position of item "Splat.app" of w to {280, 205}
    update without registering applications
    delay 2
    close
  end tell
end tell
S
  sync; sleep 2; cp /Volumes/Splat/.DS_Store "$here/disk.layout"; hdiutil detach -quiet /Volumes/Splat; echo "$here/disk.layout"; exit
fi
fill "$1"; cp "$here/disk.layout" "$work/disk/.DS_Store"
hdiutil create -quiet -volname Splat -srcfolder "$work/disk" -fs HFS+ -ov -format UDZO "$2"
