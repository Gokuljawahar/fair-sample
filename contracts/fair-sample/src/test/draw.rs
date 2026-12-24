use std::{vec, vec::Vec};

use soroban_sdk::{BytesN, Env};

use super::offchain::{self, sha};
use super::setup::{Setup, Step, BUYER_SECRET, ROWS, SAMPLE};
use crate::protocol::draw;

const WORKER: [u8; 32] = [5; 32];

fn buyer(seed: u32) -> [u8; 32] {
    sha(&[&seed.to_be_bytes()])
}

fn sample(
    env: &Env,
    buyer: [u8; 32],
    worker: [u8; 32],
    root: u8,
    job: u64,
    rows: u32,
    count: u32,
) -> Vec<u32> {
    env.cost_estimate().budget().reset_unlimited();
    let bytes = |value: [u8; 32]| BytesN::from_array(env, &value);
    draw(
        env,
        &bytes(buyer),
        &bytes(worker),
        &bytes([root; 32]),
        job,
        rows,
        count,
    )
    .iter()
    .collect()
}

#[test]
fn draws_different_rows_in_range_and_matches_a_second_implementation() {
    let env = Env::default();
    for (rows, count) in [(2, 1), (3, 2), (21, 20), (200, 20), (1024, 50)] {
        for seed in 0..20 {
            let drawn = sample(&env, buyer(seed), WORKER, 1, 7, rows, count);
            assert_eq!(drawn.len(), count as usize);
            assert!(
                drawn.windows(2).all(|pair| pair[0] < pair[1]),
                "repeats: {drawn:?}"
            );
            assert!(drawn.iter().all(|row| *row < rows));
            assert_eq!(
                drawn,
                offchain::draw(&buyer(seed), &WORKER, &[1; 32], 7, rows, count)
            );
        }
    }
}

#[test]
fn both_secrets_the_root_and_the_job_each_change_the_draw() {
    let env = Env::default();
    let run = |b, w, root, job| sample(&env, b, w, root, job, 200, 20);
    let base = run([1; 32], [2; 32], 1, 1);
    assert_ne!(base, run([9; 32], [2; 32], 1, 1));
    assert_ne!(base, run([1; 32], [9; 32], 1, 1));
    assert_ne!(base, run([1; 32], [2; 32], 9, 1));
    assert_ne!(base, run([1; 32], [2; 32], 1, 9));
}

/// Up to and including the reveal, the contract holds only the hash of the
/// worker's secret, and without the secret every row is still possible.
#[test]
fn the_buyer_cannot_compute_the_draw_before_revealing() {
    let s = Setup::new();
    let batch = s.job_at(Step::Committed);
    let check_nothing_known = || {
        let job = s.client.get_job(&batch.job_id);
        assert!(job.worker_secret.is_none() && job.sample.is_empty() && job.opened_keys.is_empty());
        job.worker_secret_hash.unwrap().to_array()
    };
    let known_hash = check_nothing_known();
    s.reveal(batch.job_id);
    check_nothing_known();

    let root = batch.levels.last().unwrap()[0];
    let guess = |worker: &[u8; 32]| {
        offchain::draw(&BUYER_SECRET, worker, &root, batch.job_id, ROWS, SAMPLE)
    };
    let mut possible = std::collections::BTreeSet::new();
    (0..200).for_each(|seed| possible.extend(guess(&buyer(seed))));
    assert_eq!(possible.len(), ROWS as usize, "any row may still be drawn");

    s.open(&batch);
    let drawn: Vec<u32> = s.client.get_job(&batch.job_id).sample.iter().collect();
    assert_ne!(
        guess(&known_hash),
        drawn,
        "the public hash does not give the draw"
    );
}

/// 2,000 draws of 20 from 200: each row is expected 200 times, with a standard
/// deviation of about 13.4. The inputs are fixed, so this can't fail by chance.
#[test]
fn every_row_is_drawn_about_equally_often() {
    let env = Env::default();
    let mut counts = vec![0u32; 200];
    for seed in 0..2_000 {
        for row in sample(&env, buyer(seed), WORKER, 1, 1, 200, 20) {
            counts[row as usize] += 1;
        }
    }
    let chi_squared: f64 = counts
        .iter()
        .map(|c| (*c as f64 - 200.0).powi(2) / 180.0)
        .sum();
    // About 199 degrees of freedom: mean 199, standard deviation 20.
    assert!(
        (119.0..279.0).contains(&chi_squared),
        "chi-squared {chi_squared}"
    );
    assert!(counts.iter().all(|c| (130..270).contains(c)), "{counts:?}");
}
