#!/usr/bin/env bash
# Rehearse the attribution rewrite inside a disposable offline bare repository.
# Usage: rehearse.sh <frozen-snapshot-dir> <new-rehearsal-dir>
# The snapshot dir must be the output of snapshot.sh.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
frozen=${1:?usage: rehearse.sh <frozen-snapshot-dir> <new-rehearsal-dir>}
work=${2:?usage: rehearse.sh <frozen-snapshot-dir> <new-rehearsal-dir>}
frozen=$(readlink -f "$frozen")
work=$(readlink -f "$work")
if [ ! -f "$frozen/SHA256SUMS" ]; then
    echo "error: not a snapshot dir: $frozen" >&2
    exit 1
fi
if [ -n "$(find "$work" -mindepth 1 -maxdepth 1 -print -quit 2>/dev/null)" ]; then
    echo "error: rehearsal dir is not empty: $work" >&2
    exit 1
fi

(cd "$frozen" && sha256sum -c SHA256SUMS > "$work.sha-check.txt")
mkdir -p "$work/inventory" "$work/rehearsal"
repo="$work/offline.git"
git init --bare -q "$repo"
git -C "$repo" fetch -q "$frozen/repo-all.bundle" '+refs/*:refs/*'
if [ -n "$(git -C "$repo" remote)" ]; then
    echo "error: offline repo unexpectedly has a remote" >&2
    exit 1
fi
git -C "$repo" for-each-ref --format='%(objectname) %(refname)' | sort \
    > "$work/offline-refs.manifest"
sort "$frozen/refs.manifest" > "$work/frozen-refs.manifest"
diff -q "$work/frozen-refs.manifest" "$work/offline-refs.manifest" \
    > "$work/refs-diff.txt"
python3 "$here/inventory.py" --repo "$repo" --out "$work/inventory" \
    > "$work/inventory/stdout.json"
python3 "$here/rewrite_metadata.py" --repo "$repo" \
    --ref refs/heads/master --ref refs/heads/tex-engine-trial \
    --update-ref refs/tags/v0.1.0 --out "$work/rehearsal" \
    > "$work/rehearsal/rewrite-stdout.json"
python3 "$here/verify_preview.py" --repo "$repo" \
    --map "$work/rehearsal/commit-map.tsv" \
    --summary "$work/rehearsal/rewrite-summary.json" --out "$work/rehearsal" \
    > "$work/rehearsal/verify-stdout.json"

new_master=$(git -C "$repo" rev-parse refs/heads/master)
new_trial=$(git -C "$repo" rev-parse refs/heads/tex-engine-trial)
git -C "$repo" merge-base --is-ancestor "$new_master" "$new_trial"
git -C "$repo" fsck --no-dangling > "$work/fsck.txt" 2>&1
git -C "$repo" for-each-ref --format='%(objectname) %(refname)' | sort \
    > "$work/rehearsal/post-rewrite-refs.manifest"
diff "$work/frozen-refs.manifest" "$work/rehearsal/post-rewrite-refs.manifest" \
    > "$work/rehearsal/changed-refs.diff" || true

printf 'offline=%s\nmaster=%s\ntrial=%s\ntag=%s\nrefs_changed=%s\nverify=%s\n' \
    "$work" "$new_master" "$new_trial" \
    "$(git -C "$repo" rev-parse refs/tags/v0.1.0)" \
    "$(awk '/^[<>]/{print $3}' "$work/rehearsal/changed-refs.diff" | sort -u | wc -l)" \
    "$(grep -q '"ok": true' "$work/rehearsal/verify-stdout.json" && echo ok || echo FAILED)"
