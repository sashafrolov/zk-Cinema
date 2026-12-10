//! Poseidon1 configuration shared by the Merkle redactable-signature baselines.

use ark_std::rand::Rng;
use p3_baby_bear::{BabyBear, MdsMatrixBabyBear};
use p3_field::{Field, PackedField};
use p3_mds::MdsPermutation;
use p3_merkle_tree::FieldMerkleTreeMmcs;
use p3_poseidon::Poseidon;
use p3_symmetric::{PaddingFreeSponge, Permutation, TruncatedPermutation};

// Match the Poseidon1 arm in outsourced_signature_benchmarks.rs.
const HALF_NUM_FULL_ROUNDS: usize = 4;
const NUM_PARTIAL_ROUNDS: usize = 22;

/// Plonky3 0.2 supplies the BabyBear MDS for scalars, but not packed fields.
/// Apply that same matrix independently to each lane; Poseidon still evaluates
/// its S-boxes on packed fields, and the MMCS retains its packed hashing path.
#[derive(Clone, Default)]
pub struct PackedBabyBearMds16(MdsMatrixBabyBear);

impl<P: PackedField<Scalar = BabyBear>> Permutation<[P; 16]> for PackedBabyBearMds16 {
    fn permute_mut(&self, input: &mut [P; 16]) {
        let mut output = [P::zero(); 16];
        for lane in 0..P::WIDTH {
            let mut state: [BabyBear; 16] = core::array::from_fn(|i| input[i].as_slice()[lane]);
            self.0.permute_mut(&mut state);
            for (i, value) in state.into_iter().enumerate() {
                output[i].as_slice_mut()[lane] = value;
            }
        }
        *input = output;
    }
}

impl<P: PackedField<Scalar = BabyBear>> MdsPermutation<P, 16> for PackedBabyBearMds16 {}

type Perm = Poseidon<BabyBear, PackedBabyBearMds16, 16, 7>;
type LeafHash = PaddingFreeSponge<Perm, 16, 8, 8>;
type Compress = TruncatedPermutation<Perm, 2, 8, 16>;
pub type MerkleMmcs = FieldMerkleTreeMmcs<
    <BabyBear as Field>::Packing,
    <BabyBear as Field>::Packing,
    LeafHash,
    Compress,
    8,
>;

pub fn merkle_mmcs<R: Rng>(rng: &mut R) -> MerkleMmcs {
    let perm = Perm::new_from_rng(
        HALF_NUM_FULL_ROUNDS,
        NUM_PARTIAL_ROUNDS,
        PackedBabyBearMds16::default(),
        rng,
    );
    MerkleMmcs::new(LeafHash::new(perm.clone()), Compress::new(perm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ark_std::rand::{rngs::StdRng, SeedableRng};
    use p3_commit::Mmcs;
    use p3_field::{AbstractField, PackedValue};
    use p3_matrix::{dense::RowMajorMatrix, Dimensions};

    #[test]
    fn packed_permutation_matches_scalar_poseidon1() {
        type Packed = <BabyBear as Field>::Packing;
        let mut rng = StdRng::seed_from_u64(18);
        let mut reference_rng = rng.clone();
        let packed = Perm::new_from_rng(
            HALF_NUM_FULL_ROUNDS,
            NUM_PARTIAL_ROUNDS,
            PackedBabyBearMds16::default(),
            &mut rng,
        );
        let reference = Poseidon::<BabyBear, MdsMatrixBabyBear, 16, 7>::new_from_rng(
            HALF_NUM_FULL_ROUNDS,
            NUM_PARTIAL_ROUNDS,
            MdsMatrixBabyBear::default(),
            &mut reference_rng,
        );
        for _ in 0..32 {
            let input: [Packed; 16] = core::array::from_fn(|_| Packed::from_fn(|_| rng.gen()));
            let output = packed.permute(input);
            for lane in 0..Packed::WIDTH {
                let scalar = core::array::from_fn(|i| input[i].as_slice()[lane]);
                let expected = reference.permute(scalar);
                for i in 0..16 {
                    assert_eq!(output[i].as_slice()[lane], expected[i]);
                }
            }
        }
    }

    #[test]
    fn merkle_openings_verify_and_tampering_rejects() {
        let mmcs = merkle_mmcs(&mut StdRng::seed_from_u64(18));
        // Exercise partial sponge blocks and a non-power-of-two tree height.
        let dimensions = [Dimensions {
            height: 5,
            width: 17,
        }];
        let matrix = RowMajorMatrix::new(
            (0..5 * 17).map(BabyBear::from_canonical_usize).collect(),
            17,
        );
        let (commitment, data) = mmcs.commit(vec![matrix]);
        for index in 0..5 {
            let (values, proof) = mmcs.open_batch(index, &data);
            mmcs.verify_batch(&commitment, &dimensions, index, &values, &proof)
                .expect("honest Poseidon1 opening");
            let mut wrong_values = values.clone();
            wrong_values[0][0] += BabyBear::one();
            assert!(mmcs
                .verify_batch(&commitment, &dimensions, index, &wrong_values, &proof)
                .is_err());
            let mut wrong_proof = proof;
            wrong_proof[0][0] += BabyBear::one();
            assert!(mmcs
                .verify_batch(&commitment, &dimensions, index, &values, &wrong_proof)
                .is_err());
        }
    }
}
