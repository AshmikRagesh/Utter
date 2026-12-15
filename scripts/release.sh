#!/bin/zsh
# Publishes a built release to GitHub: Utter.dmg for new installs, and the
# signed update (Utter.app.tar.gz + .sig + latest.json) that installed copies
# of Utter pick up by themselves.
#
#   scripts/release.sh 0.1.1 notes.md
#
# Build first (see docs/DEVELOPING.md → Releasing), with the updater key set.
set -euo pipefail
VERSION=${1:?version, e.g. 0.1.1}
NOTES=${2:?release notes file}
REPO=AshmikRagesh/Utter
B=src-tauri/target/release/bundle
OUT=$(mktemp -d)

grep -q "\"version\": \"$VERSION\"" src-tauri/tauri.conf.json || { echo "tauri.conf.json isn't $VERSION"; exit 1; }
cp "$B/dmg/Utter_${VERSION}_aarch64.dmg" "$OUT/Utter.dmg"
cp "$B/macos/Utter.app.tar.gz" "$OUT/Utter.app.tar.gz"
cp "$B/macos/Utter.app.tar.gz.sig" "$OUT/Utter.app.tar.gz.sig"

# What installed copies read to find the update.
python3 - "$VERSION" "$NOTES" "$OUT" "$REPO" <<'PY'
import json, sys, datetime
version, notes, out, repo = sys.argv[1:]
sig = open(f"{out}/Utter.app.tar.gz.sig").read().strip()
json.dump({
    "version": version,
    "notes": open(notes).read().split("\n\n")[0],
    "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": {
        "signature": sig,
        "url": f"https://github.com/{repo}/releases/download/v{version}/Utter.app.tar.gz",
    }},
}, open(f"{out}/latest.json", "w"), indent=2)
PY

gh release create "v$VERSION" --repo "$REPO" --title "Utter $VERSION" --notes-file "$NOTES" --latest \
  "$OUT/Utter.dmg" "$OUT/Utter.app.tar.gz" "$OUT/Utter.app.tar.gz.sig" "$OUT/latest.json"
echo "Released https://github.com/$REPO/releases/tag/v$VERSION"
