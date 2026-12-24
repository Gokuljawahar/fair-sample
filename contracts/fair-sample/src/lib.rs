//! Fair Sample: pay for a random sample of finished work, then unlock the rest
//! or never get it.
//!
//! ```text
//! create_job -> commit_work -> reveal_secret -> open_sample -> accept -> release_key -> settle_expired (worker paid)
//!                                                          |                         \-> challenge (buyer refunded)
//!                                                          \-> reject (worker paid for the sample only)
//! ```
//!
//! Every state has a deadline. An action is allowed up to and including the
//! deadline; after it, anyone may call `settle_expired`, which applies the one
//! outcome defined for that state.
#![no_std]
// `create_job` takes its terms as named arguments so the CLI can show them.
#![allow(clippy::too_many_arguments)]

#[cfg(test)]
extern crate std;

mod protocol;
mod types;

#[cfg(test)]
mod test;

pub use protocol::Proof;
pub use types::*;

use soroban_sdk::{
    contract, contractimpl, panic_with_error, token::TokenClient, Address, BytesN, Env, Vec,
};

/// Largest batch. Keeps Merkle proofs at 10 hashes or fewer.
pub const MAX_ROWS: u32 = 1024;
/// Largest sample. `open_sample` checks it in one transaction; see the
/// `limits` test for the measured cost.
pub const MAX_SAMPLE: u32 = 50;
/// Shortest and longest time allowed for any one step, in seconds.
pub const MIN_WINDOW: u64 = 30;
pub const MAX_WINDOW: u64 = 7 * 24 * 60 * 60;

/// Storage lifetime, in ledgers of about 5 seconds: 60 days, which is longer
/// than six steps of `MAX_WINDOW`.
const TTL_EXTEND_TO: u32 = 60 * 17_280;
const TTL_THRESHOLD: u32 = TTL_EXTEND_TO - 17_280;

#[contract]
pub struct FairSample;

#[contractimpl]
impl FairSample {
    /// `token` is the only asset this contract holds. Fixing it at deployment
    /// means a job can't name a hostile token contract.
    pub fn __constructor(env: Env, token: Address) {
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::NextJob, &0u64);
    }

    /// Step 1. The buyer locks the full price and commits to
    /// `sha256(buyer_secret)`, where the secret is 32 random bytes.
    pub fn create_job(
        env: Env,
        buyer: Address,
        worker: Address,
        price: i128,
        rows: u32,
        sample_size: u32,
        buyer_secret_hash: BytesN<32>,
        windows: Windows,
    ) -> u64 {
        buyer.require_auth();
        check(&env, buyer != worker, Error::SameParty);
        check(&env, (2..=MAX_ROWS).contains(&rows), Error::BadTerms);
        check(
            &env,
            (1..=MAX_SAMPLE).contains(&sample_size) && sample_size < rows,
            Error::BadTerms,
        );
        check(
            &env,
            windows.all_within(MIN_WINDOW, MAX_WINDOW),
            Error::BadTerms,
        );
        // The sample must be worth something, or rejecting would be free.
        let sample_fee = price
            .checked_mul(sample_size as i128)
            .unwrap_or_else(|| panic_with_error!(&env, Error::BadTerms))
            / rows as i128;
        check(&env, sample_fee > 0, Error::BadTerms);

        let id: u64 = env.storage().instance().get(&DataKey::NextJob).unwrap();
        env.storage().instance().set(&DataKey::NextJob, &(id + 1));
        let job = Job {
            buyer: buyer.clone(),
            worker,
            price,
            sample_fee,
            rows,
            sample_size,
            deadline: env.ledger().timestamp() + windows.commit,
            windows,
            state: State::Funded,
            buyer_secret_hash,
            buyer_secret: None,
            worker_secret_hash: None,
            worker_secret: None,
            root: None,
            master_hash: None,
            master_key: None,
            sample: Vec::new(&env),
            opened_keys: Vec::new(&env),
        };
        save(&env, id, &job);
        token(&env).transfer(&buyer, env.current_contract_address(), &price);
        id
    }

    /// Step 2. The worker commits the Merkle root over all rows,
    /// `sha256(master_key)` and `sha256(worker_secret)`.
    pub fn commit_work(
        env: Env,
        id: u64,
        root: BytesN<32>,
        master_hash: BytesN<32>,
        worker_secret_hash: BytesN<32>,
    ) {
        let mut job = open_job(&env, id, State::Funded);
        job.worker.require_auth();
        job.root = Some(root);
        job.master_hash = Some(master_hash);
        job.worker_secret_hash = Some(worker_secret_hash);
        job.advance(&env, State::Committed, job.windows.reveal);
        save(&env, id, &job);
    }

    /// Step 3. The buyer confirms that the delivered file matches the root by
    /// revealing their secret. They can't work out the draw yet, because it
    /// also depends on the worker's secret.
    ///
    /// Check the file first: once the sample is open, the worker is paid for it.
    pub fn reveal_secret(env: Env, id: u64, buyer_secret: BytesN<32>) {
        let mut job = open_job(&env, id, State::Committed);
        job.buyer.require_auth();
        check(
            &env,
            protocol::sha256(&env, &buyer_secret) == job.buyer_secret_hash,
            Error::WrongSecret,
        );
        job.buyer_secret = Some(buyer_secret);
        job.advance(&env, State::Revealed, job.windows.open);
        save(&env, id, &job);
    }

    /// Step 4. The worker reveals their secret, which fixes the sample, and
    /// the keys of the drawn rows, one opening per row in ascending order.
    ///
    /// A late or refused call still shows these secrets to the network, so
    /// clients must not send it close to the deadline.
    pub fn open_sample(env: Env, id: u64, worker_secret: BytesN<32>, openings: Vec<Opening>) {
        let mut job = open_job(&env, id, State::Revealed);
        job.worker.require_auth();
        check(
            &env,
            Some(protocol::sha256(&env, &worker_secret)) == job.worker_secret_hash,
            Error::WrongSecret,
        );
        check(&env, openings.len() == job.sample_size, Error::WrongSample);
        let root = job.root.clone().unwrap();
        job.sample = protocol::draw(
            &env,
            job.buyer_secret.as_ref().unwrap(),
            &worker_secret,
            &root,
            id,
            job.rows,
            job.sample_size,
        );
        for (index, opening) in job.sample.iter().zip(openings.iter()) {
            // The row number comes from the draw, never from the worker.
            let leaf = protocol::leaf(
                &env,
                index,
                &opening.ciphertext_hash,
                &protocol::sha256(&env, &opening.row_key),
            );
            check(
                &env,
                protocol::verify(&env, &root, job.rows, index, leaf, &opening.proof),
                Error::BadProof,
            );
            job.opened_keys.push_back(opening.row_key);
        }
        job.worker_secret = Some(worker_secret);
        job.advance(&env, State::Opened, job.windows.decide);
        save(&env, id, &job);
    }

    /// Step 5a. The buyer declines the rest. The worker is paid for the
    /// sample and the buyer gets the remainder back.
    pub fn reject(env: Env, id: u64) {
        let job = open_job(&env, id, State::Opened);
        job.buyer.require_auth();
        close(&env, id, job, Outcome::Rejected);
    }

    /// Step 5b. The buyer agrees to pay in full once the master key is out.
    pub fn accept(env: Env, id: u64) {
        let mut job = open_job(&env, id, State::Opened);
        job.buyer.require_auth();
        job.advance(&env, State::Accepted, job.windows.release);
        save(&env, id, &job);
    }

    /// Step 5c. The worker publishes the master key, which opens every row.
    pub fn release_key(env: Env, id: u64, master_key: BytesN<32>) {
        let mut job = open_job(&env, id, State::Accepted);
        job.worker.require_auth();
        check(
            &env,
            Some(protocol::sha256(&env, &master_key)) == job.master_hash,
            Error::WrongMasterKey,
        );
        job.master_key = Some(master_key);
        job.advance(&env, State::Released, job.windows.challenge);
        save(&env, id, &job);
    }

    /// Step 6. The buyer shows a committed row whose key hash is not the one
    /// the master key gives. The full price goes back to the buyer.
    pub fn challenge(
        env: Env,
        id: u64,
        index: u32,
        ciphertext_hash: BytesN<32>,
        key_hash: BytesN<32>,
        proof: Proof,
    ) {
        let job = open_job(&env, id, State::Released);
        job.buyer.require_auth();
        let leaf = protocol::leaf(&env, index, &ciphertext_hash, &key_hash);
        check(
            &env,
            protocol::verify(
                &env,
                job.root.as_ref().unwrap(),
                job.rows,
                index,
                leaf,
                &proof,
            ),
            Error::BadProof,
        );
        let promised = protocol::row_key(&env, job.master_key.as_ref().unwrap(), id, index);
        check(
            &env,
            protocol::sha256(&env, &promised) != key_hash,
            Error::KeyIsCorrect,
        );
        close(&env, id, job, Outcome::CheatProven);
    }

    /// Ends a job whose current deadline has passed. Anyone may call it, so
    /// neither side can hold the money by going silent.
    pub fn settle_expired(env: Env, id: u64) -> Outcome {
        let job = load(&env, id);
        let outcome = match job.state {
            State::Funded | State::Revealed | State::Accepted => Outcome::WorkerVanished,
            State::Committed => Outcome::BuyerVanished,
            State::Opened => Outcome::Rejected,
            State::Released => Outcome::Paid,
            State::Closed(_) => panic_with_error!(&env, Error::WrongState),
        };
        check(
            &env,
            env.ledger().timestamp() > job.deadline,
            Error::TooEarly,
        );
        close(&env, id, job, outcome.clone());
        outcome
    }

    /// Collects a payout that could not be delivered when its job closed.
    pub fn claim(env: Env, to: Address) -> i128 {
        let key = DataKey::Owed(to.clone());
        let amount: i128 = env.storage().persistent().get(&key).unwrap_or(0);
        check(&env, amount > 0, Error::NothingOwed);
        env.storage().persistent().remove(&key);
        token(&env).transfer(&env.current_contract_address(), &to, &amount);
        amount
    }

    pub fn get_job(env: Env, id: u64) -> Job {
        load(&env, id)
    }

    pub fn owed(env: Env, to: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Owed(to))
            .unwrap_or(0)
    }

    pub fn token(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Token).unwrap()
    }
}

fn check(env: &Env, ok: bool, error: Error) {
    if !ok {
        panic_with_error!(env, error);
    }
}

fn token(env: &Env) -> TokenClient<'_> {
    TokenClient::new(env, &FairSample::token(env.clone()))
}

fn load(env: &Env, id: u64) -> Job {
    env.storage()
        .persistent()
        .get(&DataKey::Job(id))
        .unwrap_or_else(|| panic_with_error!(env, Error::NoSuchJob))
}

/// Loads a job that must be in `state` with its deadline not yet passed.
fn open_job(env: &Env, id: u64, state: State) -> Job {
    let job = load(env, id);
    check(env, job.state == state, Error::WrongState);
    check(
        env,
        env.ledger().timestamp() <= job.deadline,
        Error::TooLate,
    );
    job
}

fn save(env: &Env, id: u64, job: &Job) {
    let key = DataKey::Job(id);
    let storage = env.storage();
    storage.persistent().set(&key, job);
    storage
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    storage.instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
    JobChanged {
        id,
        state: job.state.clone(),
    }
    .publish(env);
}

/// The only place that pays out. The state is saved before any transfer.
fn close(env: &Env, id: u64, mut job: Job, outcome: Outcome) {
    let to_worker = match outcome {
        Outcome::Paid => job.price,
        Outcome::Rejected => job.sample_fee,
        Outcome::CheatProven | Outcome::WorkerVanished | Outcome::BuyerVanished => 0,
    };
    job.state = State::Closed(outcome);
    save(env, id, &job);
    pay(env, &job.worker, to_worker);
    pay(env, &job.buyer, job.price - to_worker);
}

/// Pays now, or records the debt if the transfer fails. Without this, a worker
/// who deletes their account could block the buyer's refund.
fn pay(env: &Env, to: &Address, amount: i128) {
    if amount == 0 {
        return;
    }
    let sent = token(env).try_transfer(&env.current_contract_address(), to, &amount);
    if !matches!(sent, Ok(Ok(()))) {
        let key = DataKey::Owed(to.clone());
        let owed: i128 = env.storage().persistent().get(&key).unwrap_or(0);
        env.storage().persistent().set(&key, &(owed + amount));
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
}
