## FFmpeg-fidelity checks

| File | Purpose |
| --- | --- |
| `resize.sh` | Batch-resize a directory of frames with `ffmpeg -vf scale=48:27:flags=bilinear` to produce reference outputs to diff against. |
| `simple_binear.py` | Reimplements FFmpeg's bilinear interpolation in NumPy (center sampling, `src = (dst + 0.5) * ratio - 0.5`) and reports the total / per-pixel difference vs OpenCV's `INTER_LINEAR`. CLI: `--width`, `--height`. |
| `resize_package.py` | Generates FFmpeg swscale's fixed-point bilinear **filter positions and coefficients** (`FILTER_BITS = 11`). These are the exact weights needed to reproduce a resize inside a circuit. Imported by `freivalds_resizing.ipynb`. |
| `spatial_and_frequent_domain_compare.py.py` | Compares two images (e.g. a plain resize vs. one with an injected high-frequency component) with per-channel pixel-difference heatmaps and a per-channel 2-D DCT analysis. |
| `perceptual_quality_validation.py` | `PerceptualQualityValidator`: compares two images on CSF-weighted DCT energy, structure tensors, LBP / GLCM texture, and Gabor edge coherence, then checks the differences against fixed thresholds. Used to argue an edit is perceptually faithful, not just numerically close. |

## Reverse-engineering FFmpeg filters as linear operators

Recover the linear operator an FFmpeg filter applies (by probing its impulse
/ identity response), re-apply it, and measure the residual vs FFmpeg's own
output — i.e. how well the edit can be expressed as a public linear filter a
circuit can prove. All expect `frame0_original.png` (and, for blur,
`frame0_ffmpeg_blur_lossless.png`) in the working directory and need `ffmpeg`
+ `opencv-python` on `PATH`.

| File | Purpose |
| --- | --- |
| `reverse_ffmpeg_filter.py` | `gblur` (σ=10): recovers FFmpeg's point-spread function from a float32 impulse (radius 80), re-blurs with `cv2.filter2D` + edge-clamp, reports per-channel / whole-image diff and what fraction of the residual sits within a kernel-radius of the border. Saves `ffmpeg_gblur_kernel.npy`. |
| `reverse_ffmpeg_gblur_filter.py` | Same recovery, run over frames 0–10 extracted from `short_video.mp4`, with per-frame and averaged metrics. |
| `reverse_ffmpeg_grayscale_filter.py` | Grayscale as a pointwise map: least-squares fit of `(wR, wG, wB, bias)` against `ffmpeg format=gray`, contrasted with the exact integer BT.601 formula `(299R+587G+114B)/1000` (via `geq`). |
| `reverse_ffmpeg_resize_filter.py` | Downscale as separable `Rv · img · Rhᵀ`: recovers `Rv`/`Rh` per channel by scaling a 16-bit identity image. Targets `flags=area` (genuinely linear); shows `fast_bilinear` is *not* cleanly linear (≈57/255 gap) so it is the wrong proof target. Saves `ffmpeg_resize_matrices.npz`. |

## Circuit re-implementations (Rust → Python) vs FFmpeg

Port the exact in-circuit fixed-point math (from
`../neutronnova_implementation/.../freivalds_vector_generator` and the
Spartan2 `implement_video_edit` example) to Python and compare `F_circuit(X)`
straight to FFmpeg — no reverse-engineering. Same `frame0_*` inputs.

| File | Purpose |
| --- | --- |
| `rust_reimplement_gblur.py` | Fixed-point kernel `floor(φ·2³²)`, radius 30, edge-clamp band matrix with overflow folding, `V·X·H` then `/S²`. Reports the circuit "as-written" (`V·X·H`) and "fixed" (`V·X·Hᵀ`) — the horizontal matrix should be transposed at the asymmetric boundary. |
| `rust_reimplement_grayscale.py` | Integer BT.601 `(r·299+g·587+b·114)/1000`; expects bit-exact vs `ffmpeg geq`, ±1 vs `format=gray`. |
| `rust_reimplement_resize.py` | `create_resize_matrix_impl` (`FILTER_BITS=16`); for exact 2× it degenerates to point sampling (`orig[::2, ::2]`). Compared against FFmpeg `neighbor` / `fast_bilinear` / `area` / `bilinear` / `bicubic`. |

## Signal-processing / sampling-theory demos

| File | Purpose |
| --- | --- |
| `2d_dft.py` | Zero-pads 2-D DCT coefficients to larger transform sizes and measures energy preservation; searches for the minimum DCT size that preserves 99.9% of the energy. Background for the frequency-domain video representation. |
| `demonstrate_sampling_theorem.py` | Aliasing demo: 40 Hz and 80 Hz tones sampled at 64 Hz, showing the reconstructed signal collapses to the aliased frequencies. |

## Circuit input preparation

| File | Purpose |
| --- | --- |
| `decompose_image.py` | Splits an RGB PNG into separate R / G / B integer matrices written as space-delimited `.txt` (the matrix format the ZK circuits consume). |

## Notebooks — Freivalds'-algorithm edit experiments

These prototype verifiable convolutions/resizes via Freivalds' randomized
matrix-product check, and compare the result against FFmpeg. Related to the
Table 1 numbers.

| Notebook | Purpose |
| --- | --- |
| `freivalds_blurring.ipynb` | Gaussian blur (`sigma = 10`) factored so a blurred image is `H · Image · W`; verified with a random probe vector via Freivalds. Kernel logic copied from FFmpeg's `gblur`. |
| `Freivald's Blurring 2.ipynb` | Second pass / cleanup of the blur-via-Freivalds experiment. |
| `gblur_notebook.ipynb` | Gaussian blur exploration, parameters lifted from FFmpeg's `gblur` (separable vertical/horizontal passes, 8-bit channels). |
| `avgblur.ipynb` | Same idea for FFmpeg's box (`avgblur`) filter. |
| `freivalds_resizing.ipynb` | Resize as a matrix product `H · R · W` (with `H`, `W` precomputable from `resize_package.py`), provable as `(aH) · r · (Wb) = a · r_resize · b`. |
| `edge_detection_experiments.ipynb` | Edge-detection filter experiments over a directory of frames. |
| `Video Compression Basic Experiments.ipynb` | Decomposes the "Big Buck Bunny" test video into frames and runs basic compression experiments. |
