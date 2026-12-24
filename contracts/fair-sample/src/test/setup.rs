use soroban_sdk::{
    testutils::{Address as _, IssuerFlags, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, Vec,
};

use super::offchain::{draw, sha, Batch};
use crate::{FairSample, FairSampleClient, Windows};

/// 1 XLM in stroops, its smallest unit.
pub const XLM: i128 = 10_000_000;
pub const PRICE: i128 = 200 * XLM;
pub const ROWS: u32 = 200;
pub const SAMPLE: u32 = 20;
pub const BUYER_SECRET: [u8; 32] = [42; 32];
pub const WORKER_SECRET: [u8; 32] = [24; 32];

/// All different, so a test fails if a step uses another step's window.
pub const WINDOWS: Windows = Windows {
    commit: 100,
    reveal: 200,
    open: 300,
    decide: 400,
    release: 500,
    challenge: 600,
};

pub struct Setup {
    pub env: Env,
    pub client: FairSampleClient<'static>,
    pub token: TokenClient<'static>,
    pub buyer: Address,
    pub worker: Address,
}

impl Setup {
    pub fn new() -> Self {
        Self::build(|env, token| env.register(FairSample, (token,)))
    }

    /// Runs the compiled contract, as the network does.
    pub fn from_wasm(wasm: &[u8]) -> Self {
        Self::build(|env, token| env.register(wasm, (token,)))
    }

    fn build(register: impl Fn(&Env, Address) -> Address) -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_000_000);
        let asset = env.register_stellar_asset_contract_v2(Address::generate(&env));
        asset.issuer().set_flag(IssuerFlags::RevocableFlag);
        let contract = register(&env, asset.address());
        let (buyer, worker) = (Address::generate(&env), Address::generate(&env));
        StellarAssetClient::new(&env, &asset.address()).mint(&buyer, &PRICE);
        Self {
            client: FairSampleClient::new(&env, &contract),
            token: TokenClient::new(&env, &asset.address()),
            buyer,
            worker,
            env,
        }
    }

    pub fn bytes(&self, value: &[u8; 32]) -> BytesN<32> {
        BytesN::from_array(&self.env, value)
    }

    pub fn create(&self) -> u64 {
        self.create_sized(ROWS, SAMPLE)
    }

    pub fn create_sized(&self, rows: u32, sample: u32) -> u64 {
        self.client.create_job(
            &self.buyer,
            &self.worker,
            &PRICE,
            &rows,
            &sample,
            &self.bytes(&sha(&[&BUYER_SECRET])),
            &WINDOWS,
        )
    }

    pub fn commit(&self, batch: &Batch) {
        self.client.commit_work(
            &batch.job_id,
            &batch.root(&self.env),
            &self.bytes(&sha(&[&batch.master])),
            &self.bytes(&sha(&[&WORKER_SECRET])),
        );
    }

    pub fn reveal(&self, id: u64) {
        self.client.reveal_secret(&id, &self.bytes(&BUYER_SECRET))
    }

    /// The rows the worker works out once the buyer's secret is public.
    pub fn drawn(&self, batch: &Batch) -> Vec<u32> {
        let job = self.client.get_job(&batch.job_id);
        let drawn = draw(
            &BUYER_SECRET,
            &WORKER_SECRET,
            &batch.levels.last().unwrap()[0],
            batch.job_id,
            job.rows,
            job.sample_size,
        );
        Vec::from_slice(&self.env, &drawn)
    }

    pub fn open(&self, batch: &Batch) {
        self.client.open_sample(
            &batch.job_id,
            &self.bytes(&WORKER_SECRET),
            &batch.openings(&self.env, &self.drawn(batch)),
        );
    }

    pub fn release(&self, batch: &Batch) {
        self.client
            .release_key(&batch.job_id, &self.bytes(&batch.master));
    }

    pub fn advance(&self, seconds: u64) {
        let now = self.env.ledger().timestamp();
        self.env.ledger().set_timestamp(now + seconds);
    }

    /// Moves to the last second in which the current step is allowed.
    pub fn go_to_deadline(&self, id: u64) {
        self.env
            .ledger()
            .set_timestamp(self.client.get_job(&id).deadline);
    }

    pub fn go_past_deadline(&self, id: u64) {
        self.go_to_deadline(id);
        self.advance(1);
    }

    /// Checks both payouts, and that the contract kept nothing.
    pub fn assert_paid(&self, worker: i128, buyer: i128) {
        assert_eq!(self.token.balance(&self.worker), worker, "worker balance");
        assert_eq!(self.token.balance(&self.buyer), buyer, "buyer balance");
        assert_eq!(
            self.token.balance(&self.client.address),
            0,
            "contract balance"
        );
    }
}

/// How far to take a job before a test begins.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Step {
    Funded,
    Committed,
    Revealed,
    Opened,
    Accepted,
    Released,
}

pub const STEPS: [Step; 6] = [
    Step::Funded,
    Step::Committed,
    Step::Revealed,
    Step::Opened,
    Step::Accepted,
    Step::Released,
];

impl Setup {
    /// Creates a job and takes it to `step` with honest work.
    pub fn job_at(&self, step: Step) -> Batch {
        let batch = Batch::honest(self.create(), ROWS);
        self.take_to(&batch, step);
        batch
    }

    pub fn take_to(&self, batch: &Batch, step: Step) {
        let id = batch.job_id;
        if step >= Step::Committed {
            self.commit(batch);
        }
        if step >= Step::Revealed {
            self.reveal(id);
        }
        if step >= Step::Opened {
            self.open(batch);
        }
        if step >= Step::Accepted {
            self.client.accept(&id);
        }
        if step >= Step::Released {
            self.release(batch);
        }
    }
}
