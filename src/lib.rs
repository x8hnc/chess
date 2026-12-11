#![allow(rust_analyzer::inactive_code)]
pub mod board;
pub mod game;
pub mod options;

#[cfg(not(target_arch = "wasm32"))]
pub mod tui;
#[cfg(not(target_arch = "wasm32"))]
pub mod web;
