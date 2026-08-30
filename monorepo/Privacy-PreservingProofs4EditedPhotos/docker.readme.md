# Reproducing with Docker

This packages the whole proof-generation pipeline (circom → snarkjs trusted
setup → prove → verify) into a container, so you don't need circom, Node 16,
Python/TensorFlow, GMP, nasm, etc. installed on your host.

## 1. Build

```bash
docker build -t edited-photo-proofs .
```

Takes a few minutes (builds circom from source, installs TensorFlow, etc.).
Rebuild whenever `Dockerfile`, `generate_proof.py`, or `scripts/` change.

Optional: build with the native [rapidsnark](https://github.com/iden3/rapidsnark)
prover instead of falling back to `snarkjs` for the `PROVE` step (faster
proving, slower/heavier build):

```bash
docker build --target runtime-rapidsnark -t edited-photo-proofs:rapidsnark .
```

## 2. Run

```bash
docker run --rm \
  -v ptau_data:/data/ptau \
  -v $(pwd)/output:/app/output \
  edited-photo-proofs \
  --image test/frame_720x1080.png --N 24 --height 12 --width 241
```

Or with Compose (same thing, flags baked into `docker-compose.yml`):

```bash
docker compose build
docker compose run --rm prover
```

**What the two `-v` mounts are for:**
- `ptau_data:/data/ptau` — a Docker-managed named volume caching the
  ~1.2GB Powers-of-Tau file. Downloaded once (from Polygon's Hermez/zkEVM
  bucket) on first run, reused on every run after.
- `$(pwd)/output:/app/output` — bind-mounts your host's `./output` dir into
  the container, so generated circuits/proofs land directly on your host
  instead of vanishing when the container exits. **Run from the repo root**
  so `$(pwd)/output` resolves correctly.

### CLI flags (passed after the image name)
| Flag | Required | Meaning |
|---|---|---|
| `--image` | yes | Path to the image, relative to the repo (baked into the image under `test/`, or mount your own). |
| `--N` | yes | Number of tiles to split the image into. |
| `--height`, `--width` | yes | Resize target **per tile** (not the whole image) — see constraint below. |
| `--pot` | no | Path to a ptau file. Omit it and the entrypoint auto-fetches/generates one at `/data/ptau/pot20_final.ptau`. |
| `--scheme-name` | no | Label for the benchmark summary row. Default: derived from image name + params. |
| `--reference-cores` | no | Core count to compare this run's hardware against (default `96`, i.e. a C4D machine). Pass `0` to disable the check. |
| `--reference-label` | no | Name shown in the hardware mismatch warning (default `C4D (96 cores)`). |

**Resize constraint:** `--height`/`--width` apply to each *tile*, not the
full image, and the circuit requires `(tile_dim - 1) % (target_dim - 1) == 0`.
Changing `--N` changes tile size, which can invalidate a previously-working
`--height`/`--width`. If you hit a `ValueError` listing valid divisors, pick
from that list (or pick a different `--N`).

## 3. What you get

Output streams live (line-buffered). The hardware block prints immediately,
before any tile work starts, so you know right away whether this machine is
comparable to whatever you're benchmarking against:

```
GENERATING PROOF FOR IMAGE frame_720x1080 WITH 24 TILES

------------------------------------------------------------
HARDWARE (this run)
  CPU:   <model>
  Cores: <N> logical
  RAM:   <N> GB
  ⚠ WARNING: this run used <N> cores vs C4D (96 cores)'s 96.
    Timing numbers below are NOT directly comparable to that run.
------------------------------------------------------------
```

...then, after all tiles finish (COMPILE/SETUP/PROVE/VERIFY per tile):

```
============================================================
BENCHMARK SUMMARY
(<N> tiles)
Scheme                          Prover    Verifier  Proof Size  Peak Memory
<image>_<N>tiles_<w>x<h>        36.8 min  12.3 sec  18.9 KB     6.20 GB
============================================================
```

- **Prover** = sum of COMPILE + SETUP + PROVE wall-clock time across all tiles.
- **Verifier** = sum of VERIFY wall-clock time across all tiles.
- **Proof Size** = sum of every tile's `proof.json` size.
- **Peak Memory** = the single highest peak RSS seen across any step of any
  tile (tiles run sequentially, so this is the real peak — not a sum).

Proofs land in `./output/snarkjs_circuit/tile_*/proof.json` on your host.

