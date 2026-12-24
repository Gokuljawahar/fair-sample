// Both sides' off-chain work: encrypting rows, building the Merkle tree and
// repeating the draw. The hashing rules are documented in
// contracts/fair-sample/src/protocol.rs. Runs in Node and in the browser.
import { chacha20poly1305 } from "@noble/ciphers/chacha.js";
import { sha256 } from "@noble/hashes/sha2.js";
import { bytesToHex, concatBytes, randomBytes } from "@noble/hashes/utils.js";

/** Every row is padded to this many bytes, so its size says nothing about it. */
export const ROW_BYTES = 256;
// Each key encrypts exactly one row, so a fixed nonce is safe.
const NONCE = new Uint8Array(12);

const hash = (...parts) => sha256(concatBytes(...parts));
const tag = (byte) => Uint8Array.of(byte);
const same = (a, b) => bytesToHex(a) === bytesToHex(b);

function integer(value, bytes) {
  const out = new Uint8Array(bytes);
  const view = new DataView(out.buffer);
  if (bytes === 4) view.setUint32(0, value);
  else view.setBigUint64(0, BigInt(value));
  return out;
}

/** Use for master keys and secrets: 32 new random bytes for every job. */
export const newSecret = () => randomBytes(32);
export const hashOf = (bytes) => hash(bytes);

export const rowKey = (masterKey, jobId, row) =>
  hash(tag(2), masterKey, integer(jobId, 8), integer(row, 4));

const leaf = (row, ciphertextHash, keyHash) =>
  hash(tag(0), integer(row, 4), ciphertextHash, keyHash);

function encryptRow(key, value) {
  const text = new TextEncoder().encode(JSON.stringify(value));
  if (text.length > ROW_BYTES) throw new Error(`A row is longer than ${ROW_BYTES} bytes`);
  const padded = new Uint8Array(ROW_BYTES).fill(32);
  padded.set(text);
  return chacha20poly1305(key, NONCE).encrypt(padded);
}

/** Returns the row, or `null` if the key does not open it. */
export function decryptRow(key, ciphertext) {
  try {
    const padded = chacha20poly1305(key, NONCE).decrypt(ciphertext);
    return JSON.parse(new TextDecoder().decode(padded));
  } catch {
    return null;
  }
}

/** Tree levels from the padded leaves to the root. */
function buildTree(file) {
  const leaves = file.map((row, i) => leaf(i, hash(row.ciphertext), row.keyHash));
  while (leaves.length & (leaves.length - 1)) leaves.push(new Uint8Array(32));
  const levels = [leaves];
  while (levels.at(-1).length > 1) {
    const below = levels.at(-1);
    levels.push(
      Array.from({ length: below.length / 2 }, (_, i) =>
        hash(tag(1), below[2 * i], below[2 * i + 1]),
      ),
    );
  }
  return levels;
}

const proofFor = (levels, row) =>
  levels.slice(0, -1).map((level, depth) => level[(row >> depth) ^ 1]);

/**
 * Encrypts the finished rows. `file` goes to the buyer privately; everything
 * else stays with the worker. `wrongKeyRows` is for the cheating demo.
 */
export function packWork(rows, jobId, masterKey, wrongKeyRows = []) {
  const keys = rows.map((_, i) =>
    wrongKeyRows.includes(i) ? newSecret() : rowKey(masterKey, jobId, i),
  );
  const file = rows.map((row, i) => ({
    ciphertext: encryptRow(keys[i], row),
    keyHash: hash(keys[i]),
  }));
  const levels = buildTree(file);
  return {
    file,
    root: levels.at(-1)[0],
    open: (row) => ({
      ciphertext_hash: hash(file[row].ciphertext),
      row_key: keys[row],
      proof: proofFor(levels, row),
    }),
  };
}

/** The buyer's check before revealing: is this the file that was committed? */
export const fileMatches = (file, rows, root) =>
  file.length === rows && same(buildTree(file).at(-1)[0], root);

/** The buyer's check after the master key is out: the first broken row, if any. */
export function findWrongKey(file, jobId, masterKey) {
  const row = file.findIndex(
    ({ keyHash }, i) => !same(hash(rowKey(masterKey, jobId, i)), keyHash),
  );
  if (row < 0) return null;
  return {
    index: row,
    ciphertext_hash: hash(file[row].ciphertext),
    key_hash: file[row].keyHash,
    proof: proofFor(buildTree(file), row),
  };
}

/** The contract's draw: `count` different rows, ascending. */
export function draw(buyerSecret, workerSecret, root, jobId, rows, count) {
  const seed = hash(tag(3), buyerSecret, workerSecret, root, integer(jobId, 8));
  const drawn = new Set();
  for (let j = rows - count; j < rows; j++) {
    const random = hash(tag(4), seed, integer(j, 4)).slice(0, 16);
    const pick = Number(BigInt("0x" + bytesToHex(random)) % BigInt(j + 1));
    drawn.add(drawn.has(pick) ? j : pick);
  }
  return [...drawn].sort((a, b) => a - b);
}
