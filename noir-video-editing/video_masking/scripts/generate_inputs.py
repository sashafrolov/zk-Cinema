#!/usr/bin/env python3
"""Generate a Prover.toml for the video_masking circuit.

Produces a random original image and its correctly center-masked edit, so the
circuit's constraints are satisfied. Mirrors the dimensions/mask defined in
src/main.nr.
"""
import pathlib
import random
import tomli_w

IMAGE_HEIGHT = 720
IMAGE_WIDTH = 1280
MASK_SIZE = 50
MASK_ROW_START = (IMAGE_HEIGHT - MASK_SIZE) // 2
MASK_ROW_END = MASK_ROW_START + MASK_SIZE
MASK_COL_START = (IMAGE_WIDTH - MASK_SIZE) // 2
MASK_COL_END = MASK_COL_START + MASK_SIZE


def main():
    original = [[random.randint(0, 255) for _ in range(IMAGE_WIDTH)]
                for _ in range(IMAGE_HEIGHT)]

    # edited = original with the center MASK_SIZE x MASK_SIZE block zeroed.
    edited = [row[:] for row in original]
    for i in range(MASK_ROW_START, MASK_ROW_END):
        for j in range(MASK_COL_START, MASK_COL_END):
            edited[i][j] = 0

    prover_inputs = {
        "original_image": [[str(v) for v in row] for row in original],
        "edited_image": [[str(v) for v in row] for row in edited],
    }

    pathlib.Path("Prover.toml").write_bytes(
        tomli_w.dumps(prover_inputs).encode("utf-8"))
    print("Wrote Prover.toml "
          f"({IMAGE_HEIGHT}x{IMAGE_WIDTH}, mask "
          f"[{MASK_ROW_START}:{MASK_ROW_END}, {MASK_COL_START}:{MASK_COL_END}])")


if __name__ == "__main__":
    main()
