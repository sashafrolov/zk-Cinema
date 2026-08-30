#!/usr/bin/env python3

import argparse
import os
import re
import subprocess
import time
import numpy as np
import cv2
from scripts.util import generate_circuit, generate_circuit_input, resize_image, tile_image

# Parses the "Maximum resident set size (kbytes): N" line out of `/usr/bin/time -v` output.
# Same benchmarking approach used by HyperVerITAS/comparisons/TilesProof's generate_proof_*.py.
PEAK_RSS_RE = re.compile(r'Maximum resident set size \(kbytes\):\s*(\d+)')


def pad_width_to_composite(image):
    """
    Pad image width by 1 (replicate last column) if (width-1) is prime,
    so that (width-1) becomes highly composite and allows more resize options.
    """
    h, w, c = image.shape
    if (w - 1) == 1:
        return image
    # check if (w-1) is prime — pad if so
    n = w - 1
    is_prime = n > 1 and all(n % i != 0 for i in range(2, int(n**0.5) + 1))
    if is_prime:
        print(f'[pad] width={w} → width-1={n} is prime, padding to {w+1}')
        last_col = image[:, -1:, :]
        image = np.concatenate([image, last_col], axis=1)
    return image


def run_timed_step(name, command):
    """
    Runs `command` under `/usr/bin/time -v`, so we get both the wall-clock
    elapsed time and the peak RSS (memory) of the (sub)process tree it spawns.
    :param name: label for the step, used only in error messages / logging
    :param command: shell command to run
    :return: (elapsed_seconds: float, peak_kb: int or None)
    """
    wrapped_command = f'/usr/bin/time -v {command}'
    start = time.time()
    res = subprocess.run(wrapped_command, shell=True, universal_newlines=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    elapsed = time.time() - start

    if res.returncode != 0:
        raise Exception(f'Error in command: {command}\n{res.stderr}')

    match = PEAK_RSS_RE.search(res.stderr)
    peak_kb = int(match.group(1)) if match else None

    mem_str = f', peak {peak_kb / 1024:.1f} MB' if peak_kb is not None else ' (peak memory unavailable — is `time` installed?)'
    print(f'Command {name} executed successfully ({elapsed:.2f}s{mem_str})')
    return elapsed, peak_kb


def tile_proof(tile_idx, pot_path):
    """
    Generate and verify the proof for a single tile circuit, timing and
    memory-profiling every step.
    :param tile_idx: index of the tile to generate the proof for
    :param pot_path: path to the pot file
    :return: dict of per-step (elapsed_seconds, peak_kb) plus the proof.json size in bytes
    """
    circuit_name = f'tile_{tile_idx}'
    input_path = f'./input/tile_{tile_idx}.json'

    print('\n====================================')
    print(f'Generating proof for tile {tile_idx}')

    steps = {
        'COMPILE': f'./scripts/compile_circuit.sh ./circuits/tiles/{circuit_name}.circom {input_path}',
        'SETUP': f'./scripts/proving_system/setup_prover.sh {circuit_name} {pot_path}',
        'PROVE': f'./scripts/proving_system/prover.sh {circuit_name}',
        'VERIFY': f'./scripts/proving_system/verifier.sh {circuit_name}',
    }

    stats = {}
    for name, command in steps.items():
        stats[name] = run_timed_step(name, command)

    proof_path = f'./output/snarkjs_circuit/{circuit_name}/proof.json'
    stats['proof_size_bytes'] = os.path.getsize(proof_path)

    return stats


def get_hardware_info():
    """
    Best-effort CPU/RAM info from /proc (Linux only, which is all this
    Docker image targets). Missing fields are returned as None rather
    than raising, since this is informational, not load-bearing.
    """
    cpu_count = os.cpu_count()

    cpu_model = None
    try:
        with open('/proc/cpuinfo') as f:
            for line in f:
                if line.lower().startswith('model name'):
                    cpu_model = line.split(':', 1)[1].strip()
                    break
    except OSError:
        pass

    mem_total_gb = None
    try:
        with open('/proc/meminfo') as f:
            for line in f:
                if line.startswith('MemTotal:'):
                    mem_total_gb = int(line.split()[1]) / 1024 / 1024  # kB -> GB
                    break
    except OSError:
        pass

    return {'cpu_count': cpu_count, 'cpu_model': cpu_model, 'mem_total_gb': mem_total_gb}


def print_hardware_summary(reference_cores=None, reference_label='reference machine'):
    """
    Prints what this run actually executed on, and — since these are
    wall-clock/CPU-bound benchmarks — flags it loudly when the core count
    doesn't match whatever machine you're comparing against, since the
    Prover/Verifier numbers above are not meaningfully comparable otherwise.
    """
    info = get_hardware_info()
    cores_str = info['cpu_count'] if info['cpu_count'] is not None else 'unknown'
    mem_str = f'{info["mem_total_gb"]:.1f} GB' if info['mem_total_gb'] else 'unknown'

    print('\n' + '-' * 60)
    print('HARDWARE (this run)')
    print(f'  CPU:   {info["cpu_model"] or "unknown"}')
    print(f'  Cores: {cores_str} logical')
    print(f'  RAM:   {mem_str}')

    if reference_cores is not None:
        if info['cpu_count'] is None:
            print(f'  ⚠ Could not detect core count to compare against {reference_label} ({reference_cores} cores).')
        elif info['cpu_count'] != reference_cores:
            print(f'  ⚠ WARNING: this run used {info["cpu_count"]} cores vs {reference_label}\'s {reference_cores}.')
            print(f'    Timing numbers below are NOT directly comparable to that run.')
        else:
            print(f'  ✓ Core count matches {reference_label} ({reference_cores}).')
    print('-' * 60)


def print_benchmark_summary(scheme_name, tile_stats):
    """
    Aggregates per-tile stats into a single row, in the same shape as the
    HyperVerITAS comparison table (Scheme / Prover / Verifier / Proof Size / Peak Memory).

    Prover   = sum of COMPILE + SETUP + PROVE wall-clock time across all tiles
               (circuit compilation + trusted setup + proving, end-to-end cost
               of producing a proof for this image at this resolution)
    Verifier = sum of VERIFY wall-clock time across all tiles
    Proof Size = sum of every tile's proof.json size
    Peak Memory = the single highest peak RSS seen across any step of any tile
               (tiles are proved sequentially here, so this reflects the real
               peak — not summed, since the processes don't run concurrently)
    """
    prover_time = sum(s['COMPILE'][0] + s['SETUP'][0] + s['PROVE'][0] for s in tile_stats)
    verifier_time = sum(s['VERIFY'][0] for s in tile_stats)
    proof_size = sum(s['proof_size_bytes'] for s in tile_stats)
    peak_kb_values = [v for s in tile_stats for step in ('COMPILE', 'SETUP', 'PROVE', 'VERIFY')
                       for v in [s[step][1]] if v is not None]
    peak_mem = max(peak_kb_values) if peak_kb_values else None

    def fmt_time(s):
        return f'{s:.1f} sec' if s < 120 else f'{s / 60:.1f} min'

    def fmt_size(b):
        return f'{b / 1024:.1f} KB' if b < 1024 * 1024 else f'{b / 1024 / 1024:.1f} MB'

    def fmt_mem(kb):
        return 'n/a' if kb is None else (f'{kb / 1024:.1f} MB' if kb < 1024 * 1024 else f'{kb / 1024 / 1024:.2f} GB')

    row = [scheme_name, fmt_time(prover_time), fmt_time(verifier_time), fmt_size(proof_size), fmt_mem(peak_mem)]
    headers = ['Scheme', 'Prover', 'Verifier', 'Proof Size', 'Peak Memory']
    widths = [max(len(h), len(r)) for h, r in zip(headers, row)]

    def fmt_row(cells):
        return '  '.join(c.ljust(w) for c, w in zip(cells, widths))

    print('\n' + '=' * 60)
    print('BENCHMARK SUMMARY')
    print(f'({len(tile_stats)} tiles)')
    print(fmt_row(headers))
    print(fmt_row(row))
    print('=' * 60)


def generate_proof(image_path, tiles_num, rh, rw, POT_PATH, scheme_name=None,
                    reference_cores=None, reference_label='reference machine'):
    """
    Generate the proof for the resize and hash circuit
    :param image_path: path to the image to resize and hash
    :param tiles_num: number of tiles to split the image into
    :param rh: resize height
    :param rw: resize width
    :param POT_PATH: path to the pot file
    :param scheme_name: label used in the printed benchmark summary row
    :param reference_cores: core count of a reference machine to flag mismatches against
    :param reference_label: name of that reference machine, for the printed warning
    """
    image_name = image_path.split('/')[-1].split('.')[0]
    print(f'GENERATING PROOF FOR IMAGE {image_name} WITH {tiles_num} TILES')
    print_hardware_summary(reference_cores, reference_label)

    CIRCUIT_TEMPLATE = './circuits/base/resize_and_hash.circom'
    image = cv2.imread(image_path, cv2.IMREAD_COLOR)
    image = pad_width_to_composite(image)
    tiles = tile_image(image, tiles_num)

    tile_stats = []
    for i, tile in enumerate(tiles):
        resize_tile = resize_image(tile, rh, rw)
        generate_circuit_input(tile, resize_tile, f'tile_{i}.json')

        input_parameters = {'HFULL': tile.shape[0],
                             'WFULL': tile.shape[1],

                             'HRESIZE': resize_tile.shape[0],
                             'WRESIZE': resize_tile.shape[1]}
        generate_circuit(input_parameters, CIRCUIT_TEMPLATE, f'tile_{i}')
        tile_stats.append(tile_proof(i, POT_PATH))

    if scheme_name is None:
        scheme_name = f'{image_name}_{tiles_num}tiles_{rw}x{rh}'
    print_benchmark_summary(scheme_name, tile_stats)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description='Generate proof for an image circuit.')

    parser.add_argument('--image', type=str, required=True, help='Path to the image.')
    parser.add_argument('--N', type=int, required=True, help='Number of tiles to split the image into.')
    parser.add_argument('--height', type=int, required=True, help='Resize height.')
    parser.add_argument('--width', type=int, required=True, help='Resize width.')
    parser.add_argument('--pot', type=str, required=True, help='Path to the pot file.')
    parser.add_argument('--scheme-name', type=str, default=None,
                         help='Label for the benchmark summary row (default: derived from image/params).')
    parser.add_argument('--reference-cores', type=int, default=96,
                         help='Core count of the machine you are comparing timings against '
                              '(default: 96, matching the C4D benchmark machine). Pass 0 to disable the check.')
    parser.add_argument('--reference-label', type=str, default='C4D (96 cores)',
                         help='Name of the reference machine, used in the mismatch warning.')

    args = parser.parse_args()

    generate_proof(args.image, args.N, args.height, args.width, args.pot, args.scheme_name,
                    reference_cores=(args.reference_cores or None), reference_label=args.reference_label)
