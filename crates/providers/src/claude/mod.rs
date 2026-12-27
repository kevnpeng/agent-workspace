mod approvals;
mod arguments;
mod message_id;
mod messages;
mod outgoing;
mod process;
mod stream_json;
mod tools;

pub use process::run;

pub const EXECUTABLE: &str = "claude";
pub const NAME: &str = "Claude";
