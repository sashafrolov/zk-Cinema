// Prove that `edited_image` is the correct "center mask" of a private
// `original_image`: the central MASK_SIZE x MASK_SIZE block is blacked out (0)
// and every other pixel is preserved exactly.
//
// Masking is an element-wise operation, so -- unlike the gblur circuit -- there
// is no matrix multiply and hence no Freivalds check: one equality constraint
// per pixel is all that is required.
//
// Images are single-channel (one Field per pixel, 0..=255), matching the other
// video-editing circuits. For RGB, run the circuit once per channel.

global IMAGE_HEIGHT: u32 = 720;
global IMAGE_WIDTH: u32 = 1280;
global MASK_SIZE: u32 = 50;

// Center MASK_SIZE x MASK_SIZE window (half-open ranges).
global MASK_ROW_START: u32 = (IMAGE_HEIGHT - MASK_SIZE) / 2; // 335
global MASK_ROW_END: u32 = MASK_ROW_START + MASK_SIZE; //        385
global MASK_COL_START: u32 = (IMAGE_WIDTH - MASK_SIZE) / 2; //   615
global MASK_COL_END: u32 = MASK_COL_START + MASK_SIZE; //         665

fn main(
    original_image: [[Field; IMAGE_WIDTH]; IMAGE_HEIGHT],
    edited_image: pub [[Field; IMAGE_WIDTH]; IMAGE_HEIGHT],
) {
    for i in 0..IMAGE_HEIGHT {
        let row_in_mask = (i >= MASK_ROW_START) & (i < MASK_ROW_END);
        for j in 0..IMAGE_WIDTH {
            let in_mask = row_in_mask & (j >= MASK_COL_START) & (j < MASK_COL_END);
            if in_mask {
                // Inside the center box: must be blacked out.
                assert(edited_image[i][j] == 0);
            } else {
                // Outside the box: must match the original exactly.
                assert(edited_image[i][j] == original_image[i][j]);
            }
        }
    }
}
