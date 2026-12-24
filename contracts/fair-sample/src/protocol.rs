//! The hashing rules both sides must follow off-chain. Every input is fixed
//! length and starts with its own tag byte, so no hash can stand in for
//! another. Integers are big-endian. `||` is concatenation.
//!
//! ```text
//! leaf     = sha256(0x00 || row u32 || sha256(encrypted row) || sha256(row key))
//! node     = sha256(0x01 || left || right)
//! row key  = sha256(0x02 || master key || job id u64 || row u32)
//! seed     = sha256(0x03 || buyer secret || worker secret || root || job id u64)
//! random j = sha256(0x04 || seed || j u32), first 16 bytes as an integer
//! ```
//!
//! The tree is padded with 32 zero bytes per missing leaf up to the next power
//! of two.
//! The master key and both secrets must be 32 fresh random bytes for
//! every job: a guessable or reused worker secret would let the buyer work out
//! the draw before revealing.

use soroban_sdk::{Bytes, BytesN, Env, Vec};

/// Sibling hashes from the leaf up to the root.
pub type Proof = Vec<BytesN<32>>;

const LEAF: u8 = 0;
const NODE: u8 = 1;
const ROW_KEY: u8 = 2;
const SEED: u8 = 3;
const RANDOM: u8 = 4;

pub fn sha256(env: &Env, value: &BytesN<32>) -> BytesN<32> {
    env.crypto().sha256(value.as_ref()).to_bytes()
}

fn tagged(env: &Env, tag: u8, parts: &[&[u8]]) -> BytesN<32> {
    let mut data = Bytes::from_array(env, &[tag]);
    for part in parts {
        data.extend_from_slice(part);
    }
    env.crypto().sha256(&data).to_bytes()
}

pub fn leaf(
    env: &Env,
    row: u32,
    ciphertext_hash: &BytesN<32>,
    key_hash: &BytesN<32>,
) -> BytesN<32> {
    tagged(
        env,
        LEAF,
        &[
            &row.to_be_bytes(),
            &ciphertext_hash.to_array(),
            &key_hash.to_array(),
        ],
    )
}

pub fn row_key(env: &Env, master_key: &BytesN<32>, job_id: u64, row: u32) -> BytesN<32> {
    tagged(
        env,
        ROW_KEY,
        &[
            &master_key.to_array(),
            &job_id.to_be_bytes(),
            &row.to_be_bytes(),
        ],
    )
}

/// Checks that `leaf` sits at position `row` of the tree. The path is taken
/// from the row number, so a worker can't commit two versions of a row and
/// pick one after the draw.
pub fn verify(
    env: &Env,
    root: &BytesN<32>,
    rows: u32,
    row: u32,
    leaf: BytesN<32>,
    proof: &Proof,
) -> bool {
    let depth = rows.next_power_of_two().trailing_zeros();
    if row >= rows || proof.len() != depth {
        return false;
    }
    let mut hash = leaf;
    for (level, sibling) in proof.iter().enumerate() {
        let (left, right) = if (row >> level) & 1 == 0 {
            (&hash, &sibling)
        } else {
            (&sibling, &hash)
        };
        hash = tagged(env, NODE, &[&left.to_array(), &right.to_array()]);
    }
    hash == *root
}

/// Draws `count` different rows out of `rows`, ascending.
///
/// Floyd's algorithm: exactly `count` random numbers, each set of rows equally
/// likely. Reducing 128 random bits modulo at most 1024 leaves a bias below
/// 2^-117.
pub fn draw(
    env: &Env,
    buyer_secret: &BytesN<32>,
    worker_secret: &BytesN<32>,
    root: &BytesN<32>,
    job_id: u64,
    rows: u32,
    count: u32,
) -> Vec<u32> {
    let seed = tagged(
        env,
        SEED,
        &[
            &buyer_secret.to_array(),
            &worker_secret.to_array(),
            &root.to_array(),
            &job_id.to_be_bytes(),
        ],
    )
    .to_array();
    let mut drawn = Vec::new(env);
    for j in rows - count..rows {
        let hash = tagged(env, RANDOM, &[&seed, &j.to_be_bytes()]).to_array();
        let mut wide = [0u8; 16];
        wide.copy_from_slice(&hash[..16]);
        let pick = (u128::from_be_bytes(wide) % (j as u128 + 1)) as u32;
        // `j` is larger than everything drawn so far, so it is always free.
        match drawn.binary_search(pick) {
            Ok(_) => drawn.push_back(j),
            Err(position) => drawn.insert(position, pick),
        }
    }
    drawn
}
