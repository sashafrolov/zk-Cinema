#!/usr/bin/env bash
# Docker entrypoint for reproducing VIMz's benchmark.sh (PETS 2025 paper,
# Tables 4 & 5): prove + verify image transformations via the vimz Nova
# prover.
#
# Circuits are compiled at `docker build` time (see Dockerfile's
# BUILD_CIRCUITS build-arg), not here -- this only checks the ones you
# asked for were actually baked into this image, prints a hardware
# summary (so you can judge comparability to the reference run), runs
# benchmark.sh, and prints a paper-Table-4-style summary of what actually
# ran ("Fresh Run" -- these are this run's own measured numbers, not the
# paper's).
set -euo pipefail

if [[ "${1:-}" == "bash" || "${1:-}" == "sh" ]]; then
    exec "$@"
fi

APP=/app

# REFERENCE_CORES/REFERENCE_LABEL: the machine our own reproduction runs
# (the ones a paper reviewer would be checking against) were measured on --
# a C4D instance with 96 cores. Same convention as the VerITAS Docker image.
REFERENCE_CORES="${REFERENCE_CORES:-96}"
REFERENCE_LABEL="${REFERENCE_LABEL:-C4D (96 cores)}"

while [[ "${1:-}" == "--reference-cores" || "${1:-}" == "--reference-label" ]]; do
    case "$1" in
        --reference-cores) REFERENCE_CORES="$2"; shift 2 ;;
        --reference-label) REFERENCE_LABEL="$2"; shift 2 ;;
    esac
done

# ---- hardware summary, printed before any work starts ----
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
echo

RESOLUTION="${1:-HD}"
shift || true
TRANSFORMS=("$@")
if [[ ${#TRANSFORMS[@]} -eq 0 ]]; then
    TRANSFORMS=(grayscale crop)
fi

if [[ "${RESOLUTION}" != "HD" && "${RESOLUTION}" != "4K" ]]; then
    echo "Invalid resolution '${RESOLUTION}'. Use 'HD' or '4K'." >&2
    exit 1
fi

# Pixel dimensions and VIMz's row-commitment packing (rows = folding steps,
# packed = field elements per row -- see nova/src/main.rs's iteration_count
# and each circuit's `component main` width argument).
case "${RESOLUTION}" in
    HD) PIXEL_DIMS="1280x720"; ROWS=720;  PACKED=128 ;;
    4K) PIXEL_DIMS="3840x2160"; ROWS=2160; PACKED=384 ;;
esac

circuit_prefix_for() {
    case "$1" in
        grayscale)  echo "grayscale_step_${RESOLUTION}" ;;
        brightness) echo "brightness_step_${RESOLUTION}" ;;
        sharpness)  echo "sharpness_step_${RESOLUTION}" ;;
        resize)     echo "resize_step_${RESOLUTION}" ;;
        blur)       echo "blur_step_${RESOLUTION}" ;;
        contrast)   echo "contrast_step_${RESOLUTION}" ;;
        crop)       echo "optimized_crop_step_${RESOLUTION}" ;;
        *)          echo "" ;;
    esac
}

# vimz's own "Selected function:" banner line uses this name, not always
# the same as our transformation keyword (crop -> fixedcrop) -- used below
# to match a log back to its transformation without relying on file order.
display_name_for() {
    case "$1" in
        grayscale)  echo "Grayscale" ;;
        brightness) echo "Brightness" ;;
        sharpness)  echo "Sharpness" ;;
        resize)     echo "Resize" ;;
        blur)       echo "Blur" ;;
        contrast)   echo "Contrast" ;;
        crop)       echo "Crop" ;;
        *)          echo "$1" ;;
    esac
}
transform_for_selected_function() {
    case "$1" in
        fixedcrop) echo "crop" ;;
        *)         echo "$1" ;;
    esac
}

MISSING=()
for t in "${TRANSFORMS[@]}"; do
    prefix="$(circuit_prefix_for "$t")"
    if [[ -z "$prefix" ]]; then
        echo "ERROR: unknown transformation '$t' (expected one of: grayscale brightness sharpness resize blur contrast crop)" >&2
        exit 1
    fi
    r1cs="${APP}/circuits/${prefix}.r1cs"
    wgen="${APP}/circuits/${prefix}_cpp/${prefix}"
    if [[ ! -f "$r1cs" || ! -x "$wgen" ]]; then
        MISSING+=("${prefix}.circom")
    fi
done

if [[ ${#MISSING[@]} -gt 0 ]]; then
    echo "ERROR: the following circuit(s) were not baked into this image:" >&2
    printf '  %s\n' "${MISSING[@]}" >&2
    echo >&2
    echo "Rebuild with a wider BUILD_CIRCUITS build-arg, e.g.:" >&2
    echo "  docker build -t vimz-proof \\" >&2
    echo "    --build-arg BUILD_CIRCUITS=\"grayscale_step_HD.circom optimized_crop_step_HD.circom ${MISSING[*]}\" ." >&2
    exit 1
fi

echo "==> Running: ${TRANSFORMS[*]} @ ${RESOLUTION}"
echo "    (output JSON/proofs land in $(pwd) -- mount this as a volume, e.g."
echo "     -v \"\$PWD/results:/results\", to keep them on the host)"
if [[ ${#TRANSFORMS[@]} -gt 1 ]]; then
    echo "    (parallel run of ${#TRANSFORMS[@]} transformations -- benchmark.sh"
    echo "     prints nothing to this terminal until every one finishes; that's"
    echo "     expected, not a hang. Full output + a summary table print below"
    echo "     once it's done.)"
fi
echo

# ---- run ----
# Single transformation: benchmark.sh runs it in the foreground with
# nothing redirected, so `tee` both streams it live (matches README.md's
# "Sample output") and captures it for the summary table below.
# Multiple: benchmark.sh redirects each to its own output_*.txt in $(pwd)
# already -- diff against what existed before this run to find the new ones.
LOGS=()
if [[ ${#TRANSFORMS[@]} -le 1 ]]; then
    SINGLE_LOG="$(mktemp)"
    set +e
    "${APP}/benchmark.sh" "${RESOLUTION}" "${TRANSFORMS[@]}" 2>&1 | tee "${SINGLE_LOG}"
    STATUS="${PIPESTATUS[0]}"
    set -e
    LOGS=("${SINGLE_LOG}")
else
    BEFORE_FILES="$(ls -1 output_*.txt 2>/dev/null || true)"
    set +e
    "${APP}/benchmark.sh" "${RESOLUTION}" "${TRANSFORMS[@]}"
    STATUS=$?
    set -e
    for f in output_*.txt; do
        [[ -f "$f" ]] || continue
        grep -qxF "$f" <<< "${BEFORE_FILES}" && continue
        LOGS+=("$f")
    done

    echo
    echo "==> Full output (benchmark.sh doesn't stream this live for a"
    echo "    parallel run -- same raw output the single-transformation path"
    echo "    shows live, printed here in full instead):"
    for f in "${LOGS[@]}"; do
        echo
        echo "------------------------------------------------------------"
        echo "BENCHMARK DATA: $f"
        echo "------------------------------------------------------------"
        cat "$f"
    done
fi

# ---- paper-Table-4-style summary, built from this run's actual logs ----
# vimz prints Rust std::time::Duration values, whose Debug formatter picks
# whatever unit is most readable (s / ms / µs / ns) rather than a fixed
# one -- e.g. RecursiveSNARK/CompressedSNARK::prove are always seconds
# (these runs take minutes), but CompressedSNARK::verify is almost always
# printed in ms (it's sub-second). Normalize to seconds before formatting
# for display, instead of assuming a unit.
seconds_from_duration() {
    local raw="$1"
    [[ -z "$raw" ]] && return
    if [[ "$raw" =~ ^([0-9.]+)(ns|us|µs|ms|s)$ ]]; then
        local val="${BASH_REMATCH[1]}" unit="${BASH_REMATCH[2]}"
        case "$unit" in
            s)      echo "$val" ;;
            ms)     awk "BEGIN { printf \"%.9f\", ${val} / 1000 }" ;;
            us|µs)  awk "BEGIN { printf \"%.9f\", ${val} / 1000000 }" ;;
            ns)     awk "BEGIN { printf \"%.9f\", ${val} / 1000000000 }" ;;
        esac
    fi
}
fmt_prover() {
    local rec="$1" comp="$2"
    if [[ -z "$rec" || -z "$comp" ]]; then echo "?"; return; fi
    local total; total="$(awk "BEGIN { printf \"%.1f\", ${rec} + ${comp} }")"
    printf '%.1f + %.1f = %s s' "${rec}" "${comp}" "${total}"
}
fmt_verify() {
    local sec="$1"
    if [[ -z "$sec" ]]; then echo "?"; return; fi
    awk "BEGIN { ms = ${sec} * 1000; if (ms < 1000) printf \"%.1f ms\", ms; else printf \"%.2f s\", ${sec} }"
}
fmt_mem() {
    local kb="$1"
    if [[ -z "$kb" ]]; then echo "?"; return; fi
    awk "BEGIN { printf \"%.1f GB\", ${kb} / 1024 / 1024 }"
}

declare -A ROW_PROVER ROW_VERIFY ROW_MEM ROW_EXIT
ANY_FAILED=false
for f in "${LOGS[@]}"; do
    func="$(grep -oP '(?<=Selected function: )\S+' "$f" | tail -1)"
    [[ -n "$func" ]] || continue
    transform="$(transform_for_selected_function "$func")"

    recursive_raw="$(grep -oP 'RecursiveSNARK creation took \K[0-9.]+(ns|us|µs|ms|s)' "$f" | tail -1)"
    compressed_raw="$(grep -oP 'CompressedSNARK::prove: true, took \K[0-9.]+(ns|us|µs|ms|s)' "$f" | tail -1)"
    verify_raw="$(grep -oP 'CompressedSNARK::verify: true, took \K[0-9.]+(ns|us|µs|ms|s)' "$f" | tail -1)"
    recursive="$(seconds_from_duration "${recursive_raw}")"
    compressed="$(seconds_from_duration "${compressed_raw}")"
    verify="$(seconds_from_duration "${verify_raw}")"
    mem_kb="$(grep 'Maximum resident set size' "$f" | awk '{print $NF}')"
    exit_code="$(grep -oP 'Exit status: \K[0-9]+' "$f" | tail -1)"

    ROW_PROVER["$transform"]="$(fmt_prover "${recursive}" "${compressed}")"
    ROW_VERIFY["$transform"]="$(fmt_verify "${verify}")"
    ROW_MEM["$transform"]="$(fmt_mem "${mem_kb}")"
    ROW_EXIT["$transform"]="${exit_code:-?}"
    [[ "${exit_code:-0}" == "0" ]] || ANY_FAILED=true
done

echo
if [[ ${#LOGS[@]} -eq 0 ]]; then
    echo "==> No logs captured -- benchmark.sh may have failed before writing any."
    STATUS=1
else
    TITLE="VIMz Benchmark — ${RESOLUTION} (${PIXEL_DIMS}, ${ROWS}x${PACKED} packed) — Fresh Run"
    echo "${TITLE}"
    printf '%s\n' "${TITLE}" | sed 's/./-/g'
    printf '%-14s %-30s %-12s %-12s\n' "Transformation" "Prover (RecSNARK + Compress)" "Verifier" "Peak Memory"
    for t in "${TRANSFORMS[@]}"; do
        [[ -n "${ROW_PROVER[$t]:-}" ]] || continue
        name="$(display_name_for "$t")"
        exit_note=""
        [[ "${ROW_EXIT[$t]}" == "0" || "${ROW_EXIT[$t]}" == "?" ]] || exit_note="  (exit ${ROW_EXIT[$t]} -- see full output above)"
        printf '%-14s %-30s %-12s %-12s%s\n' \
            "${name}" "${ROW_PROVER[$t]}" "${ROW_VERIFY[$t]}" "${ROW_MEM[$t]}" "${exit_note}"
    done
    if [[ "${ANY_FAILED}" == true ]]; then
        # benchmark.sh's own exit code is unreliable for a parallel run --
        # its last command is `rm -rf .tmp_runs`, not the vimz runs -- so
        # it reads 0 even when a transformation actually failed. Each
        # log's /usr/bin/time -v "Exit status: N" trailer is the real
        # per-run status; trust that over $STATUS.
        STATUS=1
    fi
fi

exit "${STATUS}"
