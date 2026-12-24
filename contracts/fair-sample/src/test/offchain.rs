//! The worker's side, written without the contract's own hashing code so that
//! the two are checked against each other.
use std::{collections::BTreeSet, string::String, vec, vec::Vec};

use chacha20poly1305::{aead::Aead, ChaCha20Poly1305, KeyInit, Nonce};
use sha2::{Digest, Sha256};
use soroban_sdk::{BytesN, Env};

use crate::{Opening, Proof};

pub type Hash = [u8; 32];

/// Every row is padded to this length, so its size says nothing about it.
pub const ROW_LENGTH: usize = 64;

pub fn sha(parts: &[&[u8]]) -> Hash {
    let mut hasher = Sha256::new();
    parts.iter().for_each(|part| hasher.update(part));
    hasher.finalize().into()
}

pub fn row_key(master: &Hash, job_id: u64, row: u32) -> Hash {
    sha(&[&[2], master, &job_id.to_be_bytes(), &row.to_be_bytes()])
}

/// Each key encrypts exactly one row, so a fixed nonce is safe here.
pub fn encrypt(key: &Hash, text: &str) -> Vec<u8> {
    let mut row = [b' '; ROW_LENGTH];
    row[..text.len()].copy_from_slice(text.as_bytes());
    ChaCha20Poly1305::new(key.into())
        .encrypt(&Nonce::default(), row.as_slice())
        .unwrap()
}

pub fn decrypt(key: &Hash, ciphertext: &[u8]) -> Option<String> {
    let row = ChaCha20Poly1305::new(key.into())
        .decrypt(&Nonce::default(), ciphertext)
        .ok()?;
    Some(String::from_utf8(row).unwrap().trim_end().into())
}

pub fn label(row: u32) -> String {
    std::format!(
        "row {row}: {}",
        if row.is_multiple_of(3) { "cat" } else { "dog" }
    )
}

/// A finished batch: what the worker holds, plus the file the buyer receives
/// (`ciphertexts` and `key_hashes`).
pub struct Batch {
    pub job_id: u64,
    pub master: Hash,
    pub keys: Vec<Hash>,
    pub ciphertexts: Vec<Vec<u8>>,
    pub key_hashes: Vec<Hash>,
    /// `levels[0]` holds the padded leaves, the last level the root.
    pub levels: Vec<Vec<Hash>>,
}

impl Batch {
    pub fn honest(job_id: u64, rows: u32) -> Self {
        Self::with_wrong_keys(job_id, rows, &[])
    }

    /// The rows in `wrong` are encrypted with a key that the master key does
    /// not give.
    pub fn with_wrong_keys(job_id: u64, rows: u32, wrong: &[u32]) -> Self {
        let master = [7; 32];
        let keys = (0..rows)
            .map(|row| match wrong.contains(&row) {
                true => sha(&[b"not from the master key", &row.to_be_bytes()]),
                false => row_key(&master, job_id, row),
            })
            .collect();
        Self::from_keys(job_id, master, keys)
    }

    fn from_keys(job_id: u64, master: Hash, keys: Vec<Hash>) -> Self {
        let ciphertexts: Vec<_> = (0u32..)
            .zip(&keys)
            .map(|(row, key)| encrypt(key, &label(row)))
            .collect();
        let key_hashes: Vec<_> = keys.iter().map(|key| sha(&[key])).collect();
        let leaves = (0u32..)
            .zip(ciphertexts.iter().zip(&key_hashes))
            .map(|(row, (text, key_hash))| leaf(row, &sha(&[text]), key_hash))
            .collect();
        Self {
            job_id,
            master,
            keys,
            ciphertexts,
            key_hashes,
            levels: tree(leaves),
        }
    }

    pub fn root(&self, env: &Env) -> BytesN<32> {
        BytesN::from_array(env, &self.levels.last().unwrap()[0])
    }

    pub fn proof(&self, env: &Env, row: u32) -> Proof {
        let mut proof = Proof::new(env);
        for (level, hashes) in self.levels[..self.levels.len() - 1].iter().enumerate() {
            let sibling = hashes[(row as usize >> level) ^ 1];
            proof.push_back(BytesN::from_array(env, &sibling));
        }
        proof
    }

    pub fn ciphertext_hash(&self, env: &Env, row: u32) -> BytesN<32> {
        BytesN::from_array(env, &sha(&[&self.ciphertexts[row as usize]]))
    }

    pub fn key_hash(&self, env: &Env, row: u32) -> BytesN<32> {
        BytesN::from_array(env, &self.key_hashes[row as usize])
    }

    pub fn opening(&self, env: &Env, row: u32) -> Opening {
        Opening {
            ciphertext_hash: self.ciphertext_hash(env, row),
            row_key: BytesN::from_array(env, &self.keys[row as usize]),
            proof: self.proof(env, row),
        }
    }

    pub fn openings(&self, env: &Env, sample: &soroban_sdk::Vec<u32>) -> soroban_sdk::Vec<Opening> {
        let mut openings = soroban_sdk::Vec::new(env);
        sample
            .iter()
            .for_each(|row| openings.push_back(self.opening(env, row)));
        openings
    }
}

pub fn leaf(row: u32, ciphertext_hash: &Hash, key_hash: &Hash) -> Hash {
    sha(&[&[0], &row.to_be_bytes(), ciphertext_hash, key_hash])
}

pub fn tree(mut leaves: Vec<Hash>) -> Vec<Vec<Hash>> {
    leaves.resize(leaves.len().next_power_of_two(), [0; 32]);
    let mut levels = vec![leaves];
    while levels.last().unwrap().len() > 1 {
        let next = levels
            .last()
            .unwrap()
            .chunks(2)
            .map(|pair| sha(&[&[1], &pair[0], &pair[1]]))
            .collect();
        levels.push(next);
    }
    levels
}

/// The contract's draw, as a web page would do it.
pub fn draw(
    buyer_secret: &Hash,
    worker_secret: &Hash,
    root: &Hash,
    job: u64,
    rows: u32,
    count: u32,
) -> Vec<u32> {
    let seed = sha(&[&[3], buyer_secret, worker_secret, root, &job.to_be_bytes()]);
    let mut drawn = BTreeSet::new();
    for j in rows - count..rows {
        let hash = sha(&[&[4], &seed, &j.to_be_bytes()]);
        let wide = u128::from_be_bytes(hash[..16].try_into().unwrap());
        if !drawn.insert((wide % (j as u128 + 1)) as u32) {
            drawn.insert(j);
        }
    }
    drawn.into_iter().collect()
}
