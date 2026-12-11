use std::{
    sync::Arc,
};

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::time::Duration;

use crate::{
    board::{
        Board,
        movement::{Move, MoveResult},
        piece::Color,
    },
    game::{engine, position::Position, transposition_table::TranspositionTable, zobrist::Zobrist},
};

const ZOBRIST: Zobrist = Zobrist::new();

pub struct Chess {
    position: Position,
    threads: usize,
    depth: usize,
    tt: Arc<TranspositionTable>,
}

impl Chess {
    pub const TT_CAPACITY: usize = 24;
    pub const CHECKMATE_SCORE: i32 = 10000;
    pub const EXTRA_TURN_SCORE: i32 = 10;

    pub fn new(depth: usize, threads: usize) -> Self {
        Self {
            position: Position::new(&ZOBRIST),
            threads,
            depth,
            tt: Arc::new(TranspositionTable::new(Self::TT_CAPACITY)),
        }
    }

    pub fn reset(&mut self) {
        self.position = Position::new(&ZOBRIST);
    }

    pub fn turn(&self) -> Color {
        self.position.turn()
    }

    pub fn search(&mut self) -> (Move, Duration, u64) {
        #[cfg(not(target_arch = "wasm32"))]
        let now = Instant::now();
        let (best_move, nodes) = engine::search(
            self.threads,
            self.position.clone(),
            self.depth,
            self.tt.clone(),
        );

        #[cfg(not(target_arch = "wasm32"))]
        let elapsed = now.elapsed();

        #[cfg(target_arch = "wasm32")]
        let elapsed = Duration::from_secs(0);

        (best_move, elapsed, nodes)
    }

    pub fn make_move(&mut self, movement: Move) -> MoveResult {
        let result = self.position.make_move(movement, false);
        if result == MoveResult::Illegal {
            return result;
        }

        if self.position.is_checkmate() {
            MoveResult::CheckMate
        } else if self.position.is_draw() {
            MoveResult::Draw
        } else {
            result
        }
    }

    pub fn board(&self) -> &Board {
        self.position.board()
    }
}
