#!/usr/bin/env bash
# Freeze the live repository's refs into an immutable, verified git bundle.
# Read-only with respect to the source repository; writes only to ARTIFACT_DIR.
# Usage: snapshot.sh <live-repo> <artifact-dir>
set -euo pipefail

repo=${1:?usage: snapshot.sh <live-repo> <artifact-dir>}
dest=${2:?usage: snapshot.sh <live-repo> <artifact-dir>}
repo=$(readlink -f "$repo")
dest=$(readlink -f "$dest")
mkdir -p "$dest"
if [ -n "$(find "$dest" -mindepth 1 -maxdepth 1 -print -quit)" ]; then
    echo "error: artifact dir is not empty: $dest" >&2
    exit 1
fi

utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)
printf '%s\n' "$utc" > "$dest/snapshot-utc.txt"
git -C "$repo" for-each-ref --format='%(refname) %(objectname) %(objecttype)' \
    > "$dest/live-refs-before.manifest"
git -C "$repo" symbolic-ref -q HEAD > "$dest/head.ref.txt" || printf 'detached\n' > "$dest/head.ref.txt"
git -C "$repo" rev-parse HEAD > "$dest/head.sha.txt"
git -C "$repo" config --get user.name > "$dest/config-user-name.txt" || true
git -C "$repo" config --get user.email > "$dest/config-user-email.txt" || true

git -C "$repo" bundle create "$dest/repo-all.bundle" \
    --branches --tags --remotes --glob='refs/t3/*'
git -C "$repo" bundle verify "$dest/repo-all.bundle" > "$dest/bundle-verify.txt" 2>&1
git -C "$repo" bundle list-heads "$dest/repo-all.bundle" > "$dest/refs.manifest"
git -C "$repo" for-each-ref --format='%(refname) %(symref)' \
    | awk 'NF == 2 && $2 != ""' > "$dest/symbolic-refs.manifest"
git -C "$repo" worktree list --porcelain > "$dest/worktrees.manifest"

# Detect ref movement during the freeze. The bundle manifest is authoritative.
git -C "$repo" for-each-ref --format='%(refname) %(objectname) %(objecttype)' \
    > "$dest/live-refs-after.manifest"
if cmp -s "$dest/live-refs-before.manifest" "$dest/live-refs-after.manifest"; then
    printf 'live refs stable during snapshot\n' > "$dest/live-refs-drift.txt"
else
    printf 'live refs moved during snapshot; bundle manifest is authoritative\n' \
        > "$dest/live-refs-drift.txt"
    diff -u "$dest/live-refs-before.manifest" "$dest/live-refs-after.manifest" \
        > "$dest/live-refs-drift.diff" || true
fi

(
    cd "$dest"
    sha256sum repo-all.bundle refs.manifest head.sha.txt head.ref.txt \
        config-user-name.txt config-user-email.txt snapshot-utc.txt \
        symbolic-refs.manifest worktrees.manifest \
        live-refs-before.manifest live-refs-after.manifest \
        live-refs-drift.txt > SHA256SUMS
)
chmod a-w "$dest"/*
printf 'snapshot=%s\nutc=%s\nrefs=%s\n' \
    "$dest" "$utc" "$(wc -l < "$dest/refs.manifest")"
