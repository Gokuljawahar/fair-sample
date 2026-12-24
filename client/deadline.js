// A call that arrives after its deadline fails, but everyone can still read
// what was in it. So a call that gives away keys is never sent late.

/** Seconds that must be left before a call that reveals keys may be sent. */
export const SAFETY_SECONDS = 30;
/** Longest time a sent transaction stays valid. */
const MAX_VALID_SECONDS = 60;

/**
 * Returns how many seconds the transaction may stay valid, or throws if it is
 * too close to the deadline. The result always runs out before the deadline.
 */
export function secondsToSend(deadline, now, step) {
  const left = Number(deadline) - Number(now);
  if (left < SAFETY_SECONDS) {
    throw new Error(
      `Refusing to send ${step}: ${Math.max(left, 0)}s left, ${SAFETY_SECONDS}s needed. ` +
        "A late call would fail but still reveal the keys.",
    );
  }
  return Math.min(MAX_VALID_SECONDS, left - SAFETY_SECONDS / 2);
}
