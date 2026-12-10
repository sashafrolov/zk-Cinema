// Poseidon1 Merkle-tree baseline for SNARK-friendly redactable signatures.

use ark_std::rand::rngs::StdRng;
use ark_std::rand::{Rng, RngCore, SeedableRng};
use clap::{error::ErrorKind, CommandFactory, Parser};
use p3_baby_bear::BabyBear;
use p3_commit::Mmcs;
use p3_matrix::dense::RowMajorMatrix;
use p3_matrix::Dimensions;
use std::time::Instant;
use video_trimming::poseidon1_merkle::merkle_mmcs;

#[derive(Parser)]
#[command(about = "Poseidon1 Merkle baseline on a synthetic reference video")]
struct Options {
    /// Reference frame width in pixels.
    #[arg(long, default_value_t = 360, value_parser = clap::value_parser!(u32).range(1..))]
    width: u32,
    /// Reference frame height in pixels.
    #[arg(long, default_value_t = 240, value_parser = clap::value_parser!(u32).range(1..))]
    height: u32,
    /// Number of reference frames (duration in seconds times frames per second).
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..))]
    frames: u32,
}

fn seeded_rng() -> impl Rng {
    StdRng::seed_from_u64(18)
}

fn main() {
    let options = Options::parse();
    let frame_size = (options.width as usize)
        .checked_mul(options.height as usize)
        .unwrap_or_else(|| {
            Options::command()
                .error(
                    ErrorKind::ValueValidation,
                    "frame dimensions overflow usize",
                )
                .exit()
        });
    let frame_count = options.frames as usize;
    let pixels = frame_size.checked_mul(frame_count).unwrap_or_else(|| {
        Options::command()
            .error(
                ErrorKind::ValueValidation,
                "reference video size overflows usize",
            )
            .exit()
    });
    // Preserve the original 10..=40 opening window, clamped for short inputs.
    let start_frame = 10.min(frame_count - 1);
    let end_frame = 40.min(frame_count - 1);
    println!(
        "Reference video: {}x{}, {} frames; opening frames {}..={} (zero-based)",
        options.width, options.height, frame_count, start_frame, end_frame
    );

    // Setup the PCS with basic parameters
    let mut rng = seeded_rng();
    let mmcs = merkle_mmcs(&mut rng);

    let video: Vec<u8> = (0..pixels).map(|_| rng.next_u32() as u8).collect();
    // let image_copy = image.clone();
    let video_as_felts: Vec<BabyBear> = video
        .into_iter()
        .map(|chunk| BabyBear::new(chunk as u32))
        .collect();

    let video_matrix = RowMajorMatrix::new(video_as_felts, frame_size);

    let commit_start = Instant::now();
    let (commit, prover_data) = mmcs.commit(vec![video_matrix]);
    let commit_duration = commit_start.elapsed();
    println!("Merkle tree construction took: {:?}", commit_duration);

    let proof_generation_start = Instant::now();
    let mut value_proof_pairs = Vec::new();
    for frame_num in start_frame..=end_frame {
        value_proof_pairs.push(mmcs.open_batch(frame_num, &prover_data));
    }
    let proof_duration = proof_generation_start.elapsed();
    println!("Proof generation took: {:?}", proof_duration);

    let video_matrix_dims = vec![Dimensions {
        height: frame_count,
        width: frame_size,
    }];

    let proof_verification_start = Instant::now();
    for frame_num in start_frame..=end_frame {
        let (opened_values, proof) = &value_proof_pairs[frame_num - start_frame];
        mmcs.verify_batch(
            &commit,
            &video_matrix_dims,
            frame_num,
            &opened_values,
            &proof,
        )
        .expect("expected verification to succeed");
    }
    let verification_duration = proof_verification_start.elapsed();
    println!("Proof verification took: {:?}", verification_duration);
}
