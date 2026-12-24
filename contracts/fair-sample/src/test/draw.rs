use std::{collections::BTreeSet, vec, vec::Vec};

use soroban_sdk::{BytesN, Env};

use super::offchain::sha;
use crate::protocol::draw;

fn sample(env: &Env, seed: u32, root: u8, job: u64, rows: u32, count: u32) -> Vec<u32> {
    let secret = BytesN::from_array(env, &sha(&[&seed.to_be_bytes()]));
    let root = BytesN::from_array(env, &[root; 32]);
    env.cost_estimate().budget().reset_unlimited();
    draw(env, &secret, &root, job, rows, count).iter().collect()
}

/// The same algorithm without the contract's code, as a web page would do it.
fn expected(seed: u32, root: u8, job: u64, rows: u32, count: u32) -> Vec<u32> {
    let secret = sha(&[&seed.to_be_bytes()]);
    let seed = sha(&[&[3], &secret, &[root; 32], &job.to_be_bytes()]);
    let mut drawn = BTreeSet::new();
    for j in rows - count..rows {
        let hash = sha(&[&[4], &seed, &j.to_be_bytes()]);
        let wide = u128::from_be_bytes(hash[..16].try_into().unwrap());
        if !drawn.insert((wide % (j as u128 + 1)) as u32) {
            drawn.insert(j);
        }
    }
    drawn.into_iter().collect()
}

#[test]
fn draws_different_rows_in_range_and_matches_a_second_implementation() {
    let env = Env::default();
    for (rows, count) in [(2, 1), (3, 2), (21, 20), (200, 20), (1024, 50)] {
        for seed in 0..20 {
            let drawn = sample(&env, seed, 1, 7, rows, count);
            assert_eq!(drawn.len(), count as usize);
            assert!(
                drawn.windows(2).all(|pair| pair[0] < pair[1]),
                "repeats: {drawn:?}"
            );
            assert!(drawn.iter().all(|row| *row < rows));
            assert_eq!(drawn, expected(seed, 1, 7, rows, count));
        }
    }
}

#[test]
fn the_secret_the_root_and_the_job_each_change_the_draw() {
    let env = Env::default();
    let base = sample(&env, 1, 1, 1, 200, 20);
    assert_ne!(base, sample(&env, 2, 1, 1, 200, 20));
    assert_ne!(base, sample(&env, 1, 2, 1, 200, 20));
    assert_ne!(base, sample(&env, 1, 1, 2, 200, 20));
}

/// 2,000 draws of 20 from 200: each row is expected 200 times, with a standard
/// deviation of about 13.4. The inputs are fixed, so this can't fail by chance.
#[test]
fn every_row_is_drawn_about_equally_often() {
    let env = Env::default();
    let mut counts = vec![0u32; 200];
    for seed in 0..2_000 {
        for row in sample(&env, seed, 1, 1, 200, 20) {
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
