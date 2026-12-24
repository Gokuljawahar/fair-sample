// Builds the contract and deploys it to testnet from a throwaway wallet:
//   npm run deploy
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { Asset, Operation, TransactionBuilder, contract, hash } from "@stellar/stellar-sdk";
import {
  PASSPHRASE, assertTestnet, contractLink, newWallet, server, txLink, walletOptions,
} from "../client/chain.js";

const ROOT = new URL("../", import.meta.url);
const WASM = new URL("target/wasm32v1-none/release/fair_sample.wasm", ROOT);

try {
  execFileSync("stellar", ["contract", "build"], { cwd: ROOT, stdio: "inherit" });
} catch (error) {
  if (error.code !== "ENOENT") throw error;
  throw new Error("Stellar CLI not found: https://developers.stellar.org/docs/tools/cli/install-cli");
}
const wasm = readFileSync(WASM);

await assertTestnet();
console.log("Funding a throwaway wallet with Friendbot...");
const wallet = await newWallet();

console.log("Uploading the contract code...");
const upload = await server.prepareTransaction(
  new TransactionBuilder(await server.getAccount(wallet.publicKey()), {
    fee: "1000",
    networkPassphrase: PASSPHRASE,
  })
    .addOperation(Operation.uploadContractWasm({ wasm }))
    .setTimeout(60)
    .build(),
);
upload.sign(wallet);
const sent = await server.sendTransaction(upload);
const uploaded = await server.pollTransaction(sent.hash, { attempts: 40 });
if (uploaded.status !== "SUCCESS") throw new Error(`Upload failed: ${uploaded.status}`);

console.log("Creating the contract...");
const token = Asset.native().contractId(PASSPHRASE);
const wasmHash = Buffer.from(hash(wasm)).toString("hex");
const deploy = await contract.Client.deploy(
  { token },
  { wasmHash, format: "hex", ...walletOptions(wallet) },
);
const deployed = await deploy.signAndSend();
const contractId = deployed.result.options.contractId;
const deployTx = deployed.getTransactionResponse.txHash;

const record = {
  network: "testnet",
  deployedAt: new Date().toISOString(),
  contractId,
  contractLink: contractLink(contractId),
  wasmHash,
  token,
  uploadTx: txLink(sent.hash),
  deployTx: txLink(deployTx),
};
writeFileSync(new URL("testnet/contract.json", ROOT), JSON.stringify(record, null, 2) + "\n");
console.log(record);
console.log("Saved to testnet/contract.json. Next: npm run demo");
