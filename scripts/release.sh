#!/bin/zsh
# Publishes a built release to GitHub: Utter.dmg for new installs, and the
# signed update (Utter.app.tar.gz + .sig + latest.json) that installed copies
# of Utter pick up by themselves.
#
#   scripts/release.sh 1.1 notes.md
#
# Versions are 1.0, 1.1, 1.2 … for each update, and 2.0, 3.0 … for a big new
# Utter. Underneath they're semver (1.1 is 1.1.0), which the updater needs.
#
# Build first (see docs/DEVELOPING.md → Releasing), with the updater key set.
set -euo pipefail
NAME=${1:?version, e.g. 1.1}
NOTES=${2:?release notes file}
# 1.1 → 1.1.0; 1.1.1 (an emergency fix) stays as it is.
[[ $NAME == *.*.* ]] && VERSION=$NAME || VERSION=$NAME.0
REPO=AshmikRagesh/Utter
B=src-tauri/target/release/bundle
OUT=$(mktemp -d)

grep -q "\"version\": \"$VERSION\"" src-tauri/tauri.conf.json || { echo "tauri.conf.json isn't $VERSION"; exit 1; }
# Re-save the disk image without the bundler's signature. A disk image signed
# with a certificate macOS can't verify is blocked outright ("Utter.dmg" Not
# Opened), before anyone reaches the app; an unsigned one opens, and macOS
# checks only the app inside (which stays signed). Same layout, same files.
hdiutil convert "$B/dmg/Utter_${VERSION}_aarch64.dmg" -format UDZO -imagekey zlib-level=9 -o "$OUT/Utter.dmg" >/dev/null
[[ $(codesign -dv "$OUT/Utter.dmg" 2>&1 || true) == *"not signed at all"* ]] || { echo "Utter.dmg is still signed"; exit 1; }
cp "$B/macos/Utter.app.tar.gz" "$OUT/Utter.app.tar.gz"
cp "$B/macos/Utter.app.tar.gz.sig" "$OUT/Utter.app.tar.gz.sig"

# What installed copies read to find the update.
python3 - "$VERSION" "$NOTES" "$OUT" "$REPO" "$NAME" <<'PY'
import json, sys, datetime
version, notes, out, repo, name = sys.argv[1:]
sig = open(f"{out}/Utter.app.tar.gz.sig").read().strip()
json.dump({
    "version": version,
    "notes": open(notes).read().split("\n\n")[0],
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": {
        "signature": sig,
        "url": f"https://github.com/{repo}/releases/download/v{name}/Utter.app.tar.gz",
    }},
}, open(f"{out}/latest.json", "w"), indent=2)
PY

gh release create "v$NAME" --repo "$REPO" --title "Utter $NAME" --notes-file "$NOTES" --latest \
  "$OUT/Utter.dmg" "$OUT/Utter.app.tar.gz" "$OUT/Utter.app.tar.gz.sig" "$OUT/latest.json"
echo "Released https://github.com/$REPO/releases/tag/v$NAME"
