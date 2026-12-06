#!/usr/bin/env bash
# Docker entrypoint for reproducing hyperveritas_impl's benchmarks
# (examples/hv_{crop,gray}_{brakedown,pst}.rs by default — the "Full System"
# headline experiments from Tables 3 & 7 of the paper).
set -euo pipefail

if [[ "${1:-}" == "bash" || "${1:-}" == "sh" ]]; then
    exec "$@"
fi

SIZES="19 20 21"
EXAMPLES="hv_crop_brakedown hv_crop_pst hv_gray_brakedown hv_gray_pst"
REAL_720P=false
REFERENCE_CORES=96
REFERENCE_LABEL="C4D (96 cores)"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --sizes) SIZES="${2//,/ }"; shift 2 ;;
        --examples) EXAMPLES="${2//,/ }"; shift 2 ;;
        --real-720p) REAL_720P=true; shift ;;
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
echo "Sizes:    ${SIZES}"
echo "Examples: ${EXAMPLES}"
echo "------------------------------------------------------------"

# ---- image data cache: a volume at /data/images, symlinked into place ----
# (kept separate from the source tree so mounting the volume never shadows
# helper.py/gen_720x1280.py themselves)
IMAGES_CACHE=/data/images
mkdir -p "${IMAGES_CACHE}"
if [[ ! -f "${IMAGES_CACHE}/helper.py" ]]; then
    cp /app/hyperveritas_impl/images_src/*.py /app/hyperveritas_impl/images_src/requirements.txt "${IMAGES_CACHE}/"
fi
ln -sfn "${IMAGES_CACHE}" /app/hyperveritas_impl/images

cd /app/hyperveritas_impl

NEED_GEN=()
for sz in ${SIZES}; do
    if [[ ! -f "images/Timings${sz}.json" ]]; then
        NEED_GEN+=("${sz}")
    fi
done
if [[ ${#NEED_GEN[@]} -gt 0 ]]; then
    echo "==> Generating test images for sizes: ${NEED_GEN[*]}"
    echo "    (cached in the images volume — future runs at these sizes skip this step)"
    # helper.py writes Timings/Gray/Crop{n}.json (+ Veri{n}*.txt) to its CWD
    # with relative paths, so it must run *inside* images/ (matches upstream
    # hyperveritas_setup.sh's `cd images && python helper.py`) -- otherwise
    # the data lands in the parent dir and every example fails load_image().
    (cd images && python3 helper.py "${NEED_GEN[@]}")
fi

if [[ "${REAL_720P}" == "true" && " ${SIZES} " == *" 21 "* ]]; then
    if [[ ! -f "images/.real_720p_21" ]]; then
        echo "==> Overwriting size-21 data with the real-shaped 720x1280 (padded to 1024x2048) variant"
        (cd images && python3 gen_720x1280.py)
        touch "images/.real_720p_21"
    fi
fi

# ---- run each requested example x size ----
RESULTS_DIR="$(mktemp -d)"
for example in ${EXAMPLES}; do
    for sz in ${SIZES}; do
        echo
        echo "===================================================================="
        echo "Running ${example}  (size 2^${sz})"
        echo "===================================================================="
        outfile="${RESULTS_DIR}/${example}_${sz}.txt"
        set +e
        /usr/bin/time -v cargo run --release --example "${example}" "${sz}" 2>&1 | tee "${outfile}"
        rc="${PIPESTATUS[0]}"
        set -e
        if [[ "${rc}" -ne 0 ]]; then
            echo "  ⚠ WARN: ${example} size=${sz} exited non-zero (possible OOM at large sizes)"
        fi
    done
done

# ---- summary table ----
# NOTE: the upstream hyperveritas.sh greps for "Prover Runtime"/"Verifier
# Runtime"/"Proof Size", but the binaries actually print "PROVER TIME:"/
# "VERIFIER TIME:"/"PROOF SIZE:" — that script's own summary table always
# comes back N/A for those three columns. Using the real strings here.
echo
echo "============================================================"
echo "BENCHMARK SUMMARY"
echo "============================================================"
printf "%-28s  %-20s  %-20s  %-18s  %s\n" "Run" "Prover" "Verifier" "Proof Size" "Peak Memory"
printf "%-28s  %-20s  %-20s  %-18s  %s\n" "---" "------" "--------" "----------" "-----------"
for f in "${RESULTS_DIR}"/*.txt; do
    name="$(basename "${f}" .txt)"
    prover="$(grep -m1 'PROVER TIME:' "${f}" | sed -E 's/.*PROVER TIME: "?([^"]*)"?.*/\1/' || true)"
    verifier="$(grep -m1 'VERIFIER TIME:' "${f}" | sed -E 's/.*VERIFIER TIME: "?([^"]*)"?.*/\1/' || true)"
    proof="$(grep -m1 'PROOF SIZE:' "${f}" | sed -E 's/.*PROOF SIZE: ([0-9]+).*/\1 bytes/' || true)"
    mem_kb="$(grep 'Maximum resident set size' "${f}" | awk '{print $NF}' || true)"
    mem="n/a"
    if [[ -n "${mem_kb}" ]]; then
        mem="$(awk "BEGIN { printf \"%.2f GB\", ${mem_kb} / 1024 / 1024 }")"
    fi
    printf "%-28s  %-20s  %-20s  %-18s  %s\n" "${name}" "${prover:-N/A}" "${verifier:-N/A}" "${proof:-N/A}" "${mem}"
done
echo "============================================================"
