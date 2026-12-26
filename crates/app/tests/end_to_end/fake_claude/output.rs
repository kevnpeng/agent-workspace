pub fn announce_turn(session: &str) {
    println!(r#"{{"type":"system","subtype":"init","session_id":"{session}"}}"#);
}

pub fn announce_background_tasks(tasks: &str) {
    println!(r#"{{"type":"system","subtype":"background_tasks_changed","tasks":{tasks}}}"#);
}

pub fn ask(step: &str, name: &str, input: &str, more: &str) {
    println!(
        r#"{{"type":"control_request","request_id":"ask-{step}","request":{{"subtype":"can_use_tool","tool_name":"{name}","input":{input},"tool_use_id":"{step}",{more}}}}}"#
    );
}

pub fn finish(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"success","is_error":false,"user_message_uuid":"{id}"}}"#
    );
}

pub fn fail(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"success","is_error":true,"result":"The model is busy.","user_message_uuid":"{id}"}}"#
    );
}

pub fn refuse(problem: &str) {
    println!(
        r#"{{"type":"result","subtype":"error_during_execution","is_error":true,"startup_failure_reason":"resume_target_not_found","errors":["{problem}"]}}"#
    );
}

pub fn stop(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"aborted_tools","errors":["[ede_diagnostic]"],"user_message_uuid":"{id}"}}"#
    );
}

pub fn write(text: &str) {
    println!(
        r#"{{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"{text}"}}}},"parent_tool_use_id":null}}"#
    );
}

pub fn reply(text: &str) {
    println!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{text}"}}]}},"parent_tool_use_id":null}}"#
    );
}

pub fn tool(id: &str, name: &str, input: &str) -> String {
    format!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}]}},"parent_tool_use_id":null}}"#
    )
}

pub fn tool_result(id: &str, details: &str) -> String {
    format!(
        r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}"}}]}},"parent_tool_use_id":null,"tool_use_result":{details}}}"#
    )
}

pub fn failed_result(id: &str, why: &str) -> String {
    format!(
        r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","is_error":true}}]}},"parent_tool_use_id":null,"tool_result_meta":[{{"id":"{id}",{why}}}]}}"#
    )
}
