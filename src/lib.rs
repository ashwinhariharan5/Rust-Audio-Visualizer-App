#![warn(clippy::all, rust_2018_idioms)]

pub const BUFFER_SIZE: usize = 4096;

pub mod app;
pub mod audio;
pub mod file_manager;
pub mod playback;
pub mod editor;

pub use app::AudioApp;