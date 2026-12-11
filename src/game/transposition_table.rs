#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;

use crate::board::movement::Move;

pub struct TranspositionTable {
    #[cfg(not(target_arch = "wasm32"))]
    entries: Vec<Mutex<TTEntry>>,
    #[cfg(target_arch = "wasm32")]
    entries: Vec<RefCell<TTEntry>>,
}

#[derive(Copy, Clone, Default)]
pub enum Bound {
    #[default]
    Exact,
    Lower,
    Upper,
}

#[derive(Default)]
pub struct TTEntry {
    hash: u64,
    score: i32,
    depth: u8,
    bound: Bound,
    best_move: Option<Move>,
}

pub struct TTData {
    score: i32,
    depth: u8,
    bound: Bound,
    best_move: Option<Move>,
}

impl TTData {
    pub fn depth(&self) -> u8 {
        self.depth
    }

    pub fn score(&self) -> i32 {
        self.score
    }

    pub fn bound(&self) -> Bound {
        self.bound
    }

    pub fn best_move(&self) -> Option<Move> {
        self.best_move
    }
}

impl TTEntry {
    pub fn new(hash: u64, depth: u8, score: i32, bound: Bound, best_move: Option<Move>) -> Self {
        Self {
            hash,
            depth,
            score,
            bound,
            best_move,
        }
    }

    pub fn to_data(&self) -> TTData {
        TTData {
            score: self.score,
            depth: self.depth,
            bound: self.bound,
            best_move: self.best_move,
        }
    }
}

impl TranspositionTable {
    pub fn new(size: usize) -> Self {
        let count = 1 << size;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            #[cfg(not(target_arch = "wasm32"))]
            entries.push(Mutex::new(TTEntry::default()));

            #[cfg(target_arch = "wasm32")]
            entries.push(RefCell::new(TTEntry::default()));
        }

        Self { entries }
    }

    fn hash_to_index(&self, hash: u64) -> usize {
        let len = self.entries.len();
        (hash & (len - 1) as u64) as usize
    }

    pub fn insert(&self, entry: TTEntry) {
        #[cfg(not(target_arch = "wasm32"))]
        let mut existing = self.entries[self.hash_to_index(entry.hash)].lock().unwrap();

        #[cfg(target_arch = "wasm32")]
        let mut existing = self.entries[self.hash_to_index(entry.hash)].borrow_mut();

        existing.hash = entry.hash;
        existing.score = entry.score;
        existing.depth = entry.depth;
        existing.bound = entry.bound;
        existing.best_move = entry.best_move;
    }

    pub fn get(&self, hash: u64) -> Option<TTData> {
        #[cfg(not(target_arch = "wasm32"))]
        let existing = self.entries[self.hash_to_index(hash)].lock().unwrap();

        #[cfg(target_arch = "wasm32")]
        let existing = self.entries[self.hash_to_index(hash)].borrow();

        if existing.hash != hash {
            return None;
        }

        Some(existing.to_data())
    }
}
