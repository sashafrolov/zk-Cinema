#!/usr/bin/env bash
# Fetches (or, failing that, generates) a bn128 Powers-of-Tau file of size
# 2^20 — big enough for the tile circuits used by generate_proof.py.
#
# Usage: ./scripts/get_ptau.sh [output_path]

set -euo pipefail

OUT="${1:-pot20_final.ptau}"
URL="https://storage.googleapis.com/zkevm/ptau/powersOfTau28_hez_final_20.ptau"

if [[ -f "$OUT" ]]; then
    echo "[get_ptau] $OUT already exists, skipping."
    exit 0
fi

mkdir -p "$(dirname "$OUT")"

echo "[get_ptau] Downloading Hermez/Polygon phase-1 ptau (2^20, bn128) from:"
echo "[get_ptau]   $URL"
if curl -fL --retry 3 --retry-delay 2 -o "$OUT" "$URL"; then
    echo "[get_ptau] Downloaded to $OUT"
    exit 0
fi

echo "[get_ptau] Download failed (offline / URL unreachable)."
echo "[get_ptau] Falling back to generating a ptau locally with snarkjs."
echo "[get_ptau] WARNING: this is a single-party, non-ceremony setup —"
echo "[get_ptau]          fine for reproducing this experiment, NOT for production use."

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

snarkjs powersoftau new bn128 20 "$TMP/pot20_0000.ptau" -v
snarkjs powersoftau contribute "$TMP/pot20_0000.ptau" "$TMP/pot20_0001.ptau" \
    --name="docker-local-contribution" -v -e="$(head -c32 /dev/urandom | xxd -p)"
snarkjs powersoftau prepare phase2 "$TMP/pot20_0001.ptau" "$OUT" -v

echo "[get_ptau] Generated locally at $OUT"
