// Replays testnet/runs.json, which `npm run demo` records. Nothing here talks
// to the network: every number shown comes from that file.
import { rows } from "../scripts/dataset.js";

const STEP_MS = 2200;
const $ = (id) => document.getElementById(id);
const txLink = (hash) => `https://stellar.expert/explorer/testnet/tx/${hash}`;

/** What each contract call means to someone who has never seen this before. */
const CAPTIONS = {
  create_job: () => "The buyer locks the full price in the contract.",
  commit_work: () => "The worker sends all 200 rows encrypted. The buyer can't read any yet.",
  reveal_secret: () => "The buyer confirms the file arrived. Neither side could choose the sample.",
  open_sample: (run) => `${run.sample.length} random rows open. Now the buyer decides.`,
  reject: (run) =>
    `The buyer rejects. The worker still gets ${run.workerPaid} XLM, and ${run.unreadable.length} rows stay locked for good.`,
  accept: () => "The buyer accepts. The worker must now release the key to be paid.",
  release_key: () => "The key is out. The buyer has a short time to prove a key is wrong.",
  settle_expired: (run) => `Nobody proved a problem. The worker collects ${run.workerPaid} XLM.`,
  challenge: (run) =>
    `The buyer proves a key was wrong and gets ${run.buyerRefunded} XLM back. The worker gets nothing.`,
};

const cells = (id) =>
  rows.map(() => $(id).appendChild(document.createElement("i")));
const workerCells = cells("worker-rows");
const buyerCells = cells("buyer-rows");

let data, run, step, timer;

/** The state of the run just after step `at`. */
function stateAt(at) {
  const done = new Set(run.steps.slice(0, at + 1).map(({ method }) => method));
  const finished = at === run.steps.length - 1;
  const sample = new Set(run.sample);
  const unreadable = new Set(run.unreadable);
  const status = rows.map((_, row) => {
    if (done.has("release_key")) return unreadable.has(row) ? "wrong" : "open";
    return done.has("open_sample") && sample.has(row) ? "open" : "locked";
  });
  return {
    status,
    worker: finished ? run.workerPaid : 0,
    buyer: finished ? run.buyerRefunded : 0,
    held: finished ? 0 : data.price,
  };
}

function show(at) {
  step = at;
  const { status, worker, buyer, held } = stateAt(at);
  const count = (name) => status.filter((s) => s === name).length;
  const [open, locked, wrong] = ["open", "locked", "wrong"].map(count);

  $("now").textContent = CAPTIONS[run.steps[at].method](run);
  $("worker-money").textContent = worker;
  $("buyer-money").textContent = buyer;
  $("held").textContent = held;
  status.forEach((name, row) => {
    workerCells[row].className = name;
    buyerCells[row].className = name;
  });
  const wrongText = wrong ? `, ${wrong} with a wrong key` : "";
  $("worker-count").textContent = `${open} rows handed over, ${locked} kept back${wrongText}`;
  $("buyer-count").textContent = `${open} rows readable, ${locked} locked${wrongText}`;
  for (const side of ["worker", "buyer"]) {
    $(`${side}-rows`).setAttribute("aria-label", $(`${side}-count`).textContent);
  }
  showPreview(status);
  [...$("steps").children].forEach((item, i) => {
    item.className = i === at ? "current" : i > at ? "ahead" : "";
    item.firstChild.toggleAttribute("aria-current", i === at);
  });
}

/** Two sampled rows and two others, so locked and open can be compared. */
function showPreview(status) {
  const hidden = run.unreadable.length ? run.unreadable : rows.map((_, row) => row);
  const others = hidden.filter((row) => !run.sample.includes(row)).slice(0, 2);
  const picked = [...run.sample.slice(0, 2), ...others].sort((a, b) => a - b);
  $("preview").replaceChildren(
    ...picked.map((row) => {
      const item = document.createElement("li");
      const name = document.createElement("b");
      name.textContent = `Row ${row}`;
      const text = document.createElement("span");
      const inner = text.appendChild(document.createElement("span"));
      if (status[row] === "open") {
        inner.className = "read";
        inner.textContent = `${rows[row].text} (${rows[row].label})`;
      } else if (status[row] === "wrong") {
        inner.className = "bad";
        inner.textContent = "The key does not open this row";
      } else {
        inner.className = "redacted";
        inner.textContent = "Locked, so the buyer can't read it";
      }
      item.append(name, text);
      return item;
    }),
  );
}

function stop() {
  clearInterval(timer);
  timer = undefined;
  $("toggle").textContent = step === run.steps.length - 1 ? "Replay" : "Continue";
}

function play(from) {
  clearInterval(timer);
  show(from);
  $("toggle").textContent = "Pause";
  timer = setInterval(() => {
    show(step + 1);
    if (step === run.steps.length - 1) stop();
  }, STEP_MS);
}

function choose(name) {
  clearInterval(timer);
  run = data.runs.find((candidate) => candidate.name === name);
  document.querySelectorAll("[data-run]").forEach((button) =>
    button.setAttribute("aria-pressed", button.dataset.run === name));
  $("steps").replaceChildren(
    ...run.steps.map(({ step: label, hash }, i) => {
      const item = document.createElement("li");
      const jump = document.createElement("button");
      jump.type = "button";
      jump.textContent = label;
      jump.onclick = () => { show(i); stop(); };
      const link = document.createElement("a");
      link.href = txLink(hash);
      link.target = "_blank";
      link.rel = "noopener";
      link.textContent = "Transaction";
      link.setAttribute("aria-label", `Transaction: ${label}`);
      item.append(jump, link);
      return item;
    }),
  );
}

try {
  const reply = await fetch(new URL("../testnet/runs.json", import.meta.url));
  if (!reply.ok) throw new Error(`HTTP ${reply.status}`);
  data = await reply.json();
  $("contract").href = `https://stellar.expert/explorer/testnet/contract/${data.contractId}`;
  $("date").textContent = new Date(data.runs[0].steps[0].time * 1000)
    .toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });
  document.querySelectorAll("[data-run]").forEach((button) => {
    button.onclick = () => { choose(button.dataset.run); play(0); };
  });
  $("toggle").hidden = false;
  $("toggle").onclick = () => {
    if (timer) stop();
    else play(step === run.steps.length - 1 ? 0 : step);
  };
  // Start on the ending that answers the story above: a rejection, already done.
  choose("reject");
  show(run.steps.length - 1);
  stop();
} catch (error) {
  $("now").textContent = "The recorded runs did not load. They are also in testnet/RESULTS.md in the repo.";
  console.error(error);
}
