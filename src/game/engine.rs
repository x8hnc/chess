use std::{
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};

use crate::{
    board::movement::Move,
    game::{
        chess::Chess,
        position::Position,
        transposition_table::{Bound, TTEntry, TranspositionTable},
    },
};

pub fn search(size: usize, position: Position, depth: usize, tt: Arc<TranspositionTable>) -> Move {
    let mut best_move = None;
    for current_depth in 1..=depth {
        best_move = Some(
            search_at_depth(size, position.clone(), current_depth, tt.clone())
        );
    }

    best_move.unwrap()
}

pub fn search_at_depth(
    size: usize,
    position: Position,
    current_depth: usize,
    tt: Arc<TranspositionTable>,
) -> Move {
    let (sender, receiver) = mpsc::channel();
    let receiver = Arc::new(Mutex::new(receiver));

    let mut threads = Vec::with_capacity(size);

    let moves = position.find_legal_moves();

    for &movement in &moves {
        sender.send(movement).unwrap();
    }

    for _ in 0..size {
        threads.push(worker(
            Arc::clone(&receiver),
            position.clone(),
            moves[0],
            i32::MIN,
            current_depth,
            tt.clone(),
        ));
    }

    drop(sender);

    let mut best_move = moves[0];
    let mut best_eval = i32::MIN;
    for thread in threads {
        let (m, eval) = thread.join().unwrap();
        if eval > best_eval {
            best_eval = eval;
            best_move = m;
        }
    }

    best_move
}

fn worker(
    receiver: Arc<Mutex<mpsc::Receiver<Move>>>,
    mut position: Position,
    mut best_move: Move,
    mut best_eval: i32,
    current_depth: usize,
    tt: Arc<TranspositionTable>,
) -> JoinHandle<(Move, i32)> {
    thread::spawn(move || {
        loop {
            let message = receiver.lock().unwrap().recv();
            match message {
                Ok(movement) => {
                    position.save();
                    position.make_move(movement, true);

                    let eval =
                        -negamax(&mut position, current_depth - 1, i32::MIN + 1, i32::MAX, tt.clone());

                    position.undo();

                    if eval > best_eval {
                        best_eval = eval;
                        best_move = movement;
                    }
                }
                Err(_) => {
                    break;
                }
            }
        }

        (best_move, best_eval)
    })
}

fn negamax(
    position: &mut Position,
    current_depth: usize,
    mut alpha: i32,
    mut beta: i32,
    tt: Arc<TranspositionTable>,
) -> i32 {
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

        let score = -negamax(position, current_depth - 1, -beta, -alpha, tt.clone());

        position.undo();

        if score == Chess::CHECKMATE_SCORE {
            return score;
        }

        if best <= score {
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
