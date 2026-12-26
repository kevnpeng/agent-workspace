mod message_id;
mod process;
mod stream_json;

pub use process::run;

pub const EXECUTABLE: &str = "claude";
pub const NAME: &str = "Claude";
