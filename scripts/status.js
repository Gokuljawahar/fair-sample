// Lists every job in the deployed contract and checks that the contract holds
// exactly the money of the unfinished ones:
//   npm run status              only looks
//   npm run status -- --settle  also closes jobs whose deadline has passed
import { readFileSync } from "node:fs";
import { contract } from "@stellar/stellar-sdk";
import { Party, assertTestnet, ledgerTime, newWallet, txLink, walletOptions } from "../client/chain.js";

const XLM = 10_000_000n;
const { contractId, token } = JSON.parse(
  readFileSync(new URL("../testnet/contract.json", import.meta.url), "utf8"),
);
const settle = process.argv.includes("--settle");

await assertTestnet();
// Reading needs an account to simulate with, so this uses a throwaway one.
const wallet = await newWallet();
const party = await Party.connect(contractId, wallet);
const xlm = await contract.Client.from({ contractId: token, ...walletOptions(wallet) });

async function allJobs() {
  const jobs = [];
  for (let id = 0n; ; id++) {
    const job = (await party.client.get_job({ id })).result;
    // The only error get_job can return is NoSuchJob.
    if (!job.state) return jobs;
    jobs.push({ id, ...job });
  }
}

let jobs = await allJobs();
const now = await ledgerTime();
if (settle) {
  for (const job of jobs) {
    if (job.state.tag === "Closed" || Number(job.deadline) >= now) continue;
    const { hash } = await party.send("settle_expired", { id: job.id });
    console.log(`Settled job ${job.id}: ${txLink(hash)}`);
  }
  jobs = await allJobs();
}

let locked = 0n;
for (const { id, state, price, deadline } of jobs) {
  const closed = state.tag === "Closed";
  if (!closed) locked += price;
  const detail = closed ? state.values[0].tag
    : `${price / XLM} XLM locked, deadline ${Number(deadline) < now ? "passed" : "ahead"}`;
  console.log(`Job ${id}: ${state.tag} (${detail})`);
}
const held = (await xlm.balance({ id: contractId })).result;
console.log(`Contract holds ${Number(held) / Number(XLM)} XLM; unfinished jobs account for ${locked / XLM} XLM`);
if (held !== locked) {
  console.error("These differ. Payouts waiting to be claimed (see `owed`) would explain it.");
  process.exitCode = 1;
}
