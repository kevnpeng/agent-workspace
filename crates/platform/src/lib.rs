pub mod folder;
mod process;

pub use process::{ask_to_end, is_running, started_at, terminate, wait_for_end};
