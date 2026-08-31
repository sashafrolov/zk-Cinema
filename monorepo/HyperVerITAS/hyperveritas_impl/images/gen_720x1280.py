import numpy as np
import json

REAL_ROWS = 720
REAL_COLS = 1280
PAD_ROWS  = 1024   # next power of 2 above 720
PAD_COLS  = 2048   # next power of 2 above 1280

np.random.seed(42)

# Generate real 720x1280 RGB image
img = np.random.randint(0, 256, size=(REAL_ROWS, REAL_COLS, 3), dtype=np.uint8)

# Pad to 1024x2048 with zeros
padded = np.zeros((PAD_ROWS, PAD_COLS, 3), dtype=np.uint8)
padded[:REAL_ROWS, :REAL_COLS, :] = img

R = padded[:, :, 0].flatten().tolist()
G = padded[:, :, 1].flatten().tolist()
B = padded[:, :, 2].flatten().tolist()

assert len(R) == PAD_ROWS * PAD_COLS == 2**21

# Timings21.json — imgToJSON convention: "rows"=width (numpy cols), "cols"=height (numpy rows)
timings = {"rows": PAD_COLS, "cols": PAD_ROWS, "R": R, "G": G, "B": B}
with open("Timings21.json", "w") as f:
    json.dump(timings, f)
print("Written Timings21.json")

# Gray21.json — grayscale (Y = 0.3R + 0.59G + 0.11B), same padding
gray_vals = [int(round(0.3*R[i] + 0.59*G[i] + 0.11*B[i])) for i in range(len(R))]
gray = {"rows": PAD_COLS, "cols": PAD_ROWS, "R": gray_vals, "G": gray_vals, "B": gray_vals}
with open("Gray21.json", "w") as f:
    json.dump(gray, f)
print("Written Gray21.json")

# Crop21.json — match helper.py logic for size=21 (odd):
# makeCrop(0, 0, 2^dim1, 2^dim1) = (0,0,1024,1024) → 1024x1024 = 2^20 pixels
CROP_R = PAD_ROWS   # 1024
CROP_C = PAD_ROWS   # 1024
crop_R = padded[:CROP_R, :CROP_C, 0].flatten().tolist()
crop_G = padded[:CROP_R, :CROP_C, 1].flatten().tolist()
crop_B = padded[:CROP_R, :CROP_C, 2].flatten().tolist()
crop = {"rows": CROP_R, "cols": CROP_C, "R": crop_R, "G": crop_G, "B": crop_B}
with open("Crop21.json", "w") as f:
    json.dump(crop, f)
print("Written Crop21.json")
print(f"\nImage: {REAL_ROWS}x{REAL_COLS} padded to {PAD_ROWS}x{PAD_COLS} = 2^21 pixels")
print(f"Crop region: {CROP_R}x{CROP_C} = 2^20 pixels")
