// Runs accept, reject and cheat on testnet with throwaway wallets:
//   npm run demo
import { readFileSync, writeFileSync } from "node:fs";
import {
  Party, assertTestnet, contractLink, newWallet, server, txLink,
} from "../client/chain.js";
import {
  decryptRow, draw, fileMatches, findWrongKey, hashOf, newSecret, packWork, rowKey,
} from "../client/protocol.js";
import { rows } from "./dataset.js";

const XLM = 10_000_000n;
const PRICE = 200n * XLM;
const SAMPLE = 20;
const CONTRACT_FILE = new URL("../testnet/contract.json", import.meta.url);
const RESULTS_FILE = new URL("../testnet/RESULTS.md", import.meta.url);
// The web page replays this file.
const RUNS_FILE = new URL("../testnet/runs.json", import.meta.url);

const windows = (challenge) => ({
  commit: 600n, reveal: 600n, open: 600n, decide: 600n, release: 600n, challenge,
});

const PATHS = {
  accept: {
    title: "Good work, accepted",
    challenge: 30n,
    expected: { worker: 200n, buyer: 0n, readable: 200 },
  },
  reject: {
    title: "Rejected after the sample",
    challenge: 600n,
    expected: { worker: 20n, buyer: 180n, readable: 20 },
  },
  cheat: {
    title: "Wrong keys for three rows, proven by the buyer",
    challenge: 600n,
    wrongKeyRows: [31, 97, 164],
    expected: { worker: 0n, buyer: 200n, readable: null },
  },
};

const sleep = (seconds) => new Promise((resolve) => setTimeout(resolve, seconds * 1000));

async function setUp(name) {
  const [buyerWallet, workerWallet] = [await newWallet(), await newWallet()];
  return {
    name,
    ...PATHS[name],
    buyer: await Party.connect(contractId, buyerWallet),
    worker: await Party.connect(contractId, workerWallet),
    buyerSecret: newSecret(),
    steps: [],
  };
}

function record(run, step, tx) {
  run.steps.push({ method: tx.method, step, hash: tx.hash, time: tx.time });
  console.log(`[${run.name}] ${step}\n    ${txLink(tx.hash)}`);
  return tx;
}

async function fund(run) {
  const tx = await run.buyer.send("create_job", {
    buyer: run.buyer.address,
    worker: run.worker.address,
    price: PRICE,
    rows: rows.length,
    sample_size: SAMPLE,
    buyer_secret_hash: hashOf(run.buyerSecret),
    windows: windows(run.challenge),
  });
  run.id = tx.result;
  record(run, `Buyer locks 200 XLM (job ${run.id})`, tx);
}

async function play(run) {
  const { buyer, worker, id } = run;

  // Worker: encrypt, commit, and hand the file to the buyer off-chain.
  const [masterKey, workerSecret] = [newSecret(), newSecret()];
  const work = packWork(rows, id, masterKey, run.wrongKeyRows);
  record(run, "Worker commits the encrypted work", await worker.send("commit_work", {
    id,
    root: work.root,
    master_hash: hashOf(masterKey),
    worker_secret_hash: hashOf(workerSecret),
  }));
  const { file } = work;

  // Buyer: check the file against the chain, then reveal.
  let job = await buyer.read("get_job", { id });
  if (!fileMatches(file, job.rows, job.root)) throw new Error("The file does not match the root");
  record(run, "Buyer confirms the file and reveals their secret",
    await buyer.send("reveal_secret", { id, buyer_secret: run.buyerSecret }));

  // Worker: work out the draw and open exactly those rows.
  job = await worker.read("get_job", { id });
  const drawn = draw(job.buyer_secret, workerSecret, work.root, id, job.rows, job.sample_size);
  record(run, `Worker reveals their secret and opens ${drawn.length} rows`,
    await worker.sendKeys("open_sample", {
      id, worker_secret: workerSecret, openings: drawn.map(work.open),
    }));

  let last;
  if (run.name === "reject") {
    last = record(run, "Buyer rejects", await buyer.send("reject", { id }));
  } else {
    record(run, "Buyer accepts", await buyer.send("accept", { id }));
    record(run, "Worker releases the master key",
      await worker.sendKeys("release_key", { id, master_key: masterKey }));
    job = await buyer.read("get_job", { id });
    const wrong = findWrongKey(file, id, job.master_key);
    if (wrong) {
      const where = job.sample.includes(wrong.index) ? "sampled" : "hidden";
      last = record(run, `Buyer proves the key for ${where} row ${wrong.index} is wrong`,
        await buyer.send("challenge", { id, ...wrong }));
    } else {
      last = await settleAfterDeadline(run, job.deadline);
    }
  }
  await verify(run, file, last);
}

async function settleAfterDeadline(run, deadline) {
  while (Number((await server.getLatestLedger()).closeTime) <= Number(deadline)) await sleep(2);
  return record(run, "Challenge window ends, worker collects",
    await run.worker.send("settle_expired", { id: run.id }));
}

/** Compares payouts and readable rows with what the path promises. */
async function verify(run, file, last) {
  const paid = (to) =>
    last.transfers
      .filter((t) => t.from === contractId && t.to === to)
      .reduce((sum, t) => sum + t.amount, 0n);
  const job = await run.buyer.read("get_job", { id: run.id });
  const opened = new Map([...job.sample].map((row, i) => [row, job.opened_keys[i]]));
  const unreadable = [];
  file.forEach(({ ciphertext }, row) => {
    const keys = [opened.get(row), job.master_key && rowKey(job.master_key, run.id, row)];
    const opens = keys.some((key) => {
      const value = key && decryptRow(key, ciphertext);
      return value?.text === rows[row].text && value.label === rows[row].label;
    });
    if (!opens) unreadable.push(row);
  });
  const readable = rows.length - unreadable.length;
  run.outcome = job.state.values[0].tag;
  run.paid = { worker: paid(run.worker.address), buyer: paid(run.buyer.address) };
  run.readable = readable;
  run.sample = [...job.sample];
  run.unreadable = unreadable;

  const { expected } = run;
  const ok =
    run.paid.worker === expected.worker * XLM &&
    run.paid.buyer === expected.buyer * XLM &&
    (expected.readable === null || readable === expected.readable);
  if (!ok) {
    throw new Error(`[${run.name}] unexpected result: worker ${run.paid.worker}, ` +
      `buyer ${run.paid.buyer}, readable rows ${readable}`);
  }
  console.log(`[${run.name}] DONE: worker ${expected.worker} XLM, ` +
    `buyer ${expected.buyer} XLM, ${readable} rows readable`);
}

function report(runs) {
  const lines = [
    "# Testnet results",
    "",
    `Written by \`npm run demo\` on ${new Date().toISOString()}. Testnet is reset a few times a`,
    "year; after a reset these links stop working, and `npm run deploy` then `npm run demo`",
    "makes new ones.",
    "",
    `Contract: [\`${contractId}\`](${contractLink(contractId)})`,
    "",
    "| Path | Outcome | Worker is paid | Buyer gets back | Rows the buyer can read |",
    "| --- | --- | --- | --- | --- |",
    ...runs.map((r) =>
      `| ${r.title} | ${r.outcome} | ${r.paid.worker / XLM} XLM | ${r.paid.buyer / XLM} XLM | ${r.readable} of ${rows.length} |`),
  ];
  for (const run of runs) {
    lines.push("", `## ${run.title} (job ${run.id})`, "", "| Step | Transaction |", "| --- | --- |");
    lines.push(...run.steps.map(({ step, hash }) => `| ${step} | [\`${hash}\`](${txLink(hash)}) |`));
  }
  writeFileSync(RESULTS_FILE, lines.join("\n") + "\n");

  const recorded = runs.map((r) => ({
    name: r.name,
    job: Number(r.id),
    outcome: r.outcome,
    workerPaid: Number(r.paid.worker / XLM),
    buyerRefunded: Number(r.paid.buyer / XLM),
    sample: r.sample,
    unreadable: r.unreadable,
    steps: r.steps,
  }));
  writeFileSync(RUNS_FILE, JSON.stringify({ contractId, price: 200, runs: recorded }) + "\n");
}

await assertTestnet();
const { contractId } = JSON.parse(readFileSync(CONTRACT_FILE, "utf8"));
try {
  await server.getContractWasmByContractId(contractId);
} catch {
  throw new Error("The contract is not on testnet, perhaps after a reset. Run: npm run deploy");
}
console.log(`Contract ${contractLink(contractId)}\nFunding six throwaway wallets with Friendbot...`);

// Jobs are created one at a time because each takes the next job number. After
// that the three paths are independent and run together.
const runs = [];
runs.push(...(await Promise.all(Object.keys(PATHS).map(setUp))));
for (const run of runs) await fund(run);
await Promise.all(runs.map(play));
report(runs);
console.log("\nAll three paths ended as expected. Links saved to testnet/RESULTS.md");
