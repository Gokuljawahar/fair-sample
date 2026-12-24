// 200 made-up product reviews with a sentiment label. No personal data.
const items = [
  "kettle", "desk lamp", "backpack", "phone case", "water bottle",
  "keyboard", "umbrella", "notebook", "travel mug", "wall clock",
];
const opinions = [
  ["works exactly as described", "positive"],
  ["broke after two days", "negative"],
  ["arrived on a Tuesday", "neutral"],
  ["feels sturdy and well made", "positive"],
  ["is smaller than the photo suggests", "negative"],
  ["comes in three colours", "neutral"],
  ["was worth every rupee", "positive"],
  ["stopped working within a week", "negative"],
  ["is the same as last year's model", "neutral"],
  ["looks even better in person", "positive"],
  ["has a strange smell", "negative"],
  ["ships in a cardboard box", "neutral"],
  ["made my mornings easier", "positive"],
  ["scratches far too easily", "negative"],
  ["has a printed manual", "neutral"],
  ["is easy to clean", "positive"],
  ["was missing a part", "negative"],
  ["weighs about 400 grams", "neutral"],
  ["still looks new after months", "positive"],
  ["is not worth the price", "negative"],
];

export const rows = items.flatMap((item) =>
  opinions.map(([opinion, label]) => ({ text: `The ${item} ${opinion}.`, label })),
);
