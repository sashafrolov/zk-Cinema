# `monorepo/` — Dockerized baseline reproductions

Self-contained Docker builds for the four baseline systems the zk-Cinema
paper benchmarks against (the numbers behind the comparison table). Each subdirectory is a lightly-patched copy of an
upstream repo plus a `Dockerfile`, `docker-compose.yml`, `entrypoint.sh`, and
a `docker.readme.md` — so you can reproduce that system's numbers without
installing its (often conflicting) Rust nightly / Node 16 / circom /
TensorFlow toolchains on the host.

## Prerequisites

Docker Engine + the Compose plugin. On Debian 12 you can use the helper:

```bash
sudo ./install_docker.sh
```

Everything else (compilers, provers, trusted-setup files, sample data) lives
inside the images or in Docker-managed volumes.

## The four systems

| Directory | System | What it proves | Image | Quick run |
| --- | --- | --- | --- | --- |
| `vimz/` | VIMz | Image transformations (grayscale, crop, blur, resize, contrast, brightness, sharpness) via folded SNARKs | `vimz-proof` | `docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/results:/results" vimz-proof HD grayscale crop` |
| `HyperVerITAS/` | HyperVerITAS | "Full System" crop + grayscale proofs over a Boolean-hypercube polynomial IOP, with Brakedown and PST commitments | `hyperveritas-bench` | `docker run --rm -v hv_images:/data/images hyperveritas-bench --sizes "19 20 21"` |
| `VerITAS/` | VerITAS | FRI / plonky2 SNARK proving knowledge of a Poseidon-committed image hash | `veritas-proof` | `docker run --rm veritas-proof --pixels 2764800 --exponent 8` |
| `Privacy-PreservingProofs4EditedPhotos/` | "Trust Nobody" | Full circom → snarkjs trusted setup → prove → verify pipeline for a tiled edited-photo proof, keeping the original image private | `edited-photo-proofs` | `docker run --rm -v ptau_data:/data/ptau -v "$PWD/output:/app/output" edited-photo-proofs --image test/frame_720x1080.png --N 24 --height 12 --width 241` |

Each also runs via `docker compose build && docker compose run --rm <service>`
with the defaults from its `docker-compose.yml`.

**Read the per-directory `docker.readme.md` before running** — it documents
the build-time knobs, the volumes, which paper table each run maps to, and
the expected runtime (some builds/runs take minutes to finish even on a very capable instance).

## Upstream projects

All four are unmodified-in-spirit copies of their authors' released artifacts;
we only added the Docker scaffolding. Credit and citations belong to the
original authors.

| System | Authors | Paper | Upstream |
| --- | --- | --- | --- |
| VIMz | Stefan Dziembowski, Shahriar Ebrahimi, Parisa Hassanizadeh | [ePrint 2024/1063](https://eprint.iacr.org/2024/1063), PoPETs 2025 | <https://github.com/zero-savvy/vimz> |
| HyperVerITAS | Garrett Greiner &lt;garrett.greiner@utah.edu&gt;, Toshi Mowery, Pratik Soni (Univ. of Utah) | [ePrint 2026/641](https://eprint.iacr.org/2026/641), PoPETs 2026 | <https://github.com/glgreiner/HyperVerITAS> |
| VerITAS | Trisha Datta, Binyi Chen, Dan Boneh (Stanford) | [ePrint 2024/1066](https://eprint.iacr.org/2024/1066), IEEE S&P 2025 | <https://github.com/zk-VerITAS/VerITAS> |
| "Trust Nobody" | Pierpaolo Della Monica, Ivan Visconti, Andrea Vitaletti, Marco Zecchini (Sapienza Univ. of Rome) | [ePrint 2024/1074](https://eprint.iacr.org/2024/1074), IEEE S&P 2025 | <https://github.com/pierpaolodm/Privacy-PreservingProofs4EditedPhotos> |

