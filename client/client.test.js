import assert from "node:assert/strict";
import { test } from "node:test";
import { SAFETY_SECONDS, secondsToSend } from "./deadline.js";
import {
  decryptRow, draw, fileMatches, findWrongKey, newSecret, packWork, rowKey,
} from "./protocol.js";

const rows = Array.from({ length: 200 }, (_, i) => ({ text: `row ${i}`, label: "ok" }));
const master = newSecret();

test("keys are never sent close to or after the deadline", () => {
  for (const now of [1000, 1001, 2000, 1000 - SAFETY_SECONDS + 1]) {
    assert.throws(() => secondsToSend(1000n, now, "release_key"), /Refusing to send release_key/);
  }
});

test("a transaction that reveals keys expires before the deadline", () => {
  for (let left = SAFETY_SECONDS; left < 500; left++) {
    const valid = secondsToSend(1000 + left, 1000, "release_key");
    assert.ok(valid > 0 && valid < left);
  }
});

test("the master key opens every row, and the file matches its root", () => {
  const work = packWork(rows, 7n, master);
  assert.ok(fileMatches(work.file, 200, work.root));
  assert.equal(findWrongKey(work.file, 7n, master), null);
  work.file.forEach(({ ciphertext }, i) =>
    assert.deepEqual(decryptRow(rowKey(master, 7n, i), ciphertext), rows[i]));
  assert.equal(new Set(work.file.map((row) => row.ciphertext.length)).size, 1);
});

test("a changed file and a wrong key are noticed", () => {
  const work = packWork(rows, 7n, master, [150]);
  assert.equal(findWrongKey(work.file, 7n, master).index, 150);
  work.file[3].ciphertext[0] ^= 1;
  assert.ok(!fileMatches(work.file, 200, work.root));
  assert.ok(!fileMatches(work.file.slice(1), 200, work.root));
});

test("the draw gives different rows in range", () => {
  for (let i = 0; i < 200; i++) {
    const drawn = draw(newSecret(), newSecret(), master, 1n, 200, 20);
    assert.equal(new Set(drawn).size, 20);
    assert.ok(drawn.every((row) => row >= 0 && row < 200));
  }
});
