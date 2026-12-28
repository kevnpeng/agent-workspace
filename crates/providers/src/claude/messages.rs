use serde::{
    Deserialize, Deserializer, Serialize,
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
    ControlRequest(Question),
    ControlCancelRequest {
        request_id: String,
    },
    ConversationReset,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
pub enum System {
    Init {
        #[serde(default, deserialize_with = "if_readable")]
        session_id: Option<String>,
    },
    BackgroundTasksChanged {
        tasks: Vec<IgnoredAny>,
    },
    Informational {
        content: String,
        #[serde(default)]
        prevent_continuation: bool,
        #[serde(default, deserialize_with = "if_readable")]
        prompt_submit_outcome: Option<EndOfPrompt>,
    },
    TaskNotification(BackgroundEnd),
    CompactBoundary,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct BackgroundEnd {
    pub tool_use_id: Option<String>,
    #[serde(default, deserialize_with = "if_readable")]
    pub status: BackgroundStatus,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundStatus {
    Completed,
    Failed,
    Stopped,
    #[default]
    #[serde(other)]
    Other,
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
    #[serde(default, deserialize_with = "if_readable")]
    pub tool_result_meta: Vec<ResultMeta>,
}

#[derive(Deserialize)]
pub struct ResultMeta {
    pub id: String,
    pub permission_decision: Option<Decision>,
    pub non_execution_kind: Option<NotRun>,
}

#[derive(Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Decision {
    Reject,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotRun {
    UserRejected,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct Question {
    pub request_id: String,
    pub request: Request,
}

#[derive(Deserialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
pub enum Request {
    CanUseTool(ToolRequest),
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub struct ToolRequest {
    pub tool_name: String,
    pub input: Value,
    pub tool_use_id: String,
    pub agent_id: Option<IgnoredAny>,
    #[serde(default, deserialize_with = "if_readable")]
    pub decision_reason: Option<String>,
    #[serde(default, deserialize_with = "if_readable")]
    pub decision_reason_type: Option<ReasonType>,
    #[serde(default, deserialize_with = "if_readable")]
    pub permission_suggestions: Vec<Permission>,
    #[serde(default)]
    pub suppress_always_allow_rule: bool,
}

#[derive(Deserialize)]
pub struct EndOfPrompt {
    pub kind: PromptEndedBy,
    pub reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptEndedBy {
    BlockedByHook,
    StoppedByHook,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub enum ReasonType {
    #[serde(rename = "other")]
    Generic,
    #[serde(rename = "sandboxOverride")]
    LeavesTheSandbox,
    #[serde(other)]
    Specific,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Permission {
    AddRules {
        rules: Vec<Rule>,
        behavior: Behavior,
        destination: Destination,
    },
    SetMode {
        mode: Mode,
        destination: Destination,
    },
    AddDirectories {
        directories: Vec<String>,
        destination: Destination,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub tool_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_content: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Behavior {
    Allow,
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    AcceptEdits,
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    Session,
    #[serde(other)]
    Other,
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
        is_error: Option<IsError>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum IsError {
    Known(bool),
    Unreadable(IgnoredAny),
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
    pub startup_failure_reason: Option<StartupFailure>,
    #[serde(default, deserialize_with = "if_readable")]
    pub origin: Option<Origin>,
    pub user_message_uuid: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupFailure {
    ResumeTargetNotFound,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndOfTurn {
    AbortedStreaming,
    AbortedTools,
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
    #[serde(default, deserialize_with = "if_readable")]
    pub request_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnreadableType {
    Assistant,
    ControlRequest,
    Result,
    #[serde(other)]
    Other,
}

fn if_readable<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(
    detail: D,
) -> Result<T, D::Error> {
    Ok(T::deserialize(Value::deserialize(detail)?).unwrap_or_default())
}
