pub mod folder;
mod process;

pub use process::{
    ask_to_end, block_no_signals, is_running, started_at, terminate, terminate_group, wait_for_end,
};
