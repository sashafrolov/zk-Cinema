#!/usr/bin/env bash
# Docker entrypoint: drop to a shell for debugging, otherwise treat the
# arguments as generate_proof.py's CLI flags and auto-fetch the default
# ptau file if the caller didn't pass --pot.
set -euo pipefail

if [[ "${1:-}" == "bash" || "${1:-}" == "sh" ]]; then
    exec "$@"
fi

DEFAULT_PTAU="/data/ptau/pot20_final.ptau"

if [[ "$*" != *"--pot"* ]]; then
    if [[ ! -f "$DEFAULT_PTAU" ]]; then
        echo "[entrypoint] No --pot given and $DEFAULT_PTAU not found; fetching it now."
        ./scripts/get_ptau.sh "$DEFAULT_PTAU"
    fi
    set -- "$@" --pot "$DEFAULT_PTAU"
fi

exec python3 generate_proof.py "$@"
