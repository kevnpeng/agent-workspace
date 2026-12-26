use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, IgnoredAny},
};
use serde_json::Value;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    System(System),
    Assistant(Assistant),
    User(User),
    StreamEvent(Partial),
    Result(TurnResult),
    ConversationReset,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
pub enum System {
    Init,
    Informational {
        content: String,
        #[serde(default)]
        prevent_continuation: bool,
    },
    TaskNotification(BackgroundEnd),
    CompactBoundary,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct BackgroundEnd {
    pub tool_use_id: Option<String>,
    pub status: BackgroundStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundStatus {
    Completed,
    Failed,
    #[serde(other)]
    Stopped,
}

#[derive(Deserialize)]
pub struct Partial {
    pub event: PartialEvent,
    pub parent_tool_use_id: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PartialEvent {
    ContentBlockDelta {
        delta: Delta,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Delta {
    TextDelta {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct User {
    pub message: Results,
    pub parent_tool_use_id: Option<IgnoredAny>,
    #[serde(default)]
    pub tool_use_result: Value,
}

#[derive(Deserialize)]
pub struct Results {
    pub content: ResultContent,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum ResultContent {
    Blocks(Vec<ResultBlock>),
    Text(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResultBlock {
    ToolResult {
        tool_use_id: String,
        #[serde(default)]
        is_error: Option<bool>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct Assistant {
    pub message: AssistantContent,
    pub error: Option<IgnoredAny>,
    pub parent_tool_use_id: Option<IgnoredAny>,
}

#[derive(Deserialize)]
pub struct AssistantContent {
    pub content: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Text {
        text: String,
    },
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct TurnResult {
    pub is_error: bool,
    #[serde(default, deserialize_with = "if_readable")]
    pub result: Option<String>,
    #[serde(default, deserialize_with = "if_readable")]
    pub errors: Vec<String>,
    #[serde(default, deserialize_with = "if_readable")]
    pub api_error: Option<String>,
    #[serde(default, deserialize_with = "if_readable")]
    pub terminal_reason: Option<EndOfTurn>,
    #[serde(default, deserialize_with = "if_readable")]
    pub origin: Option<Origin>,
    pub user_message_uuid: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndOfTurn {
    HookStopped,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Origin {
    Human,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct Unreadable {
    pub r#type: UnreadableType,
    pub parent_tool_use_id: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnreadableType {
    Assistant,
    Result,
    #[serde(other)]
    Other,
}

fn if_readable<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(
    detail: D,
) -> Result<T, D::Error> {
    Ok(T::deserialize(Value::deserialize(detail)?).unwrap_or_default())
}
