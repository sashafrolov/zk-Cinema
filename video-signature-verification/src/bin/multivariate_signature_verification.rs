// This code is also adapted from: https://github.com/Pratyush/hekaton-system/blob/main/cp-groth16/benches/bench.rs

use ark_bls12_381::{Bls12_381 as E, Fr as F};
use ark_cp_groth16::{
    committer::CommitmentBuilder,
    generator::generate_parameters,
    verifier::{prepare_verifying_key, verify_proof},
    MultiStageConstraintSynthesizer, MultiStageConstraintSystem,
};
use ark_ff::{One, UniformRand, Zero};
use ark_groth16::r1cs_to_qap::LibsnarkReduction as QAP;
use ark_poly::{DenseMultilinearExtension, MultilinearExtension};
use ark_poly_commit::multilinear_pc::MultilinearPC;
use ark_r1cs_std::{
    eq::EqGadget,
    fields::fp::FpVar,
    prelude::{AllocVar, FieldVar},
};
use ark_relations::{
    ns,
    r1cs::{ConstraintSystemRef, SynthesisError},
};
use ark_serialize::CanonicalSerialize;
use ark_std::log2;
use ark_std::rand::Rng;
use rand::{rngs::StdRng, SeedableRng};
use video_signature_verification::{query_budget, sample_mask, transcript_seed};

const MESSAGE_LENGTH: usize = 1 << 16;

#[global_allocator]
static ALLOC: jemallocator::Jemalloc = jemallocator::Jemalloc;

/// A multistage circuit
/// Stage 1. Witness the Boolean evaluations of the data and the mask.
/// Stage 2. Prove evaluation at a random point chosen in a Fiat-Shamir way.
#[derive(Clone)]
struct PolyEvalCircuit {
    // A polynomial that is committed in stage 0.
    pub polynomial: Vec<F>,
    mask: Vec<F>,

    // The variable corresponding to `polynomial` that is generated after stage 0.
    pub polynomial_var: Option<Vec<FpVar<F>>>,
    mask_var: Vec<FpVar<F>>,

    // The evaluation point for the polynomial (a vector of log N points in multilinear case).
    pub point: Option<Vec<F>>,

    // The evaluation of `self.polynomial` at `self.root`.
    pub evaluation: Option<F>,
}

impl PolyEvalCircuit {
    fn new(polynomial: Vec<F>, mask: Vec<F>) -> Self {
        Self {
            polynomial,
            mask,
            polynomial_var: None,
            mask_var: Vec::new(),
            point: None,
            evaluation: None,
        }
    }

    fn rand(mut rng: impl Rng, query_budget: usize) -> Self {
        // Sample a random multilinear polynomial of the correct degree.
        let degree = MESSAGE_LENGTH;
        let polynomial = (0..degree).map(|_| F::rand(&mut rng)).collect::<Vec<_>>();
        Self::new(polynomial, sample_mask(query_budget))
    }

    fn num_vars(&self) -> usize {
        log2(self.polynomial.len() + self.mask.len()) as usize
    }

    fn padded_polynomial(&self) -> DenseMultilinearExtension<F> {
        let num_vars = self.num_vars();
        let mut evaluations = self.polynomial.clone();
        // The original table is the slice with all extra coordinates set to zero.
        evaluations.extend_from_slice(&self.mask);
        evaluations.resize(1 << num_vars, F::zero());
        DenseMultilinearExtension::from_evaluations_vec(num_vars, evaluations)
    }

    fn add_point(&mut self, point: Vec<F>) {
        self.evaluation = self.padded_polynomial().evaluate(&point);
        self.point = Some(point);
    }

    fn stage_0(&mut self, cs: ConstraintSystemRef<F>) -> Result<(), SynthesisError> {
        let polynomial_var = self
            .polynomial
            .iter()
            .map(|c| FpVar::new_witness(ns!(cs, "evaluation"), || Ok(c)))
            .collect::<Result<Vec<_>, _>>()?;
        self.polynomial_var = Some(polynomial_var);
        self.mask_var = self
            .mask
            .iter()
            .map(|c| FpVar::new_witness(ns!(cs, "mask evaluation"), || Ok(c)))
            .collect::<Result<_, _>>()?;

        Ok(())
    }

    fn stage_1(&mut self, cs: ConstraintSystemRef<F>) -> Result<(), SynthesisError> {
        let data_num_vars = log2(self.polynomial.len()) as usize;
        let mut point = Vec::new();
        for i in 0..self.num_vars() {
            point.push(FpVar::new_input(ns!(cs, "point"), || {
                Ok(self.point.as_ref().unwrap()[i])
            })?);
        }

        let evaluation = FpVar::new_input(ns!(cs, "point"), || Ok(self.evaluation.unwrap()))?;

        let mut eq_polynomial_evaluation_stages = vec![vec![FpVar::one()]];
        // Progressively build up eq polynomial evaluations.
        let (data_point, extra_point) = point.split_at(data_num_vars);
        for p in data_point {
            let mut next_stage = Vec::new();
            for e in eq_polynomial_evaluation_stages.last().unwrap() {
                next_stage.push((FpVar::one() - p) * e);
            }
            for e in eq_polynomial_evaluation_stages.last().unwrap() {
                next_stage.push(p * e);
            }
            eq_polynomial_evaluation_stages.push(next_stage);
        }

        let data_eval = eq_polynomial_evaluation_stages
            .last()
            .unwrap()
            .iter()
            .zip(self.polynomial_var.as_ref().unwrap())
            .fold(FpVar::zero(), |acc, (x, y)| acc + x * y);

        // Evaluate each occupied mask block without allocating its trailing zeros.
        // Combining the block evaluations accounts for the extra coordinates.
        let mut block_evals = vec![data_eval];
        for block in self.mask_var.chunks(self.polynomial.len()) {
            block_evals.push(evaluate_padded_block(block.to_vec(), data_point));
        }
        let claimed_eval = evaluate_padded_block(block_evals, extra_point);
        claimed_eval.enforce_equal(&evaluation)?;
        Ok(())
    }
}

fn evaluate_padded_block(mut evaluations: Vec<FpVar<F>>, point: &[FpVar<F>]) -> FpVar<F> {
    for coordinate in point {
        evaluations = evaluations
            .chunks(2)
            .map(|pair| {
                let left = &pair[0];
                if let Some(right) = pair.get(1) {
                    left + (right - left) * coordinate
                } else {
                    left * (FpVar::one() - coordinate)
                }
            })
            .collect();
    }
    evaluations.pop().unwrap()
}

impl MultiStageConstraintSynthesizer<F> for PolyEvalCircuit {
    fn total_num_stages(&self) -> usize {
        2
    }

    fn generate_constraints(
        &mut self,
        stage: usize,
        cs: &mut MultiStageConstraintSystem<F>,
    ) -> Result<(), SynthesisError> {
        let out = match stage {
            0 => cs.synthesize_with(|c| self.stage_0(c)),
            1 => cs.synthesize_with(|c| self.stage_1(c)),
            _ => panic!("unexpected stage stage {}", stage),
        };

        out
    }
}

fn challenge_point(
    circuit_commitment: &impl CanonicalSerialize,
    pcs_commitment: &impl CanonicalSerialize,
    num_vars: usize,
    masked: bool,
) -> Vec<F> {
    let mut rng = StdRng::from_seed(transcript_seed(circuit_commitment, pcs_commitment));
    (0..num_vars)
        .map(|_| {
            std::iter::repeat_with(|| F::rand(&mut rng))
                .find(|point| !masked || (!point.is_zero() && !point.is_one()))
                .unwrap()
        })
        .collect()
}

fn main() {
    assert!(
        MESSAGE_LENGTH.is_power_of_two(),
        "Circuit does not yet support non-power of 2 messages",
    );
    let query_budget = query_budget();
    let mut rng = ark_std::test_rng();
    let circuit = PolyEvalCircuit::rand(&mut rng, query_budget);
    let num_vars = circuit.num_vars();

    // Sanity check the circuit/get constraint counts
    {
        let mut circuit = circuit.clone();
        let mut cs = MultiStageConstraintSystem::default();
        circuit.generate_constraints(0, &mut cs).unwrap();
        let point = (0..num_vars).map(|_| F::rand(&mut rng)).collect();
        circuit.add_point(point);
        circuit.generate_constraints(1, &mut cs).unwrap();
        println!("Num constraints: {:?}", cs.num_constraints());
        println!(
            "Constraints per byte: {:?}",
            cs.num_constraints() as f64 / MESSAGE_LENGTH as f64
        );
    }

    // Setup
    let mut rng = rand::thread_rng();
    let start = ark_std::time::Instant::now();
    let pk = generate_parameters::<_, E, QAP>(circuit.clone(), &mut rng).unwrap();
    println!("Groth16 setup: {} s", start.elapsed().as_secs_f64());

    let mut cb = CommitmentBuilder::<_, E, QAP>::new(circuit, &pk);

    let start = ark_std::time::Instant::now();
    let mpc_params = MultilinearPC::<E>::setup(num_vars, &mut rng);
    let (mpc_ck, mpc_vk) = MultilinearPC::<E>::trim(&mpc_params, num_vars);
    println!("PCS setup: {} s", start.elapsed().as_secs_f64());

    // Commit
    let start = ark_std::time::Instant::now();
    let (comm, rand) = cb.commit(&mut rng).unwrap();
    println!("Groth16 commit: {} s", start.elapsed().as_secs_f64());
    println!("Groth16 Commitment value is: {:?}", comm);

    // This benchmarks the cost of padding. MultilinearPC still publishes
    // quotient witnesses that can expose an encoding of the unmasked evaluation.
    let mle_poly = cb.circuit.padded_polynomial();
    let start = ark_std::time::Instant::now();
    let mpc_comm = MultilinearPC::<E>::commit(&mpc_ck, &mle_poly);
    println!("PCS commit: {} s", start.elapsed().as_secs_f64());

    // Derive challenge point (Fiat-Shamir)
    let point = challenge_point(&comm, &mpc_comm, num_vars, query_budget != 0);
    let start = ark_std::time::Instant::now();
    cb.circuit.add_point(point.clone());
    println!(
        "Point derivation (add_point): {} s",
        start.elapsed().as_secs_f64()
    );

    // Prove / Open
    let mut inputs = point.clone();
    inputs.push(cb.circuit.evaluation.unwrap());
    let evaluation = cb.circuit.evaluation.unwrap();

    let start = ark_std::time::Instant::now();
    let proof = cb.prove(&[comm], &[rand], &mut rng).unwrap();
    println!("Groth16 prove: {} s", start.elapsed().as_secs_f64());

    let start = ark_std::time::Instant::now();
    let mpc_proof = MultilinearPC::<E>::open(&mpc_ck, &mle_poly, &point);
    println!("PCS open: {} s", start.elapsed().as_secs_f64());

    // Verify
    let start = ark_std::time::Instant::now();
    let pvk = prepare_verifying_key(&pk.vk());
    assert!(verify_proof(&pvk, &proof, &inputs).unwrap());

    // Re-derive point from the commitment embedded in the proof and the
    // MultilinearPC commitment to confirm the challenge was formed correctly.
    let claimed_point = challenge_point(&proof.ds[0], &mpc_comm, num_vars, query_budget != 0);
    assert_eq!(claimed_point, inputs[0..num_vars]);
    println!("CP-Groth16 verify: {} s", start.elapsed().as_secs_f64());

    let start = ark_std::time::Instant::now();
    assert!(
        MultilinearPC::<E>::check(&mpc_vk, &mpc_comm, &point, evaluation, &mpc_proof),
        "MultilinearPC verification failed"
    );
    println!("MultilinearPC verify: {} s", start.elapsed().as_secs_f64());
}
