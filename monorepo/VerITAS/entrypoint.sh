#!/usr/bin/env bash
# Docker entrypoint for reproducing examples/veritas.rs (VerITAS's hash-proof
# benchmark: prove + verify a Poseidon-committed image hash via a FRI-based
# plonky2 SNARK).
#
# PIXELS/EXPONENT are compile-time Rust constants (see README.md), not CLI
# args to a binary — so this patches examples/veritas.rs and rebuilds
# (incrementally; dependencies are already compiled into the image) before
# running.
set -euo pipefail

if [[ "${1:-}" == "bash" || "${1:-}" == "sh" ]]; then
    exec "$@"
fi

PIXELS="${PIXELS:-2764800}"
EXPONENT="${EXPONENT:-8}"
REFERENCE_CORES="${REFERENCE_CORES:-96}"
REFERENCE_LABEL="${REFERENCE_LABEL:-C4D (96 cores)}"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --pixels) PIXELS="$2"; shift 2 ;;
        --exponent) EXPONENT="$2"; shift 2 ;;
        --reference-cores) REFERENCE_CORES="$2"; shift 2 ;;
        --reference-label) REFERENCE_LABEL="$2"; shift 2 ;;
        *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
done

# ---- hardware summary, printed immediately, before any work starts ----
CPU_MODEL="$(grep -m1 '^model name' /proc/cpuinfo | cut -d: -f2 | sed 's/^ *//')"
CPU_MODEL="${CPU_MODEL:-unknown}"
CORES="$(nproc)"
MEM_KB="$(grep '^MemTotal:' /proc/meminfo | awk '{print $2}')"
MEM_GB="$(awk "BEGIN { printf \"%.1f\", ${MEM_KB:-0} / 1024 / 1024 }")"

echo "------------------------------------------------------------"
echo "HARDWARE (this run)"
echo "  CPU:   ${CPU_MODEL}"
echo "  Cores: ${CORES} logical"
echo "  RAM:   ${MEM_GB} GB"
if [[ "${REFERENCE_CORES}" != "0" ]]; then
    if [[ "${CORES}" != "${REFERENCE_CORES}" ]]; then
        echo "  ⚠ WARNING: this run used ${CORES} cores vs ${REFERENCE_LABEL}'s ${REFERENCE_CORES}."
        echo "    Timing numbers below are NOT directly comparable to that run."
    else
        echo "  ✓ Core count matches ${REFERENCE_LABEL} (${REFERENCE_CORES})."
    fi
fi
echo "------------------------------------------------------------"

# ---- derive DEGREE = next power of two >= PIXELS + 2^EXPONENT ----
# (must stay in sync with what examples/veritas.rs's DEGREE comment says;
# getting this wrong causes a silent usize underflow in release builds)
PIXEL_RANGE=$((2 ** EXPONENT))
NEEDED=$((PIXELS + PIXEL_RANGE))
DEGREE=1
while [ "${DEGREE}" -lt "${NEEDED}" ]; do
    DEGREE=$((DEGREE * 2))
done

echo
echo "GENERATING PROOF: PIXELS=${PIXELS} EXPONENT=${EXPONENT} (derived DEGREE=${DEGREE})"

EXAMPLE_FILE="examples/veritas.rs"
sed -i "s/^static PIXELS : usize = .*/static PIXELS : usize = ${PIXELS};/" "${EXAMPLE_FILE}"
sed -i "s/^static EXPONENT : u32 = .*/static EXPONENT : u32 = ${EXPONENT};/" "${EXAMPLE_FILE}"
sed -i "s/^const DEGREE : usize = .*/const DEGREE : usize = ${DEGREE};/" "${EXAMPLE_FILE}"

echo "==> Generating ${PIXELS}-pixel test images (max value 2^${EXPONENT})..."
python3 genpic.py orig "${PIXELS}" "${EXPONENT}"
python3 genpic.py edited "${PIXELS}" "${EXPONENT}"

echo "==> Building (incremental — only examples/veritas.rs changed) and running..."
echo
exec /usr/bin/time -v cargo run --release --example veritas
