#[cfg(not(target_arch = "wasm32"))]
use std::{sync::{
    Arc, Mutex, atomic::{AtomicI32, AtomicU64, Ordering}, mpsc,
}, thread::{self, JoinHandle}};

#[cfg(target_arch = "wasm32")]
use std::sync::Arc;

use crate::{
    board::movement::Move,
    game::{
        chess::Chess,
        position::Position,
        transposition_table::{Bound, TTEntry, TranspositionTable},
    },
};

#[cfg(not(target_arch = "wasm32"))]
struct Shared {
    tt: Arc<TranspositionTable>,
    best: Arc<Mutex<(i32, Move)>>,
    alpha: Arc<AtomicI32>,
    nodes: Arc<AtomicU64>,
}

pub fn search(
    size: usize,
    position: Position,
    depth: usize,
    tt: Arc<TranspositionTable>,
) -> (Move, u64) {
    #[cfg(target_arch = "wasm32")]
    let _ = size;

    let mut best_move = None;

    #[cfg(not(target_arch = "wasm32"))]
    let nodes = Arc::new(AtomicU64::new(0));

    #[cfg(target_arch = "wasm32")]
    let nodes = 0;

    for current_depth in 1..=depth {
        #[cfg(not(target_arch = "wasm32"))]
        let best_move_iter = Some(search_at_depth_parallel(
            size,
            position.clone(),
            current_depth,
            tt.clone(),
            best_move,
            nodes.clone(),
        ));

        #[cfg(target_arch = "wasm32")]
        let best_move_iter = Some(search_at_depth_iterative(
            position.clone(),
            current_depth,
            tt.clone(),
            best_move,
        ));

        best_move = best_move_iter;
    }

    #[cfg(not(target_arch = "wasm32"))]
    let result = (best_move.unwrap(), nodes.load(Ordering::Relaxed));

    #[cfg(target_arch = "wasm32")]
    let result = (best_move.unwrap(), nodes);

    result
}

#[cfg(target_arch = "wasm32")]
fn search_at_depth_iterative(
    mut position: Position,
    current_depth: usize,
    tt: Arc<TranspositionTable>,
    best_move: Option<Move>,
) -> Move {
    let mut moves = position.find_legal_moves();

    // iterative deepening found a best move in the last iteration
    // put it first to take advantage of alpha beta pruning
    if let Some(pv) = best_move {
        if let Some(i) = moves.iter().position(|&m| m == pv) {
            moves.remove(i);
            moves.insert(0, pv);
        }
    }

    let mut best = moves[0];
    let mut best_score = i32::MIN + 1;

    for movement in moves {
        position.save();
        position.make_move(movement, true);
        let eval = -negamax(
            &mut position,
            current_depth - 1,
            -best_score,
            i32::MAX,
            tt.clone(),
        );

        position.undo();
        if eval >= Chess::CHECKMATE_SCORE {
            return movement;
        }

        if best_score < eval {
            best_score = eval;
            best = movement;
        }
    }

    best
}

#[cfg(not(target_arch = "wasm32"))]
fn search_at_depth_parallel(
    size: usize,
    position: Position,
    current_depth: usize,
    tt: Arc<TranspositionTable>,
    best_move: Option<Move>,
    nodes: Arc<AtomicU64>,
) -> Move {
    let (sender, receiver) = mpsc::channel();
    let receiver = Arc::new(Mutex::new(receiver));
    let best_alpha = Arc::new(AtomicI32::new(i32::MIN + 1));
    let mut threads = Vec::with_capacity(size);

    let mut moves = position.find_legal_moves();

    // iterative deepening found a best move in the last iteration
    // put it first to take advantage of alpha beta pruning
    if let Some(pv) = best_move {
        if let Some(i) = moves.iter().position(|&m| m == pv) {
            moves.remove(i);
            moves.insert(0, pv);
        }
    }

    let best = Arc::new(Mutex::new((i32::MIN, moves[0])));

    for _ in 0..size {
        let shared = Shared {
            tt: tt.clone(),
            best: best.clone(),
            alpha: best_alpha.clone(),
            nodes: nodes.clone(),
        };

        threads.push(worker(
            Arc::clone(&receiver),
            position.clone(),
            current_depth,
            shared,
        ));
    }

    // search the previously found best move on a single thread
    // to get a good initial value for alpha
    let first = moves[0];
    let mut pos = position.clone();
    pos.save();
    pos.make_move(first, true);
    let eval = -negamax(
        &mut pos,
        current_depth - 1,
        i32::MIN + 1,
        i32::MAX,
        tt.clone(),
        nodes.clone(),
    );
    pos.undo();
    best_alpha.store(eval, Ordering::Relaxed);

    for &movement in &moves[1..] {
        sender.send(movement).unwrap();
    }

    drop(sender);

    for thread in threads {
        thread.join().unwrap();
    }

    best.lock().unwrap().1
}

#[cfg(not(target_arch = "wasm32"))]
fn worker(
    receiver: Arc<Mutex<mpsc::Receiver<Move>>>,
    mut position: Position,
    current_depth: usize,
    shared: Shared,
) -> JoinHandle<()> {
    thread::spawn(move || {
        loop {
            let message = receiver.lock().unwrap().recv();
            match message {
                Ok(movement) => {
                    let alpha = shared.alpha.load(Ordering::Relaxed);
                    position.save();
                    position.make_move(movement, true);
                    let eval = -negamax(
                        &mut position,
                        current_depth - 1,
                        i32::MIN + 1,
                        -alpha,
                        shared.tt.clone(),
                        shared.nodes.clone(),
                    );

                    position.undo();

                    if eval > alpha {
                        let mut best = shared.best.lock().unwrap();
                        if eval > best.0 {
                            shared.alpha.fetch_max(eval, Ordering::Relaxed);
                            *best = (eval, movement);
                        }
                    }
                }
                Err(_) => {
                    break;
                }
            }
        }
    })
}

fn negamax(
    position: &mut Position,
    current_depth: usize,
    mut alpha: i32,
    mut beta: i32,
    tt: Arc<TranspositionTable>,
    #[cfg(not(target_arch = "wasm32"))] nodes: Arc<AtomicU64>,
) -> i32 {
    #[cfg(not(target_arch = "wasm32"))]
    nodes.fetch_add(1, Ordering::Relaxed);

    if current_depth == 0 {
        return position.evaluate();
    }

    let alpha_orig = alpha;
    let beta_orig = beta;
    let mut best = i32::MIN;
    let position_hash = position.hash();
    let mut best_move = None;

    if let Some(entry) = tt.get(position_hash) {
        best_move = entry.best_move();
        if entry.score() >= Chess::CHECKMATE_SCORE {
            return entry.score();
        }

        if entry.depth() as usize >= current_depth {
            match entry.bound() {
                Bound::Exact => {
                    return entry.score();
                }

                Bound::Lower => {
                    alpha = alpha.max(entry.score());

                    if alpha >= beta {
                        return entry.score();
                    }
                }

                Bound::Upper => {
                    beta = beta.min(entry.score());

                    if alpha >= beta {
                        return entry.score();
                    }
                }
            }

            if alpha >= beta {
                return entry.score();
            }
        }
    }

    let mut legal_moves = position.find_legal_moves();
    if legal_moves.len() == 0 {
        if position.board().is_in_check() {
            let mut score = -Chess::CHECKMATE_SCORE;
            score -= current_depth as i32 * Chess::EXTRA_TURN_SCORE;
            return score;
        } else {
            return 0;
        }
    }

    if let Some(movement) = best_move {
        if let Some(index) = legal_moves.iter().position(|&m| m == movement) {
            legal_moves.swap(0, index);
        }
    }

    let mut best_move = legal_moves[0];

    for m in legal_moves.into_iter() {
        position.save();
        position.make_move(m, true);

        let score = -negamax(
            position,
            current_depth - 1,
            -beta,
            -alpha,
            tt.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            nodes.clone(),
        );

        position.undo();

        if score >= Chess::CHECKMATE_SCORE {
            return score;
        }

        if best < score {
            best = score;
            best_move = m;
        }

        alpha = alpha.max(score);

        if alpha >= beta {
            break;
        }
    }

    let bound = if best <= alpha_orig {
        Bound::Upper
    } else if best >= beta_orig {
        Bound::Lower
    } else {
        Bound::Exact
    };

    tt.insert(TTEntry::new(
        position_hash,
        current_depth as u8,
        best,
        bound,
        Some(best_move),
    ));
    best
}
