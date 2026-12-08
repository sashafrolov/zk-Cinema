// This file benchmarks the work the a signer would need to do to validate an outsourced signature.
// In our setup, these are the different options for steps a camera would be doing.
// We don't include the time to sign a value, we just include the time to hash/or validate that a
// PCS is correctly produced.
// We benchmark the following approaches:
// - Barycentric Evaluation of the video at a random point (Clever way of evaluating video's polynomial at a given point)
// - Multilinear extension of the video (default way of doing this for a multilinear PCS, not super memory friendly)
// - "Horners rule" evaluation (our more optimized univariate implementation)
// - Plonky3 Poseidon-based Merkle Tree
// - Plonky3 Poseidon2 sponge, and a Poseidon1 sponge at matching width/rate for comparison
// - IFFT approach (dumb nlogn/linear memory cost way of doing univariate interpolation)

use ark_std::log2;
use clap::Parser;
use ff_ext::GoldilocksExt2;
use multilinear_extensions::mle::{ArcMultilinearExtension, MultilinearExtension};
use p3_baby_bear::{BabyBear, DiffusionMatrixBabyBear, MdsMatrixBabyBear};
use p3_field::{extension::BinomialExtensionField, AbstractField};
use p3_field_git::PrimeCharacteristicRing;
use p3_goldilocks::Goldilocks;
use p3_matrix_git::dense::RowMajorMatrix as P3RowMajorMatrix;
use p3_poseidon::Poseidon;
use p3_poseidon2::{Poseidon2, Poseidon2ExternalMatrixGeneral};
use p3_symmetric::{CryptographicHasher, PaddingFreeSponge};
use witness::{InstancePaddingStrategy, RowMajorMatrix};

use std::hint::black_box;
use std::time::Instant;
use video_trimming::*;

// use rand::{Rng, RngCore, SeedableRng};
use ark_std::rand::{Rng, RngCore, SeedableRng};
// use rand_chacha::ChaCha20Rng;
use ark_std::rand::rngs::StdRng; // or keep ChaCha20Rng if preferred
use serde::Serialize;

type Perm = Poseidon2<Val, Poseidon2ExternalMatrixGeneral, DiffusionMatrixBabyBear, 16, 7>;
type MyHash = PaddingFreeSponge<Perm, 16, 8, 8>;
type Val = BabyBear;

// Poseidon1 arm, kept at the same width/rate/output as the Poseidon2 arm above so the two
// timings are directly comparable.
type Perm1 = Poseidon<Val, MdsMatrixBabyBear, 16, 7>;
type MyHash1 = PaddingFreeSponge<Perm1, 16, 8, 8>;

// Matches Plonky3's own poseidon benchmark for BabyBear/width-16/alpha-7. Upstream notes these
// should really be derived per (field, width, alpha) rather than hardcoded.
const POSEIDON1_HALF_NUM_FULL_ROUNDS: usize = 4;
const POSEIDON1_NUM_PARTIAL_ROUNDS: usize = 22;
const LOG_MASK_SIZE: usize = 14;
const MASK_SIZE: usize = 1 << LOG_MASK_SIZE;

type UnivariateField = BinomialExtensionField<Goldilocks, 2>;

#[derive(Parser)]
struct Options {
    /// Include evaluation of a 2^14-element mask in each polynomial benchmark.
    #[arg(long)]
    mask: bool,
}

struct EvaluationMask {
    coefficients: Vec<Goldilocks>,
    multilinear: MultilinearExtension<'static, GoldilocksExt2>,
    selector: GoldilocksExt2,
}

impl EvaluationMask {
    fn sample() -> Self {
        let mut rng = StdRng::from_entropy();
        Self {
            coefficients: (0..MASK_SIZE).map(|_| rng.gen()).collect(),
            multilinear: MultilinearExtension::from_evaluations_vec(
                LOG_MASK_SIZE,
                (0..MASK_SIZE).map(|_| rng.gen()).collect(),
            ),
            selector: rng.gen(),
        }
    }

    fn evaluate_univariate(&self, point: UnivariateField) -> UnivariateField {
        self.coefficients
            .iter()
            .rev()
            .fold(UnivariateField::zero(), |value, &coeff| {
                value * point + coeff
            })
    }

    fn combine_multilinear(
        &self,
        data_eval: GoldilocksExt2,
        point: &[GoldilocksExt2],
    ) -> GoldilocksExt2 {
        // Evaluate the mask's occupied block and account for implicit trailing zeros.
        // The selector is the extra high coordinate of the padded MLE.
        let (mask_point, padding_point) = point.split_at(self.multilinear.num_vars());
        let mask_eval = self.multilinear.evaluate(mask_point);
        let padding_weight = padding_point
            .iter()
            .fold(GoldilocksExt2::ONE, |weight, &coordinate| {
                weight * (GoldilocksExt2::ONE - coordinate)
            });
        (GoldilocksExt2::ONE - self.selector) * data_eval
            + self.selector * padding_weight * mask_eval
    }
}

fn seeded_rng() -> impl Rng {
    StdRng::seed_from_u64(18)
}

#[derive(Serialize)]
struct ExperimentResult {
    log_pixels: usize,
    // All times are in seconds.
    naive_merkle_time: f64,
    merkle_time: f64,
    poseidon2_time: f64,
    poseidon1_time: f64,
    barycentric_time: f64,
    mle_time: f64,
    horners_time: f64,
}

fn main() {
    let options = Options::parse();
    let mut rng = seeded_rng();

    // Total sizes to benchmark: [18, 21, 24, 27, 30]
    let LOG_FRAME_SIZES_FOR_BENCHMARK = vec![15, 18, 21, 21, 21];
    let LOG_FRAME_COUNTS_FOR_BENCHMARK = vec![3, 3, 3, 6, 9];

    for i in (0..LOG_FRAME_COUNTS_FOR_BENCHMARK.len()) {
        let log_frame_size = LOG_FRAME_SIZES_FOR_BENCHMARK[i];
        let frame_size = 1 << log_frame_size;
        let log_frame_count = LOG_FRAME_COUNTS_FOR_BENCHMARK[i];
        let frame_count = 1 << log_frame_count;

        let pixels = frame_size * frame_count;

        let image: Vec<u8> = (0..pixels).map(|_| rng.next_u32() as u8).collect();

        let eval_point = random_felt(rng.next_u64(), rng.next_u64());
        let mask = options.mask.then(EvaluationMask::sample);

        // Merkle Tree approach (dumb)
        let image_clone = image.clone();
        let start = Instant::now();
        let result1 = image_merkle_tree(image_clone, 32);
        let duration = start.elapsed();
        let naive_merkle_time = duration.as_secs_f64();
        // println!("Result from Merklization: {:?}", result1.root());

        // Merkle Tree approach (smart)
        let image_clone = image.clone();
        let start = Instant::now();
        let result1 = image_merkle_tree(image_clone, frame_size);
        let duration = start.elapsed();
        let merkle_time = duration.as_secs_f64();
        // println!("Result from Merklization: {:?}", result1.root());

        // Poseidon2 Approach (basically same perf as poseidon merkle tree)
        let perm = Perm::new_from_rng_128(
            Poseidon2ExternalMatrixGeneral,
            DiffusionMatrixBabyBear::default(),
            &mut rng,
        );
        let hash = MyHash::new(perm.clone());
        let data_as_felts: Vec<BabyBear> = image
            .clone()
            .into_iter()
            .map(|chunk| BabyBear::new((chunk as u32)))
            .collect();
        let start = Instant::now();
        hash.hash_iter(data_as_felts.iter().copied());
        let duration = start.elapsed();
        let poseidon2_time = duration.as_secs_f64();
        // println!("Result from Poseidon2: {:?}", result);

        // Poseidon1 Approach (independent arm, for comparison against the Poseidon2 timing above)
        let perm1 = Perm1::new_from_rng(
            POSEIDON1_HALF_NUM_FULL_ROUNDS,
            POSEIDON1_NUM_PARTIAL_ROUNDS,
            MdsMatrixBabyBear::default(),
            &mut rng,
        );
        let hash1 = MyHash1::new(perm1.clone());
        let start = Instant::now();
        hash1.hash_iter(data_as_felts.iter().copied());
        let duration = start.elapsed();
        let poseidon1_time = duration.as_secs_f64();
        // println!("Result from Poseidon1: {:?}", result);

        // Barycentric Approach (with batching)
        let image_clone = image.clone();
        let start = Instant::now();
        let mut result = barycentric_evaluation(image_clone, eval_point);
        if let Some(mask) = &mask {
            // The vanishing factor preserves the original evaluation domain.
            let vanishing = eval_point.exp_u64(pixels as u64) - UnivariateField::one();
            result += vanishing * mask.evaluate_univariate(eval_point);
        }
        black_box(result);
        let duration = start.elapsed();
        let barycentric_time = duration.as_secs_f64();
        // println!("Result from Barycentric: {:?}", result);

        // Multilinear extension approach
        let image_u64_copy = image.iter().map(|x| *x as u64).collect::<Vec<_>>();
        let start = Instant::now();
        let evaluations_vec =
            compute_video_mle_evaluations_vec(&image_u64_copy, frame_size, frame_count);
        let num_vars = log2(evaluations_vec.len());
        let mle_point = (0..num_vars)
            .map(|_| random_felt_ceno(rng.next_u64()))
            .collect::<Vec<_>>();
        let mut rmm_inner = P3RowMajorMatrix::new_col(evaluations_vec);
        let mut rmm =
            RowMajorMatrix::new_by_inner_matrix(rmm_inner, InstancePaddingStrategy::Default);
        let ml_poly: ArcMultilinearExtension<_> = rmm.to_mles::<GoldilocksExt2>().remove(0).into();
        let mut eval = ml_poly.evaluate(&mle_point);
        if let Some(mask) = &mask {
            eval = mask.combine_multilinear(eval, &mle_point);
        }
        black_box(eval);

        let duration = start.elapsed();
        let mle_time = duration.as_secs_f64();
        // println!("Result from MLE Eval: {:?}", eval);

        // Horner's rule evaluation approach.
        let start = Instant::now();
        let mut result = horners_evaluation(image, eval_point);
        if let Some(mask) = &mask {
            // Shift the mask above the data coefficients.
            result += eval_point.exp_u64(pixels as u64) * mask.evaluate_univariate(eval_point);
        }
        black_box(result);
        let duration = start.elapsed();
        let horners_time = duration.as_secs_f64();
        // println!("Result from Horners: {:?}", result);

        let result = ExperimentResult {
            log_pixels: log_frame_count + log_frame_size,
            naive_merkle_time,
            merkle_time,
            poseidon2_time,
            poseidon1_time,
            barycentric_time,
            mle_time,
            horners_time,
        };
        let json = serde_json::to_string_pretty(&result).unwrap();
        // Print to command line
        println!("{}", json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3_goldilocks_git::Goldilocks as CenoGoldilocks;

    #[test]
    fn sparse_mask_evaluation_matches_the_padded_table() {
        let data = [2, 3, 5, 7].map(CenoGoldilocks::from_u64);
        let mask_values = [11, 13].map(CenoGoldilocks::from_u64);
        let point = [17, 19, 23].map(GoldilocksExt2::from_u64);
        let mask = EvaluationMask {
            coefficients: Vec::new(),
            multilinear: MultilinearExtension::from_evaluations_vec(1, mask_values.to_vec()),
            selector: point[2],
        };
        let data_poly =
            MultilinearExtension::<GoldilocksExt2>::from_evaluations_vec(2, data.to_vec());
        let mut padded_values = data.to_vec();
        padded_values.extend(mask_values);
        padded_values.resize(8, CenoGoldilocks::ZERO);
        let padded_poly = MultilinearExtension::from_evaluations_vec(3, padded_values);

        assert_eq!(
            mask.combine_multilinear(data_poly.evaluate(&point[..2]), &point[..2]),
            padded_poly.evaluate(&point)
        );
    }
}
