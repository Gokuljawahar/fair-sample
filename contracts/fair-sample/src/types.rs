use soroban_sdk::{contracterror, contractevent, contracttype, Address, BytesN, Env, Vec};

use crate::Proof;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    NoSuchJob = 1,
    BadTerms = 2,
    SameParty = 3,
    /// The job is not at the step this call belongs to.
    WrongState = 4,
    /// The deadline for this step has passed.
    TooLate = 5,
    /// The deadline has not passed yet.
    TooEarly = 6,
    /// The secret does not match the hash its owner committed.
    WrongSecret = 7,
    /// The number of openings differs from the number of drawn rows.
    WrongSample = 8,
    /// The row does not belong to the committed root at that position.
    BadProof = 9,
    WrongMasterKey = 10,
    /// A challenge named a row whose key matches the commitment.
    KeyIsCorrect = 11,
    NothingOwed = 12,
}

/// How a job ended, and so who was paid.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Worker gets the full price.
    Paid,
    /// Worker gets the sample fee, buyer gets the rest. Also used when the
    /// buyer does not decide in time.
    Rejected,
    /// The next three refund the buyer in full.
    CheatProven,
    WorkerVanished,
    BuyerVanished,
}

/// Each state is named after what has just happened.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum State {
    /// Waiting for the worker to commit.
    Funded,
    /// Waiting for the buyer's secret.
    Committed,
    /// Waiting for the worker to reveal their secret and open the sample.
    Revealed,
    /// Waiting for the buyer to accept or reject.
    Opened,
    /// Waiting for the worker's master key.
    Accepted,
    /// Waiting for the challenge window to end.
    Released,
    Closed(Outcome),
}

/// Seconds allowed for each step. The buyer proposes them; the worker agrees
/// by committing.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Windows {
    pub commit: u64,
    pub reveal: u64,
    pub open: u64,
    pub decide: u64,
    pub release: u64,
    pub challenge: u64,
}

impl Windows {
    pub(crate) fn all_within(&self, min: u64, max: u64) -> bool {
        [
            self.commit,
            self.reveal,
            self.open,
            self.decide,
            self.release,
            self.challenge,
        ]
        .iter()
        .all(|w| (min..=max).contains(w))
    }
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Job {
    pub buyer: Address,
    pub worker: Address,
    pub price: i128,
    /// price * sample_size / rows, rounded down.
    pub sample_fee: i128,
    pub rows: u32,
    pub sample_size: u32,
    pub windows: Windows,
    pub state: State,
    /// Last second, in ledger time, at which the current step may be taken.
    pub deadline: u64,
    pub buyer_secret_hash: BytesN<32>,
    pub buyer_secret: Option<BytesN<32>>,
    pub worker_secret_hash: Option<BytesN<32>>,
    pub worker_secret: Option<BytesN<32>>,
    pub root: Option<BytesN<32>>,
    pub master_hash: Option<BytesN<32>>,
    pub master_key: Option<BytesN<32>>,
    /// Drawn row numbers, ascending. Empty until the sample is opened.
    pub sample: Vec<u32>,
    /// Keys of the drawn rows, in the same order as `sample`.
    pub opened_keys: Vec<BytesN<32>>,
}

impl Job {
    pub(crate) fn advance(&mut self, env: &Env, state: State, window: u64) {
        self.state = state;
        self.deadline = env.ledger().timestamp() + window;
    }
}

/// What the worker reveals for one drawn row.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Opening {
    pub ciphertext_hash: BytesN<32>,
    pub row_key: BytesN<32>,
    pub proof: Proof,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Token,
    NextJob,
    Job(u64),
    Owed(Address),
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JobChanged {
    #[topic]
    pub id: u64,
    pub state: State,
}
