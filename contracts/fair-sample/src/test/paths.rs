//! One test for each way a job can end, checking who is paid and which rows
//! the buyer can read.
use std::vec::Vec;

use soroban_sdk::token::StellarAssetClient;

use super::offchain::{decrypt, draw, label, row_key, Batch};
use super::setup::{Setup, Step, BUYER_SECRET, PRICE, ROWS, SAMPLE, STEPS, WORKER_SECRET, XLM};
use crate::{Outcome, State};

/// Rows the buyer can read using only what the contract has published.
fn readable_rows(s: &Setup, batch: &Batch) -> Vec<u32> {
    let job = s.client.get_job(&batch.job_id);
    (0..ROWS)
        .filter(|&row| {
            let from_master = job
                .master_key
                .as_ref()
                .map(|master| row_key(&master.to_array(), batch.job_id, row));
            let opened = job.opened_keys.iter().map(|key| key.to_array());
            opened
                .chain(from_master)
                .any(|key| decrypt(&key, &batch.ciphertexts[row as usize]) == Some(label(row)))
        })
        .collect()
}

#[test]
fn good_work_accepted_pays_200_and_opens_every_row() {
    let s = Setup::new();
    let batch = s.job_at(Step::Released);
    assert_eq!(
        s.token.balance(&s.worker),
        0,
        "not paid before the challenge window ends"
    );
    s.go_past_deadline(batch.job_id);
    assert_eq!(s.client.settle_expired(&batch.job_id), Outcome::Paid);
    s.assert_paid(200 * XLM, 0);
    assert_eq!(readable_rows(&s, &batch).len(), 200);
}

#[test]
fn rejected_after_sample_pays_20_refunds_180_and_opens_only_the_sample() {
    let s = Setup::new();
    let batch = s.job_at(Step::Opened);
    s.client.reject(&batch.job_id);
    s.assert_paid(20 * XLM, 180 * XLM);
    let job = s.client.get_job(&batch.job_id);
    assert_eq!(job.state, State::Closed(Outcome::Rejected));
    let drawn: Vec<u32> = job.sample.iter().collect();
    assert_eq!(drawn.len(), SAMPLE as usize);
    assert_eq!(readable_rows(&s, &batch), drawn);
}

#[test]
fn buyer_silent_after_sample_ends_like_a_rejection() {
    let s = Setup::new();
    let batch = s.job_at(Step::Opened);
    s.go_past_deadline(batch.job_id);
    assert_eq!(s.client.settle_expired(&batch.job_id), Outcome::Rejected);
    s.assert_paid(20 * XLM, 180 * XLM);
    assert_eq!(readable_rows(&s, &batch).len(), 20);
}

fn worker_vanishes_at(step: Step) {
    let s = Setup::new();
    let batch = s.job_at(step);
    s.go_past_deadline(batch.job_id);
    assert_eq!(
        s.client.settle_expired(&batch.job_id),
        Outcome::WorkerVanished
    );
    s.assert_paid(0, PRICE);
}

#[test]
fn worker_never_commits_refunds_buyer() {
    worker_vanishes_at(Step::Funded);
}

/// The worker has seen the draw and does not like it.
#[test]
fn worker_who_will_not_open_the_sample_earns_nothing() {
    let s = Setup::new();
    let batch = s.job_at(Step::Revealed);
    s.go_past_deadline(batch.job_id);
    assert_eq!(
        s.client.settle_expired(&batch.job_id),
        Outcome::WorkerVanished
    );
    s.assert_paid(0, PRICE);
    assert!(readable_rows(&s, &batch).is_empty());
}

#[test]
fn worker_never_releases_key_refunds_buyer() {
    worker_vanishes_at(Step::Accepted);
}

#[test]
fn buyer_never_reveals_secret_refunds_buyer_and_opens_nothing() {
    let s = Setup::new();
    let batch = s.job_at(Step::Committed);
    s.go_past_deadline(batch.job_id);
    assert_eq!(
        s.client.settle_expired(&batch.job_id),
        Outcome::BuyerVanished
    );
    s.assert_paid(0, PRICE);
    assert!(readable_rows(&s, &batch).is_empty());
}

#[test]
fn wrong_key_for_a_hidden_row_is_proven_and_refunded() {
    let s = Setup::new();
    let id = s.create();
    // The draw depends on the root, so find a bad row that stays hidden.
    let batch = (0..ROWS)
        .map(|bad| (bad, Batch::with_wrong_keys(id, ROWS, &[bad])))
        .find(|(bad, batch)| {
            let sample = draw(
                &BUYER_SECRET,
                &WORKER_SECRET,
                &batch.levels.last().unwrap()[0],
                id,
                ROWS,
                SAMPLE,
            );
            !sample.contains(bad)
        });
    let (bad, batch) = batch.unwrap();
    s.take_to(&batch, Step::Released);
    assert!(
        !readable_rows(&s, &batch).contains(&bad),
        "the buyer can't read the row"
    );
    s.client.challenge(
        &id,
        &bad,
        &batch.ciphertext_hash(&s.env, bad),
        &batch.key_hash(&s.env, bad),
        &batch.proof(&s.env, bad),
    );
    assert_eq!(
        s.client.get_job(&id).state,
        State::Closed(Outcome::CheatProven)
    );
    s.assert_paid(0, PRICE);
}

#[test]
fn two_jobs_do_not_share_money() {
    let s = Setup::new();
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.buyer, &PRICE);
    let first = s.job_at(Step::Opened);
    let second = s.job_at(Step::Committed);
    s.client.reject(&first.job_id);
    assert_eq!(
        s.token.balance(&s.client.address),
        PRICE,
        "second job still funded"
    );
    s.go_past_deadline(second.job_id);
    s.client.settle_expired(&second.job_id);
    s.assert_paid(20 * XLM, 380 * XLM);
}

/// Leaves one job at every step, as a crashed client would, next to one that
/// was rejected and one that was challenged. Anyone can then empty the contract.
#[test]
fn the_contract_holds_nothing_once_every_job_is_settled() {
    let s = Setup::new();
    let jobs = STEPS.len() as i128 + 2;
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.buyer, &(PRICE * (jobs - 1)));

    let rejected = s.job_at(Step::Opened);
    s.client.reject(&rejected.job_id);
    let cheated = Batch::with_wrong_keys(s.create(), ROWS, &[9]);
    s.take_to(&cheated, Step::Released);
    s.client.challenge(
        &cheated.job_id,
        &9,
        &cheated.ciphertext_hash(&s.env, 9),
        &cheated.key_hash(&s.env, 9),
        &cheated.proof(&s.env, 9),
    );
    let abandoned: Vec<_> = STEPS.into_iter().map(|step| s.job_at(step)).collect();

    let mut unsettled = STEPS.len() as i128;
    for batch in abandoned {
        assert_eq!(s.token.balance(&s.client.address), PRICE * unsettled);
        if s.env.ledger().timestamp() <= s.client.get_job(&batch.job_id).deadline {
            s.go_past_deadline(batch.job_id);
        }
        s.env.set_auths(&[]); // no signature from either side is needed
        s.client.settle_expired(&batch.job_id);
        unsettled -= 1;
    }
    // Paid once in full, and for two samples: one rejected, one left undecided.
    let worker = PRICE + 40 * XLM;
    s.assert_paid(worker, PRICE * jobs - worker);
}
