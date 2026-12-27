use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::Path,
    thread,
};

pub const ROOT: &str = "/recording";
pub const PROJECT: &str = "/recording/project";

#[derive(Clone)]
pub struct Conversation {
    pub opening: &'static str,
    pub replies: Vec<Reply>,
}

#[derive(Clone)]
pub enum Reply {
    Text(&'static str),
    TextThenSilence(&'static str),
    Tool {
        id: &'static str,
        name: &'static str,
        input: Value,
    },
}

pub fn serve(conversations: &[Conversation], project: &Path) -> io::Result<SocketAddr> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = listener.local_addr()?;
    let conversations = conversations.to_vec();
    let project = project.display().to_string();
    thread::Builder::new()
        .name("scripted-api".into())
        .spawn(move || {
            for connection in listener.incoming().flatten() {
                let conversations = conversations.clone();
                let project = project.clone();
                thread::Builder::new()
                    .name("scripted-api-answer".into())
                    .spawn(move || answer(connection, &conversations, &project))
                    .expect("the thread starts");
            }
        })?;
    Ok(address)
}

fn answer(
    mut connection: TcpStream,
    conversations: &[Conversation],
    project: &str,
) -> io::Result<()> {
    let request = read_request(&connection)?;
    let Some(messages) = request["messages"].as_array() else {
        return write!(
            connection,
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
        );
    };
    let already_given = messages
        .iter()
        .filter(|message| message["role"] == "assistant")
        .count();
    let reply = next_reply(messages, already_given, conversations);
    write!(
        connection,
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n"
    )?;
    for event in events(&format!("msg_{already_given}"), &reply) {
        let kind = event["type"].as_str().expect("every event has a type");
        let event = event.to_string().replace(PROJECT, project);
        write!(connection, "event: {kind}\ndata: {event}\n\n")?;
    }
    if matches!(reply, Reply::TextThenSilence(_)) {
        connection.read_to_end(&mut Vec::new())?;
    }
    Ok(())
}

fn read_request(connection: &TcpStream) -> io::Result<Value> {
    let mut reader = BufReader::new(connection);
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        match header.trim_end().split_once(": ") {
            Some((name, value)) if name.eq_ignore_ascii_case("content-length") => {
                length = value.parse().map_err(io::Error::other)?;
            }
            Some(_) => {}
            None if header.trim_end().is_empty() => break,
            None => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body).unwrap_or_default())
}

fn next_reply(messages: &[Value], already_given: usize, conversations: &[Conversation]) -> Reply {
    let opening = messages.first().map(Value::to_string).unwrap_or_default();
    conversations
        .iter()
        .find(|conversation| opening.contains(conversation.opening))
        .and_then(|conversation| conversation.replies.get(already_given))
        .cloned()
        .unwrap_or(Reply::Text("The script has no reply for this."))
}

fn events(id: &str, reply: &Reply) -> Vec<Value> {
    let (block, deltas, stop_reason) = match reply {
        Reply::Text(text) => (
            json!({"type": "text", "text": ""}),
            text.split_inclusive(' ').map(text_delta).collect(),
            "end_turn",
        ),
        Reply::TextThenSilence(text) => (
            json!({"type": "text", "text": ""}),
            vec![text_delta(text)],
            "end_turn",
        ),
        Reply::Tool { id, name, input } => (
            json!({"type": "tool_use", "id": id, "name": name, "input": {}}),
            vec![json!({"type": "input_json_delta", "partial_json": input.to_string()})],
            "tool_use",
        ),
    };
    let mut events = vec![
        json!({"type": "message_start", "message": {
            "id": id, "type": "message", "role": "assistant", "model": "scripted",
            "content": [], "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": block}),
    ];
    events.extend(
        deltas
            .into_iter()
            .map(|delta| json!({"type": "content_block_delta", "index": 0, "delta": delta})),
    );
    if !matches!(reply, Reply::TextThenSilence(_)) {
        events.extend([
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta",
                "delta": {"stop_reason": stop_reason, "stop_sequence": null},
                "usage": {"output_tokens": 1}}),
            json!({"type": "message_stop"}),
        ]);
    }
    events
}

fn text_delta(text: &str) -> Value {
    json!({"type": "text_delta", "text": text})
}
