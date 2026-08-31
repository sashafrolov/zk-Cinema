# Reproducing with Docker

This packages `hyperveritas_impl`'s "Full System" benchmarks — the crop
(Table 3) and grayscale (Table 7) experiments, Brakedown and PST polynomial
commitments — so you don't need Rust nightly, the exact arkworks/plonkish
dependency graph, etc. installed on your host.

**Scope:** only the core `hyperveritas_impl` system (+ its `hyperplonk` /
`plonkish_basefold` git-submodule dependencies). The `comparisons/`
baselines (VerITAS, TilesProof, vimz, rapidsnark) are separate systems
already covered by their own Dockerfiles in the sibling `VerITAS/` and
`Privacy-PreservingProofs4EditedPhotos/` repos — not duplicated here.

## 1. Build

```bash
docker build -t hyperveritas-bench .
```

**Prerequisite:** `hyperplonk/` and `plonkish_basefold/` must already be
checked out (they're git submodules; `COPY` in a Dockerfile can't resolve
gitlinks). If they're empty:
```bash
git submodule update --init --recursive
```

Build takes a while — compiles the full arkworks/plonkish dependency tree
plus 4 example binaries once, so later runs are instant (no rebuild needed
at all — see below).

## 2. Run

```bash
docker run --rm -v hv_images:/data/images hyperveritas-bench --sizes "19 20 21"
```

Or with Compose (same defaults baked into `docker-compose.yml`):

```bash
docker compose build
docker compose run --rm hyperveritas
```

**The volume matters here** — unlike the other two repos, this can
regenerate several GB of synthetic test-image data. Without
`-v hv_images:/data/images`, every `docker run` regenerates it from
scratch. With it, sizes you've already generated are skipped on later runs.

### CLI flags
| Flag | Default | Meaning |
|---|---|---|
| `--sizes` | `"19 20 21"` | Space- or comma-separated `log2(pixel count)` values to benchmark. |
| `--examples` | `"hv_crop_brakedown hv_crop_pst hv_gray_brakedown hv_gray_pst"` | Which example binaries to run. Any of the 28 in `examples/` work (see below), space- or comma-separated. |
| `--real-720p` | off | For size 21 only: overwrite the random square-ish image with a deterministic 720×1280 image padded to 1024×2048 (`gen_720x1280.py`, seeded — same image every time), matching the shape used elsewhere in this project's benchmarking. |
| `--reference-cores` | `96` | Core count to compare this run's hardware against (a C4D machine). Pass `0` to disable the check. |
| `--reference-label` | `C4D (96 cores)` | Name shown in the hardware mismatch warning. |

**Why sizes are a runtime arg here, unlike VerITAS.** `hyperveritas_impl`'s
examples take size as `argv[1]` (`cargo run --release --example X <size>`),
not a compile-time constant — so there's no per-run rebuild at all, just
image-data generation followed by an instant `cargo run` of an already-built
binary.

**Full sweep, matching upstream's non-quick mode:**
```bash
docker run --rm -v hv_images:/data/images hyperveritas-bench \
  --sizes "19 20 21 22 23 24 25" \
  --examples "hv_crop_brakedown hv_crop_pst hv_gray_brakedown hv_gray_pst hv_crop_brakedown_64 hv_crop_brakedown_256 hv_crop_basefold hv_crop_basefold_fri hv_crop_zeromorph"
```
Only the 4 headline examples are pre-built into the image (see Dockerfile);
any other `--examples` name triggers a `cargo build` inside the container on
first use (still cached in the image's writable layer for that container's
lifetime, not persisted across separate `docker run`s).

## 3. What you get

Hardware block first, then per-(example, size) progress — this streams the
Rust program's own `println!`s live (`"starting setup"` → `"setup done!"` →
`"starting prover"` → `"PROVER TIME: ..."` → `"starting verifier"` →
`"PROOF SIZE: ..."` → `"VERIFIER TIME: ..."`), then a summary table:

```
------------------------------------------------------------
HARDWARE (this run)
  CPU:   <model>
  Cores: <N> logical
  RAM:   <N> GB
  ⚠ WARNING: this run used <N> cores vs C4D (96 cores)'s 96.
    Timing numbers below are NOT directly comparable to that run.
------------------------------------------------------------
Sizes:    19 20 21
Examples: hv_crop_brakedown hv_crop_pst hv_gray_brakedown hv_gray_pst
------------------------------------------------------------

====================================================================
Running hv_crop_brakedown  (size 2^19)
====================================================================
...

============================================================
BENCHMARK SUMMARY
============================================================
Run                           Prover                Verifier              Proof Size          Peak Memory
---                           ------                --------              ----------          -----------
hv_crop_brakedown_19          2.41 seconds          0.31 seconds          103400 bytes        1.20 GB
...
============================================================
```

## Bugs found in upstream `hyperveritas.sh` while building this

If you've used the original `hyperveritas.sh` at the repo root, worth
knowing this Docker setup fixes two real issues found while validating it:

1. **Summary table always showed N/A.** It greps for `"Prover Runtime"` /
   `"Verifier Runtime"` / `"Proof Size"`, but the binaries actually print
   `"PROVER TIME:"` / `"VERIFIER TIME:"` / `"PROOF SIZE:"` — different
   wording entirely, so those three columns never matched anything. Fixed
   here with the correct strings (verified against `examples/*.rs` source).
2. **Missing nightly pin for `hyperveritas_impl` itself.** It has no
   `rust-toolchain.toml` (unlike `VerITAS/`), so it depends on
   `hyperveritas.sh` having already run `rustup default nightly` globally.
   Building it fresh with the default *stable* toolchain fails outright
   (`error[E0554]: #![feature] may not be used on the stable release
   channel` — plonkish_backend uses nightly-only attributes). Confirmed by
   hitting this directly before pinning nightly in the Dockerfile.

## Notes / gotchas

- **Non-deterministic data** (except `--real-720p`). `helper.py` uses
  unseeded `numpy.random`, so re-running at a size whose cache was cleared
  proves/verifies a different random image. Fine for timing/memory
  benchmarks, not for bit-for-bit reproducible output.
- **Disk cost scales fast.** Size 25 alone is >1GB *per file* (`Timings25.json`
  is 1.2GB); the full 19-25 sweep is ~6.6GB. The default `--sizes "19 20 21"`
  keeps this modest (well under 1GB).
- **`--examples` names not in the pre-built 4 will compile on first use**
  inside the running container — expect a delay the first time you request
  one, same as a normal `cargo run`.
