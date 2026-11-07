#!/usr/bin/env bash
# Create/use bench/texbench/.venv and run the harness.
# Usage: ./run.sh run --candidate old --suite smoke --output results/smoke
set -euo pipefail
cd "$(dirname "$0")"

export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

VENV=.venv
PYTHON="${PYTHON:-python3}"

if [ ! -x "$VENV/bin/python" ]; then
    if ! "$PYTHON" -m venv "$VENV" 2>/dev/null; then
        # Debian/Ubuntu images may ship python3 without ensurepip.  A venv
        # without pip is still a usable isolated environment when the pinned
        # wheels are installed into its site-packages with the system pip.
        "$PYTHON" -m venv --without-pip "$VENV"
    fi
fi

if [ ! -x "$VENV/bin/pip" ]; then
    SITE="$("$VENV/bin/python" -c 'import sysconfig; print(sysconfig.get_paths()["purelib"])')"
    if [ ! -f "$VENV/.requirements-stamp" ] || ! cmp -s requirements.txt "$VENV/.requirements-stamp"; then
        "$PYTHON" -m pip install --quiet --disable-pip-version-check --upgrade --target "$SITE" -r requirements.txt
        cp requirements.txt "$VENV/.requirements-stamp"
    fi
else
    if [ ! -f "$VENV/.requirements-stamp" ] || ! cmp -s requirements.txt "$VENV/.requirements-stamp"; then
        "$VENV/bin/pip" install --quiet --disable-pip-version-check -r requirements.txt
        cp requirements.txt "$VENV/.requirements-stamp"
    fi
fi

exec "$VENV/bin/python" -m texbench "$@"
