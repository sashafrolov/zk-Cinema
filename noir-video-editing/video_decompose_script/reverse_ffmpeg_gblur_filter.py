"""
Reverse-engineer the linear filter that ffmpeg's gblur applies, then re-apply
it and measure how far the result is from ffmpeg's own output.

Method: measure ffmpeg's impulse response (point-spread function).
  Feed a single bright pixel through `gblur` and read the blurred result -- that
  IS the convolution kernel ffmpeg applies. We use a 16-bit impulse so the
  kernel tails survive quantization (an 8-bit impulse has peak < 1 and rounds to
  zero). The recovered kernel is a plain linear FIR filter: the thing you'd make
  public and implement in-circuit.

Why it can't match perfectly: ffmpeg gblur is an IIR approximation with its own
boundary handling, so a finite FIR kernel with edge-clamp differs slightly --
mostly near the image borders. That residual is what we report.
"""
import cv2
import numpy as np
import subprocess
import os

VIDEO_PATH  = "short_video.mp4"   # source video the frames are extracted from
TEMP_DIR    = "frames_tmp"        # holds frame_x_original / frame_x_ffmpeg_blur_lossless
FRAME_START = 0
FRAME_END   = 10                  # inclusive
SIGMA = 10          # matches how frame0_ffmpeg_blur_lossless.png was generated
STEPS = 1
IMPULSE_SIZE = 257  # must comfortably exceed the kernel support
RADIUS = 80         # kernel radius; large enough to capture the Gaussian tails


def extract_frame(video, idx, out_path):
    """Extract a single 0-indexed frame as a lossless RGB PNG (the source X)."""
    subprocess.run(
        ["ffmpeg", "-y", "-i", video,
         "-vf", f"select=eq(n\\,{idx})", "-vsync", "0", "-frames:v", "1",
         "-pix_fmt", "rgb24", out_path],
        capture_output=True, check=True)


def ffmpeg_gblur_png(input_path, output_path, sigma=SIGMA, steps=STEPS):
    """Apply ffmpeg gblur to a PNG, lossless PNG output (Y = ffmpeg(X))."""
    subprocess.run(
        ["ffmpeg", "-y", "-i", input_path,
         "-vf", f"gblur=sigma={sigma}:steps={steps}", output_path],
        capture_output=True, check=True)


def reverse_ffmpeg_gblur_filter(sigma=SIGMA, steps=STEPS, radius=RADIUS):
    """
    Recover ffmpeg's linear kernel via its impulse response, measured in FLOAT32
    (raw video) so the kernel is exact -- a 16-bit/8-bit impulse quantizes the
    tails and visibly degrades the match. Returns (kernel, shape).
    """
    size, c = IMPULSE_SIZE, IMPULSE_SIZE // 2
    imp = np.zeros((size, size), np.float32)
    imp[c, c] = 1.0
    imp.tofile("/tmp/_imp.raw")
    subprocess.run(
        ["ffmpeg", "-y", "-f", "rawvideo", "-pix_fmt", "grayf32le",
         "-s", f"{size}x{size}", "-i", "/tmp/_imp.raw",
         "-vf", f"gblur=sigma={sigma}:steps={steps}",
         "-f", "rawvideo", "-pix_fmt", "grayf32le", "/tmp/_imp_blur.raw"],
        capture_output=True, check=True)
    psf = np.fromfile("/tmp/_imp_blur.raw", dtype=np.float32).reshape(size, size).astype(np.float64)

    kernel = psf[c - radius:c + radius + 1, c - radius:c + radius + 1].copy()
    kernel /= kernel.sum()          # normalize DC gain to exactly 1
    return kernel, kernel.shape


def apply_filter(channel, kernel):
    out = cv2.filter2D(channel.astype(np.float64), -1, kernel,
                       borderType=cv2.BORDER_REPLICATE)   # edge-clamp padding
    return np.clip(np.round(out), 0, 255).astype(np.uint8)


def compare(name, a, b):
    diff = np.abs(a.astype(np.int32) - b.astype(np.int32))
    n = a.size
    mse = (diff.astype(np.float64) ** 2).mean()
    psnr = float("inf") if mse == 0 else 10 * np.log10(255 ** 2 / mse)
    print(f"  {name}: max={diff.max()} mean={diff.mean():.4f} "
          f"px>0={(diff>0).sum()}/{n} px>1={(diff>1).sum()} px>2={(diff>2).sum()} "
          f"PSNR={psnr:.2f}dB")


def process_frame(idx, kernel, size):
    """Extract frame `idx`, blur it two ways, and return whole-image diff metrics."""
    orig_path = os.path.join(TEMP_DIR, f"frame_{idx}_original.png")
    blur_path = os.path.join(TEMP_DIR, f"frame_{idx}_ffmpeg_blur_lossless.png")
    extract_frame(VIDEO_PATH, idx, orig_path)
    ffmpeg_gblur_png(orig_path, blur_path)

    orig = cv2.imread(orig_path)
    blur = cv2.imread(blur_path)
    assert orig is not None, f"missing {orig_path}"
    assert blur is not None, f"missing {blur_path}"
    assert orig.shape == blur.shape, f"shape mismatch {orig.shape} vs {blur.shape}"

    # Re-blur the original with the recovered filter, per channel.
    recomputed = np.zeros_like(blur)
    for ch in range(3):
        recomputed[:, :, ch] = apply_filter(orig[:, :, ch], kernel)

    diff = np.abs(recomputed.astype(np.int32) - blur.astype(np.int32))
    npix = orig.shape[0] * orig.shape[1]
    any_diff = (diff > 0).any(axis=2)
    mse = (diff.astype(np.float64) ** 2).mean()
    psnr = float("inf") if mse == 0 else 10 * np.log10(255 ** 2 / mse)
    return {
        "npix":     npix,
        "exact":    100.0 * (npix - any_diff.sum()) / npix,
        "px_gt0":   int(any_diff.sum()),
        "px_gt1":   int((diff > 1).any(axis=2).sum()),
        "px_gt2":   int((diff > 2).any(axis=2).sum()),
        "max":      int(diff.max()),
        "mean":     float(diff.mean()),
        "psnr":     psnr,
    }


def main():
    os.makedirs(TEMP_DIR, exist_ok=True)

    # 1. Recover the linear filter once -- ffmpeg gblur's impulse response depends
    #    only on (sigma, steps), not on frame content, so it is reused for every
    #    frame. gblur is channel-independent, so one kernel covers R, G and B.
    kernel, size = reverse_ffmpeg_gblur_filter()
    print("=== Recovered linear filter (ffmpeg gblur impulse response) ===")
    print(f"  size = {size[0]} x {size[1]}   (radius {size[0]//2})")
    print(f"  sum={kernel.sum():.6f}  peak={kernel.max():.6f}  min={kernel.min():.6f}")
    np.save("ffmpeg_gblur_kernel.npy", kernel)
    print("  saved kernel -> ffmpeg_gblur_kernel.npy\n")

    # 2. Loop over frames, comparing recovered-filter output vs ffmpeg per frame.
    print(f"=== Recovered-filter vs ffmpeg, frames {FRAME_START}..{FRAME_END} ===")
    rows = []
    for idx in range(FRAME_START, FRAME_END + 1):
        m = process_frame(idx, kernel, size)
        rows.append(m)
        print(f"  frame {idx:>2}: exact={m['exact']:6.2f}%  max={m['max']:>3}  "
              f"mean={m['mean']:.4f}  PSNR={m['psnr']:.2f}dB  "
              f"px>1={m['px_gt1']}/{m['npix']}")

    # 3. Average across frames.
    n = len(rows)
    print(f"\n=== Average over {n} frames ({FRAME_START}..{FRAME_END}) ===")
    print(f"  exact pixel match: {np.mean([r['exact'] for r in rows]):.2f}%")
    print(f"  mean abs diff:     {np.mean([r['mean'] for r in rows]):.5f}")
    print(f"  max abs diff:      {max(r['max'] for r in rows)} (worst-case over frames)")
    print(f"  avg PSNR:          {np.mean([r['psnr'] for r in rows]):.2f} dB")
    print(f"  px>0 (avg):        {np.mean([r['px_gt0'] for r in rows]):.1f}/{rows[0]['npix']}")
    print(f"  px>1 (avg):        {np.mean([r['px_gt1'] for r in rows]):.1f}/{rows[0]['npix']}")


if __name__ == "__main__":
    main()
