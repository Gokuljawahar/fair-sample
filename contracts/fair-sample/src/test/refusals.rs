//! Calls the contract must refuse. A refused call changes nothing.
use soroban_sdk::{testutils::Address as _, Address, BytesN, Vec};

use super::offchain::{draw, leaf, sha, tree, Batch};
use super::setup::{Setup, Step, BUYER_SECRET, PRICE, ROWS, SAMPLE, STEPS, WINDOWS, WORKER_SECRET};
use crate::{
    Error, Opening, Outcome, State, Windows, MAX_ROWS, MAX_SAMPLE, MAX_WINDOW, MIN_WINDOW,
};

/// Runs a `try_` call and returns the contract error, or `None` on success.
macro_rules! error {
    ($call:expr) => {
        match $call {
            Ok(_) => None,
            Err(Ok(error)) => Some(Error::try_from(error).unwrap()),
            Err(Err(other)) => panic!("failed without a contract error: {other:?}"),
        }
    };
}

/// Calls every step function with otherwise correct arguments.
fn call_all(s: &Setup, batch: &Batch) -> [(&'static str, Step, Option<Error>); 7] {
    let (c, id) = (&s.client, &batch.job_id);
    let sample = s.drawn(batch);
    [
        (
            "commit_work",
            Step::Funded,
            error!(c.try_commit_work(
                id,
                &batch.root(&s.env),
                &s.bytes(&sha(&[&batch.master])),
                &s.bytes(&sha(&[&WORKER_SECRET]))
            )),
        ),
        (
            "reveal_secret",
            Step::Committed,
            error!(c.try_reveal_secret(id, &s.bytes(&BUYER_SECRET))),
        ),
        (
            "open_sample",
            Step::Revealed,
            error!(c.try_open_sample(
                id,
                &s.bytes(&WORKER_SECRET),
                &batch.openings(&s.env, &sample)
            )),
        ),
        ("reject", Step::Opened, error!(c.try_reject(id))),
        ("accept", Step::Opened, error!(c.try_accept(id))),
        (
            "release_key",
            Step::Accepted,
            error!(c.try_release_key(id, &s.bytes(&batch.master))),
        ),
        (
            "challenge",
            Step::Released,
            error!(c.try_challenge(
                id,
                &0,
                &batch.ciphertext_hash(&s.env, 0),
                &batch.key_hash(&s.env, 0),
                &batch.proof(&s.env, 0),
            )),
        ),
    ]
}

/// Covers calls made too soon, and calls repeated after they worked.
#[test]
fn every_call_is_refused_at_every_other_step() {
    for step in STEPS {
        let s = Setup::new();
        let batch = s.job_at(step);
        let before = s.client.get_job(&batch.job_id);
        // Only calls for other steps, so the job stays where it is.
        s.go_past_deadline(batch.job_id);
        for (name, allowed_at, error) in call_all(&s, &batch) {
            let expected = if allowed_at == step {
                Error::TooLate
            } else {
                Error::WrongState
            };
            assert_eq!(error, Some(expected), "{name} at {step:?}");
        }
        assert_eq!(s.client.get_job(&batch.job_id), before);
    }
}

#[test]
fn nothing_works_on_a_closed_job() {
    let s = Setup::new();
    let batch = s.job_at(Step::Opened);
    s.client.reject(&batch.job_id);
    for (name, _, error) in call_all(&s, &batch) {
        assert_eq!(error, Some(Error::WrongState), "{name}");
    }
    s.advance(1_000_000);
    assert_eq!(
        error!(s.client.try_settle_expired(&batch.job_id)),
        Some(Error::WrongState)
    );
}

#[test]
fn steps_work_in_their_last_second_and_settling_does_not() {
    let s = Setup::new();
    let batch = Batch::honest(s.create(), ROWS);
    let id = batch.job_id;
    let windows = [
        WINDOWS.commit,
        WINDOWS.reveal,
        WINDOWS.open,
        WINDOWS.decide,
        WINDOWS.release,
        WINDOWS.challenge,
    ];
    for (step, window) in STEPS.into_iter().zip(windows) {
        assert_eq!(
            s.client.get_job(&id).deadline,
            s.env.ledger().timestamp() + window
        );
        s.go_to_deadline(id);
        assert_eq!(
            error!(s.client.try_settle_expired(&id)),
            Some(Error::TooEarly),
            "{step:?}"
        );
        match step {
            Step::Funded => s.commit(&batch),
            Step::Committed => drop(s.reveal(id)),
            Step::Revealed => s.open(&batch),
            Step::Opened => s.client.accept(&id),
            Step::Accepted => s.release(&batch),
            Step::Released => {}
        }
    }
    s.advance(1);
    assert_eq!(s.client.settle_expired(&id), Outcome::Paid);
}

#[test]
fn every_step_needs_the_right_signature() {
    for step in STEPS {
        let s = Setup::new();
        let batch = s.job_at(step);
        s.env.set_auths(&[]);
        let (c, id) = (&s.client, &batch.job_id);
        let sample = s.drawn(&batch);
        let refused = match step {
            Step::Funded => c
                .try_commit_work(
                    id,
                    &batch.root(&s.env),
                    &s.bytes(&[0; 32]),
                    &s.bytes(&[0; 32]),
                )
                .is_err(),
            Step::Committed => c.try_reveal_secret(id, &s.bytes(&BUYER_SECRET)).is_err(),
            Step::Revealed => c
                .try_open_sample(
                    id,
                    &s.bytes(&WORKER_SECRET),
                    &batch.openings(&s.env, &sample),
                )
                .is_err(),
            Step::Opened => c.try_accept(id).is_err() && c.try_reject(id).is_err(),
            Step::Accepted => c.try_release_key(id, &s.bytes(&batch.master)).is_err(),
            Step::Released => c
                .try_challenge(
                    id,
                    &0,
                    &batch.ciphertext_hash(&s.env, 0),
                    &batch.key_hash(&s.env, 0),
                    &batch.proof(&s.env, 0),
                )
                .is_err(),
        };
        assert!(refused, "{step:?}");
    }
}

/// The signature asked for must be the right party's, not just anyone's.
#[test]
fn each_step_asks_the_right_party() {
    let s = Setup::new();
    let batch = Batch::honest(s.create(), ROWS);
    let signer = || s.env.auths()[0].0.clone();
    assert_eq!(signer(), s.buyer);
    s.commit(&batch);
    assert_eq!(signer(), s.worker);
    s.reveal(batch.job_id);
    assert_eq!(signer(), s.buyer);
    let sample = s.drawn(&batch);
    s.client.open_sample(
        &batch.job_id,
        &s.bytes(&WORKER_SECRET),
        &batch.openings(&s.env, &sample),
    );
    assert_eq!(signer(), s.worker);
    s.client.accept(&batch.job_id);
    assert_eq!(signer(), s.buyer);
    s.release(&batch);
    assert_eq!(signer(), s.worker);
}

#[test]
fn a_different_secret_is_refused() {
    let s = Setup::new();
    let batch = s.job_at(Step::Committed);
    assert_eq!(
        error!(s
            .client
            .try_reveal_secret(&batch.job_id, &s.bytes(&[43; 32]))),
        Some(Error::WrongSecret)
    );
}

#[test]
fn a_different_worker_secret_is_refused() {
    let s = Setup::new();
    let batch = s.job_at(Step::Revealed);
    let before = s.client.get_job(&batch.job_id);
    // The openings match the wrong secret's own draw, so only the hash check
    // stands between the worker and a second try at the sample.
    let other = [25; 32];
    let drawn = draw(
        &BUYER_SECRET,
        &other,
        &batch.levels.last().unwrap()[0],
        batch.job_id,
        ROWS,
        SAMPLE,
    );
    let openings = batch.openings(&s.env, &Vec::from_slice(&s.env, &drawn));
    assert_eq!(
        error!(s
            .client
            .try_open_sample(&batch.job_id, &s.bytes(&other), &openings)),
        Some(Error::WrongSecret)
    );
    assert_eq!(s.client.get_job(&batch.job_id), before);
}

#[test]
fn a_different_master_key_is_refused() {
    let s = Setup::new();
    let batch = s.job_at(Step::Accepted);
    assert_eq!(
        error!(s.client.try_release_key(&batch.job_id, &s.bytes(&[8; 32]))),
        Some(Error::WrongMasterKey)
    );
}

fn open_with(change: impl Fn(&Setup, &Batch, &Vec<u32>, &mut Vec<Opening>)) -> Option<Error> {
    let s = Setup::new();
    let batch = s.job_at(Step::Revealed);
    let sample = s.drawn(&batch);
    let mut openings = batch.openings(&s.env, &sample);
    change(&s, &batch, &sample, &mut openings);
    let result =
        error!(s
            .client
            .try_open_sample(&batch.job_id, &s.bytes(&WORKER_SECRET), &openings));
    if result.is_some() {
        assert_eq!(s.client.get_job(&batch.job_id).state, State::Revealed);
    }
    result
}

#[test]
fn unchanged_openings_are_accepted() {
    assert_eq!(open_with(|_, _, _, _| {}), None);
}

#[test]
fn swapped_rows_are_refused() {
    let error = open_with(|_, _, _, openings| {
        let first = openings.get(0).unwrap();
        openings.set(0, openings.get(1).unwrap());
        openings.set(1, first);
    });
    assert_eq!(error, Some(Error::BadProof));
}

#[test]
fn a_row_that_was_not_drawn_is_refused() {
    let error = open_with(|s, batch, sample, openings| {
        let other = (0..ROWS).find(|row| !sample.contains(row)).unwrap();
        openings.set(0, batch.opening(&s.env, other));
    });
    assert_eq!(error, Some(Error::BadProof));
}

#[test]
fn missing_or_extra_openings_are_refused() {
    let missing = open_with(|_, _, _, openings| drop(openings.pop_back()));
    let extra = open_with(|_, _, _, openings| openings.push_back(openings.get(0).unwrap()));
    assert_eq!(
        (missing, extra),
        (Some(Error::WrongSample), Some(Error::WrongSample))
    );
}

#[test]
fn a_false_key_text_or_proof_is_refused() {
    let changes: [fn(&mut Opening, BytesN<32>); 5] = [
        |opening, junk| opening.row_key = junk,
        |opening, junk| opening.ciphertext_hash = junk,
        |opening, junk| opening.proof.set(3, junk),
        |opening, junk| opening.proof.push_back(junk),
        |opening, _| drop(opening.proof.pop_back()),
    ];
    for (number, change) in changes.iter().enumerate() {
        let error = open_with(|s, _, _, openings| {
            let mut last = openings.last().unwrap();
            change(&mut last, s.bytes(&[9; 32]));
            openings.set(openings.len() - 1, last);
        });
        assert_eq!(error, Some(Error::BadProof), "change {number}");
    }
}

/// A worker commits a good and a bad copy of row 0, both labelled "row 0", and
/// hopes to show whichever suits the draw. Position decides, so only one works.
#[test]
fn a_second_copy_of_a_row_at_another_position_is_refused() {
    let s = Setup::new();
    let (text, key) = ([1; 32], [2; 32]);
    let leaves = (0..4).map(|_| leaf(0, &text, &sha(&[&key]))).collect();
    let levels = tree(leaves);
    let root = s.bytes(&levels[2][0]);
    let proof_at = |position: usize| {
        Vec::from_array(
            &s.env,
            [
                s.bytes(&levels[0][position ^ 1]),
                s.bytes(&levels[1][(position >> 1) ^ 1]),
            ],
        )
    };
    let verify = |row, position| {
        let leaf = crate::protocol::leaf(&s.env, 0, &s.bytes(&text), &s.bytes(&sha(&[&key])));
        crate::protocol::verify(&s.env, &root, 4, row, leaf, &proof_at(position))
    };
    assert!(verify(0, 0));
    // The contract always builds the leaf from the drawn row number, so the
    // copy at position 2 can't be opened as row 2 either.
    let honest_leaf = crate::protocol::leaf(&s.env, 2, &s.bytes(&text), &s.bytes(&sha(&[&key])));
    assert!(!crate::protocol::verify(
        &s.env,
        &root,
        4,
        2,
        honest_leaf,
        &proof_at(2)
    ));
}

#[test]
fn a_challenge_against_a_correct_row_is_refused() {
    let s = Setup::new();
    let batch = s.job_at(Step::Released);
    for row in [0, 77, ROWS - 1] {
        let error = error!(s.client.try_challenge(
            &batch.job_id,
            &row,
            &batch.ciphertext_hash(&s.env, row),
            &batch.key_hash(&s.env, row),
            &batch.proof(&s.env, row),
        ));
        assert_eq!(error, Some(Error::KeyIsCorrect));
    }
}

#[test]
fn a_challenge_with_an_invented_or_swapped_row_is_refused() {
    let s = Setup::new();
    let batch = s.job_at(Step::Released);
    let (text, key) = (batch.ciphertext_hash(&s.env, 5), batch.key_hash(&s.env, 5));
    let proof = batch.proof(&s.env, 5);
    let junk = s.bytes(&[9; 32]);
    let attempts = [
        (5, &text, &junk),      // invented key hash
        (5, &junk, &key),       // invented ciphertext
        (6, &text, &key),       // row 5 presented as row 6
        (ROWS, &text, &key),    // padding
        (5 + 256, &text, &key), // same path, row number out of range
        (u32::MAX, &text, &key),
    ];
    for (row, text, key) in attempts {
        let error = error!(s
            .client
            .try_challenge(&batch.job_id, &row, text, key, &proof));
        assert_eq!(error, Some(Error::BadProof), "row {row}");
    }
}

#[test]
fn bad_terms_are_refused() {
    let s = Setup::new();
    let try_terms = |worker: &Address, price: i128, rows: u32, sample: u32, windows: Windows| {
        error!(s.client.try_create_job(
            &s.buyer,
            worker,
            &price,
            &rows,
            &sample,
            &s.bytes(&[0; 32]),
            &windows,
        ))
    };
    let bad = Some(Error::BadTerms);
    assert_eq!(
        try_terms(&s.buyer, PRICE, ROWS, SAMPLE, WINDOWS),
        Some(Error::SameParty)
    );
    for (rows, sample) in [
        (0, 0),
        (1, 1),
        (ROWS, 0),
        (ROWS, ROWS),
        (20, 20),
        (ROWS, MAX_SAMPLE + 1),
        (MAX_ROWS + 1, SAMPLE),
    ] {
        assert_eq!(
            try_terms(&s.worker, PRICE, rows, sample, WINDOWS),
            bad,
            "{rows}/{sample}"
        );
    }
    // 9 * 20 / 200 rounds down to a free sample.
    for price in [-PRICE, 0, 9, i128::MAX] {
        assert_eq!(
            try_terms(&s.worker, price, ROWS, SAMPLE, WINDOWS),
            bad,
            "price {price}"
        );
    }
    for window in [0, MIN_WINDOW - 1, MAX_WINDOW + 1, u64::MAX] {
        for step in 0..6 {
            let mut windows = WINDOWS;
            *[
                &mut windows.commit,
                &mut windows.reveal,
                &mut windows.open,
                &mut windows.decide,
                &mut windows.release,
                &mut windows.challenge,
            ][step] = window;
            assert_eq!(try_terms(&s.worker, PRICE, ROWS, SAMPLE, windows), bad);
        }
    }
    assert_eq!(s.token.balance(&s.buyer), PRICE, "nothing was taken");
}

#[test]
fn a_job_that_does_not_exist_is_refused() {
    let s = Setup::new();
    assert_eq!(error!(s.client.try_get_job(&5)), Some(Error::NoSuchJob));
    assert_eq!(
        error!(s.client.try_settle_expired(&5)),
        Some(Error::NoSuchJob)
    );
}

#[test]
fn a_buyer_without_the_money_cannot_create_a_job() {
    let s = Setup::new();
    let poor = Address::generate(&s.env);
    let result = s.client.try_create_job(
        &poor,
        &s.worker,
        &PRICE,
        &ROWS,
        &SAMPLE,
        &s.bytes(&[0; 32]),
        &WINDOWS,
    );
    assert!(result.is_err());
    assert_eq!(error!(s.client.try_get_job(&0)), Some(Error::NoSuchJob));
}

/// A worker who hides a real leaf in the padding can't have it treated as a row.
#[test]
fn a_leaf_planted_in_the_padding_is_not_a_row() {
    let s = Setup::new();
    let (text, key_hash) = ([1; 32], [2; 32]);
    let levels = tree((0..4).map(|row| leaf(row, &text, &key_hash)).collect());
    let proof = Vec::from_array(&s.env, [s.bytes(&levels[0][2]), s.bytes(&levels[1][0])]);
    let verify = |rows| {
        let planted = s.bytes(&levels[0][3]);
        crate::protocol::verify(&s.env, &s.bytes(&levels[2][0]), rows, 3, planted, &proof)
    };
    assert!(verify(4), "a real fourth row");
    assert!(!verify(3), "padding of a three-row job");
}
