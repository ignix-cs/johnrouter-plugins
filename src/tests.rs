use super::*;
use axum::body::to_bytes;

fn hook(body: Value) -> Hook {
    Hook {
        method: "POST".into(),
        path: "/v1/responses".into(),
        client_key: "shared".into(),
        config: Config {
            client_keys: vec!["shared".into()],
        },
        body: Some(body),
    }
}

async fn apply(request: Hook) -> Value {
    let response = before_request(Json(request)).await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .expect("bounded hook reply");
    serde_json::from_slice(&bytes).expect("JSON reply")
}

#[tokio::test]
async fn recovery_preserves_order_tool_pairs_and_model_parameters() {
    let body = json!({
        "model":"other-model", "stream":true, "store":false,
        "instructions":"Solve the task", "reasoning":{"effort":"high"},
        "include":["reasoning.encrypted_content"], "tools":[{"type":"web_search"}],
        "input":[
            {"role":"user","content":"Inspect this"},
            {"type":"reasoning","id":"rs_a","encrypted_content":"secret-1","summary":[
                {"type":"summary_text","text":"Check the file"}
            ]},
            {"type":"function_call","id":"fc_a","call_id":"call_a","name":"read","arguments":"{}"},
            {"type":"function_call_output","call_id":"call_a","output":"file content"},
            {"type":"reasoning","encrypted_content":"secret-2","summary":[]},
            {"type":"custom_tool_call","id":"ct_a","call_id":"call_b","name":"patch","input":"x"},
            {"type":"custom_tool_call_output","call_id":"call_b","output":"done"},
            {"type":"message","role":"assistant","phase":"final_answer","id":"msg_a",
             "content":[{"type":"output_text","text":"Fixed","annotations":[]}]},
            {"role":"user","content":[{"type":"input_image","image_url":"data:image/png;base64,AA=="}]}
        ]
    });
    let mut expected = body.clone();
    expected["input"][1] =
        json!({"role":"assistant","content":"Prior reasoning summary: Check the file"});
    let items = expected["input"].as_array_mut().expect("input");
    for index in [2, 5, 7] {
        items[index].as_object_mut().expect("object").remove("id");
    }
    items.remove(4);
    for path in ["/v1/responses", "/v1/responses/compact"] {
        let mut request = hook(body.clone());
        request.path = path.into();
        assert_eq!(
            apply(request).await,
            json!({"action":"continue","body":expected})
        );
    }
    assert_eq!(apply(hook(expected)).await, json!({"action":"continue"}));
}

#[tokio::test]
async fn no_rewrite_outside_scope_or_without_replayable_history() {
    let body = json!({"input":[
        {"type":"reasoning","encrypted_content":"secret"},
        {"role":"user","content":"continue"}
    ]});
    let mut other = hook(body.clone());
    other.client_key = "other".into();
    let mut chat = hook(body.clone());
    chat.path = "/v1/chat/completions".into();
    let mut read = hook(body.clone());
    read.method = "GET".into();
    for request in [
        other,
        chat,
        read,
        hook(json!({"input":"text"})),
        hook(json!({"input":[{"type":"reasoning","summary":[]}]})),
        hook(json!({"previous_response_id":"resp_1","input":body["input"]})),
        hook(json!({"conversation":"conv_1","input":body["input"]})),
    ] {
        assert_eq!(apply(request).await, json!({"action":"continue"}));
    }
    for item in [
        json!({"type":"compaction","encrypted_content":"opaque"}),
        json!({"type":"item_reference","id":"msg_a"}),
        json!({"type":"unknown","encrypted_content":"opaque"}),
    ] {
        let mut mixed = body.clone();
        mixed["input"].as_array_mut().expect("input").push(item);
        assert_eq!(apply(hook(mixed)).await, json!({"action":"continue"}));
    }
}

#[tokio::test]
async fn invalid_or_empty_recovery_never_echoes_input() {
    for summary in [
        json!([]),
        json!("secret"),
        json!([{"type":"summary_text","text":false}]),
    ] {
        let reply = apply(hook(json!({"input":[
            {"type":"reasoning","encrypted_content":"secret","summary":summary}
        ]})))
        .await;
        assert_eq!(reply["action"], "respond");
        assert_eq!(reply["status"], 400);
        assert_eq!(reply["body"]["error"]["code"], "invalid_encrypted_content");
        assert!(!reply.to_string().contains("secret"));
    }
}

#[tokio::test]
async fn size_limit_is_checked_after_recovery_without_truncation() {
    let mut body = json!({"input":[
        {"type":"reasoning","encrypted_content":"x".repeat(2 * 1024 * 1024)},
        {"role":"user","content":"hello"}
    ]});
    let reply = apply(hook(body.clone())).await;
    assert_eq!(reply["body"]["input"], json!([body["input"][1]]));
    body["input"][1]["content"] = Value::String("z".repeat(2 * 1024 * 1024));
    let reply = apply(hook(body)).await;
    assert_eq!(reply["action"], "respond");
    assert_eq!(reply["status"], 413);
}

#[tokio::test]
async fn empty_client_list_is_a_configuration_error() {
    let mut request = hook(json!({}));
    request.config.client_keys.clear();
    assert_eq!(
        before_request(Json(request)).await.status(),
        StatusCode::BAD_REQUEST
    );
}

#[test]
fn catalog_matches_service_and_release() {
    let catalog: Value = serde_json::from_str(include_str!("../index.json")).expect("catalog JSON");
    let metadata = manifest();
    let entry = catalog["plugins"]
        .as_array()
        .expect("plugin entries")
        .iter()
        .find(|plugin| plugin["manifest"]["id"] == metadata["id"])
        .expect("context-recovery entry");
    assert_eq!(entry["manifest"], metadata);
    assert_eq!(entry["maintainer"], "ignix-cs");
    assert_eq!(
        entry["artifact"],
        format!(
            "https://github.com/ignix-cs/johnrouter-plugins/releases/download/v{}/context-recovery-x86_64-unknown-linux-musl",
            env!("CARGO_PKG_VERSION")
        )
    );
    let sha256 = entry["sha256"].as_str().expect("SHA-256");
    assert_eq!(sha256.len(), 64);
    assert!(sha256.bytes().all(|byte| byte.is_ascii_hexdigit()));
}
