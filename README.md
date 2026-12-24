# Fair Sample

For freelance data labellers whose finished work gets rejected without pay. The
buyer checks a random sample, then either pays to unlock the rest or never gets
it. Nobody judges a dispute.

Runs on **Stellar testnet only**, with free test XLM. Not audited.

## See it on testnet

[testnet/RESULTS.md](testnet/RESULTS.md) has the contract and a link to every
transaction for the accept, reject and cheat paths.

## How to run

You need [Node.js](https://nodejs.org) 22.12 or newer. No accounts, keys or
environment variables: wallets are created for each run, funded by Friendbot and
never saved.

```
npm ci
npm run demo
```

The demo takes about two minutes, checks every payout and rewrites
`testnet/RESULTS.md`.

To run the contract tests or redeploy (needed after a testnet reset), also
install [Rust and the Stellar CLI 30+](https://developers.stellar.org/docs/build/smart-contracts/getting-started/setup),
then:

```
npm test                            # off-chain code
stellar contract build
cargo test -- --include-ignored     # contract
npm run deploy                      # new contract on testnet
```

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

In the demo, one script plays both sides and passes the file in memory.
