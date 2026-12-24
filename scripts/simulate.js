// How often a 20-row sample from 200 catches at least one bad row, using the
// same draw as the contract:
//   npm run simulate
import { draw, newSecret } from "../client/protocol.js";

const [ROWS, SAMPLE, DRAWS] = [200, 20, 100_000];
const badCounts = [2, 10, 20, 40];
const caught = badCounts.map(() => 0);
const root = newSecret();

for (let i = 0; i < DRAWS; i++) {
  // Call rows 0..bad-1 the bad ones: every row is equally likely to be drawn.
  const lowest = draw(newSecret(), newSecret(), root, i, ROWS, SAMPLE)[0];
  badCounts.forEach((bad, k) => (caught[k] += lowest < bad));
}

const percent = (x) => `${(100 * x).toFixed(1)}%`;
console.log(`${DRAWS.toLocaleString("en")} draws\n\n| Bad rows | Exact | Simulated |\n| --- | --- | --- |`);
badCounts.forEach((bad, k) => {
  let missed = 1;
  for (let i = 0; i < SAMPLE; i++) missed *= (ROWS - bad - i) / (ROWS - i);
  console.log(`| ${percent(bad / ROWS)} | ${percent(1 - missed)} | ${percent(caught[k] / DRAWS)} |`);
});
