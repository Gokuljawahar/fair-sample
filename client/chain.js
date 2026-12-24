// Talking to Stellar testnet. This file refuses to use any other network.
import { Keypair, Networks, contract, rpc, scValToNative } from "@stellar/stellar-sdk";
import { secondsToSend } from "./deadline.js";

export const RPC_URL = process.env.STELLAR_RPC_URL ?? "https://soroban-testnet.stellar.org";
export const PASSPHRASE = Networks.TESTNET;
export const server = new rpc.Server(RPC_URL);

const EXPLORER = "https://stellar.expert/explorer/testnet";
export const txLink = (hash) => `${EXPLORER}/tx/${hash}`;
export const contractLink = (id) => `${EXPLORER}/contract/${id}`;

export async function assertTestnet() {
  const { passphrase } = await server.getNetwork();
  if (passphrase !== PASSPHRASE) throw new Error(`${RPC_URL} is not Stellar testnet`);
}

/** A new wallet that exists only in memory, with 10,000 free test XLM. */
export async function newWallet() {
  const keypair = Keypair.random();
  for (let attempt = 1; ; attempt++) {
    const reply = await fetch(`https://friendbot.stellar.org/?addr=${keypair.publicKey()}`);
    if (reply.ok) break;
    if (attempt === 4) throw new Error(`Friendbot failed: HTTP ${reply.status}`);
    await new Promise((resolve) => setTimeout(resolve, attempt * 3000));
  }
  // Friendbot can answer before the RPC server has seen the account.
  for (let i = 0; i < 20; i++) {
    try {
      await server.getAccount(keypair.publicKey());
      return keypair;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 1000));
    }
  }
  throw new Error("The new wallet did not appear on testnet");
}

export const walletOptions = (keypair) => ({
  rpcUrl: RPC_URL,
  networkPassphrase: PASSPHRASE,
  publicKey: keypair.publicKey(),
  ...contract.basicNodeSigner(keypair, PASSPHRASE),
});

export async function ledgerTime() {
  return Number((await server.getLatestLedger()).closeTime);
}

/** One party's view of the contract. */
export class Party {
  static async connect(contractId, keypair) {
    const party = new Party();
    party.address = keypair.publicKey();
    party.client = await contract.Client.from({ contractId, ...walletOptions(keypair) });
    return party;
  }

  async read(method, args) {
    return (await this.client[method](args)).result;
  }

  /** Sends one call and waits for it. Returns its result, hash and payouts. */
  async send(method, args, options) {
    const call = await this.client[method](args, options);
    const sent = await call.signAndSend();
    const reply = sent.getTransactionResponse;
    if (reply?.status !== "SUCCESS") throw new Error(`${method} failed: ${reply?.status}`);
    return {
      method,
      result: sent.result,
      hash: reply.txHash,
      time: Number(reply.createdAt),
      transfers: transfersIn(reply),
    };
  }

  /** For calls that give away keys: checks the clock before anything leaves. */
  async sendKeys(method, args) {
    const job = await this.read("get_job", { id: args.id });
    const timeoutInSeconds = secondsToSend(job.deadline, await ledgerTime(), method);
    return this.send(method, args, { timeoutInSeconds });
  }
}

/** Token transfers the transaction really made, as reported by the network. */
function transfersIn(reply) {
  return reply.events.contractEventsXdr
    .flat()
    .map((event) => event.body.v0)
    .map((body) => [body.topics.map((topic) => scValToNative(topic)), scValToNative(body.data)])
    .filter(([topics]) => topics[0] === "transfer")
    .map(([[, from, to], data]) => ({ from, to, amount: BigInt(data?.amount ?? data) }));
}
