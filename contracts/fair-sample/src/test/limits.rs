//! Measures the compiled contract against the network's limits. The SDK's test
//! host also enforces mainnet's limits on every call in every test.
use std::println;

use soroban_sdk::xdr::ToXdr;

use super::offchain::Batch;
use super::setup::{Setup, Step, WORKER_SECRET};
use crate::{MAX_ROWS, MAX_SAMPLE};

const WASM: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/wasm32v1-none/release/fair_sample.wasm"
);

// Read from testnet on 2026-12-24; mainnet's documented values are the same.
const MAX_INSTRUCTIONS: i64 = 400_000_000;
const MAX_MEMORY: i64 = 41_943_040;
const MAX_WRITE_BYTES: u32 = 132_096;
const MAX_EVENT_BYTES: u32 = 16_384;
const MAX_TX_BYTES: u32 = 132_096;

fn measure(rows: u32, sample: u32) {
    let wasm = std::fs::read(WASM).expect("run `stellar contract build` first");
    let s = Setup::from_wasm(&wasm);
    let batch = Batch::honest(s.create_sized(rows, sample), rows);
    let report = |step: &str, argument_bytes: u32| {
        let used = s.env.cost_estimate().resources();
        println!(
            "{sample} of {rows} | {step:<14} | {:>10} instructions | {:>8} memory | {:>5} written | {:>4} events | {:>6} argument bytes",
            used.instructions, used.mem_bytes, used.write_bytes, used.contract_events_size_bytes, argument_bytes,
        );
        assert!(used.instructions < MAX_INSTRUCTIONS / 2);
        assert!(used.mem_bytes < MAX_MEMORY / 2);
        assert!(used.write_bytes < MAX_WRITE_BYTES / 2);
        assert!(used.contract_events_size_bytes < MAX_EVENT_BYTES / 2);
        assert!(argument_bytes < MAX_TX_BYTES / 2);
    };
    s.take_to(&batch, Step::Committed);
    s.reveal(batch.job_id);
    report("reveal_secret", 0);
    let openings = batch.openings(&s.env, &s.drawn(&batch));
    let size = openings.clone().to_xdr(&s.env).len();
    s.client
        .open_sample(&batch.job_id, &s.bytes(&WORKER_SECRET), &openings);
    report("open_sample", size);
}

#[test]
#[ignore = "needs the compiled contract: run `stellar contract build` first"]
fn the_demo_sample_opens_in_one_transaction() {
    measure(200, 20);
}

#[test]
#[ignore = "needs the compiled contract: run `stellar contract build` first"]
fn the_largest_sample_opens_in_one_transaction() {
    measure(MAX_ROWS, MAX_SAMPLE);
}
