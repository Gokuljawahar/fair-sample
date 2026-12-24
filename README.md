# Fair Sample

**[See it in your browser](https://gokuljawahar.github.io/fair-sample/)**: recorded testnet runs, no wallet needed.

For freelance data labellers whose finished work gets rejected without pay. The
buyer checks a random sample, then either pays to unlock the rest or never gets
it. Nobody judges a dispute.

Runs on **Stellar testnet only**, with free test XLM. Not audited.

**Who it is for:** a freelancer who labels data in batches for buyers they don't
know, and a buyer who wants to check quality before paying for the whole batch.

**What rejecting costs:** in the demo, a buyer who rejects 200 rows pays for the
20 they saw and never gets the other 180.

## See it on testnet

| Path | Worker | Buyer gets back | Rows the buyer can read | Final transaction |
| --- | --- | --- | --- | --- |
| Accept | 200 XLM | 0 | 200 | [worker collects](https://stellar.expert/explorer/testnet/tx/3e1d6821c08d20b2f86bfee34e8d565a06f0bf8ac884a7799534e5f058fcd25e) |
| Reject | 20 XLM | 180 XLM | 20 | [buyer rejects](https://stellar.expert/explorer/testnet/tx/91d033a7a8699cfee4995364fb2c52cd27c16977bd448f22749bec4f2ba14af3) |
| Cheat | 0 | 200 XLM | 197 | [buyer proves a wrong key](https://stellar.expert/explorer/testnet/tx/55f2c2e53ca40d2ef672bb4937816882e277d30643df2f37a5392261d86784f2) |

Contract: [`CBYPO5O4W4E7CW5EMVFUOQ735PJUS4PPEKQP455XZRF6S5MLNL43LXDX`](https://stellar.expert/explorer/testnet/contract/CBYPO5O4W4E7CW5EMVFUOQ735PJUS4PPEKQP455XZRF6S5MLNL43LXDX).
Every step is linked in [testnet/RESULTS.md](testnet/RESULTS.md).

## What a sample catches

Chance that 20 rows drawn from 200 include at least one bad row:

| Bad rows in the batch | Exact | Measured over 100,000 draws |
| --- | --- | --- |
| 1% | 19.0% | 19.1% |
| 5% | 66.0% | 66.1% |
| 10% | 89.1% | 89.1% |
| 20% | 99.1% | 99.1% |

A sample is weak against a few bad rows: at 1% it misses them four times in five.
`npm run simulate` repeats this with the same draw the contract uses.

## How to run

You need [Node.js](https://nodejs.org) 22.12 or newer. No accounts, keys or
environment variables: wallets are created for each run, funded by Friendbot and
never saved.

```
npm ci
npm run demo
```

The demo takes about two minutes, checks every payout and rewrites
`testnet/RESULTS.md`, plus `testnet/runs.json`, which the web page (`index.html`)
replays.

To run the contract tests or redeploy (needed after a testnet reset), also
install [Rust and the Stellar CLI 30+](https://developers.stellar.org/docs/build/smart-contracts/getting-started/setup),
then:

```
npm test                            # off-chain code
stellar contract build
cargo test -- --include-ignored     # contract
npm run deploy                      # new contract on testnet
```

If a run is interrupted, its job keeps the locked test XLM until someone settles
it. `npm run status` lists every job and the contract's real balance, and
`npm run status -- --settle` closes the jobs whose deadline has passed.

## How it works

1. **Fund.** The buyer locks the price and commits the hash of a secret.
2. **Commit.** The worker encrypts every row with its own key, and commits one
   Merkle root, the hash of a master key and the hash of their own secret. The
   encrypted file goes to the buyer privately.
3. **Reveal.** The buyer checks the file against the root and reveals their
   secret, still unable to work out the draw.
4. **Open.** The worker reveals their secret and the keys of the drawn rows in
   one call. The contract mixes both secrets with the root to draw the rows.
5. **Decide.** Reject, or silence: the worker is paid for the sample and the
   rest stays locked. Accept: the worker publishes the master key.
6. **Challenge.** The buyer can prove that a key was wrong and is refunded.
   Otherwise the worker collects the full price.

Every step has a deadline. After it, anyone can call `settle_expired` to pay out.

## Limits

- Sampling catches bad work by chance, not with certainty.
- Rubbish hidden in a row outside the sample is not caught. A challenge proves a
  wrong key, not wrong contents, and the contract can't tell if a label is right.
- After seeing the draw, a worker can refuse to open it. They earn nothing and
  the buyer is refunded, but the buyer has lost time.
- The buyer can still leave before the draw, with a full refund.
- A buyer can reject good work. They pay for the sample and don't get the rest.
- Revealed keys are public on the network. Anyone who has the encrypted file can
  then read those rows, so the file must be shared privately.
- When a wrong key is proven, the buyer is refunded in full and can still read
  the rows whose keys were right.
- The contract can't prove that the file was delivered. The buyer must check it
  before revealing.
- A key sent too late would be public but unpaid. The client refuses to open the
  sample or release the master key within 30 seconds of the deadline.
- Buyers have to agree to work this way.

## What is simplified in the demo

- One script plays both sides and passes the encrypted file in memory.
- The 200 rows are made-up product reviews in `scripts/dataset.js`.
- The money is test XLM with no value.

## Earlier work

The method is not new. This project builds on:

- [DEFS](https://doi.org/10.3390/electronics10121455) (2021), data exchange with
  a free random sample.
- [FairSwap](https://eprint.iacr.org/2018/740) (2018), fair exchange with proofs
  of cheating.
- [Handover](https://github.com/dedoyin21/handover-pay-to-unlock), pay-to-unlock
  freelance files on another network.

What differs here: the sample is paid, the job is labelling work, and it runs on
Stellar.

## Licence

[MIT](LICENSE)
