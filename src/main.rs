//! Replays visible Responses history for clients that switch providers or models.

use std::env;
use std::error::Error;

use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;

fn manifest() -> Value {
    json!({
        "api_version": 1,
        "id": "context-recovery",
        "name": "GPT 上下文恢复",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "从 Responses 请求中的可见消息、推理摘要和工具记录恢复跨渠道、跨模型上下文。",
        "hooks": ["before_request"],
        "config_schema": [
            {"key":"client_keys", "label":"允许恢复的客户端密钥名称", "type":"array", "required":true}
        ]
    })
}

#[derive(Deserialize)]
struct Hook {
    method: String,
    path: String,
    client_key: String,
    config: Config,
    body: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    client_keys: Vec<String>,
}

fn recover(body: &mut Value) -> Result<bool, &'static str> {
    if !body["previous_response_id"].is_null() || !body["conversation"].is_null() {
        return Ok(false);
    }
    let Some(input) = body.get_mut("input").and_then(Value::as_array_mut) else {
        return Ok(false);
    };
    // A compaction or a reference may be the only copy of entire earlier turns.
    let mut encrypted = false;
    for item in input.iter() {
        if matches!(item["type"].as_str(), Some("compaction" | "item_reference")) {
            return Ok(false);
        }
        if !item["encrypted_content"].is_null() {
            if item["type"] != "reasoning" {
                return Ok(false);
            }
            encrypted = true;
        }
    }
    if !encrypted {
        return Ok(false);
    }

    let mut history = Vec::with_capacity(input.len());
    for mut item in input.drain(..) {
        if !item["encrypted_content"].is_null() {
            if item["encrypted_content"].as_str().is_none_or(str::is_empty) {
                return Err("Invalid reasoning encrypted_content");
            }
            let Some(summary) = item.get("summary") else {
                continue;
            };
            for part in summary.as_array().ok_or("Invalid reasoning summary")? {
                let text = part["text"]
                    .as_str()
                    .filter(|_| part["type"] == "summary_text")
                    .ok_or("Invalid reasoning summary item")?;
                if !text.trim().is_empty() {
                    history.push(json!({
                        "role": "assistant",
                        "content": format!("Prior reasoning summary: {text}")
                    }));
                }
            }
            continue;
        }
        if matches!(
            item["type"].as_str(),
            Some(
                "message"
                    | "function_call"
                    | "function_call_output"
                    | "custom_tool_call"
                    | "custom_tool_call_output"
            )
        ) && let Some(fields) = item.as_object_mut()
        {
            // Output item IDs belong to the source provider. Tool pairs use call_id.
            fields.remove("id");
        }
        history.push(item);
    }
    if history.is_empty() {
        return Err(
            "No visible history to recover. Resume with the original account or provide a transcript.",
        );
    }
    *input = history;
    Ok(true)
}

fn reject(status: u16, code: &str, message: &str) -> Response {
    Json(json!({
        "action":"respond", "status":status, "headers":{"content-type":"application/json"},
        "body":{"error":{
            "type":"invalid_request_error","status":"INVALID_ARGUMENT","code":code,"message":message
        }}
    }))
    .into_response()
}

async fn before_request(Json(request): Json<Hook>) -> Response {
    let unchanged = || Json(json!({"action":"continue"})).into_response();
    let clients = request.config.client_keys;
    if clients.is_empty() || clients.iter().any(|key| key.trim().is_empty()) {
        return (StatusCode::BAD_REQUEST, "Expected nonempty client_keys").into_response();
    }
    if request.method != "POST"
        || !matches!(
            request.path.as_str(),
            "/v1/responses" | "/v1/responses/compact"
        )
        || !clients.contains(&request.client_key)
    {
        return unchanged();
    }
    let Some(mut body) = request.body else {
        return unchanged();
    };
    match recover(&mut body) {
        Ok(false) => unchanged(),
        Err(message) => reject(400, "invalid_encrypted_content", message),
        Ok(true) => {
            let mut reply = json!({"action":"continue"});
            reply["body"] = body;
            let bytes = serde_json::to_vec(&reply).expect("JSON values serialize");
            // JohnRouter v1 caps the entire hook reply at 2 MiB.
            if bytes.len() > 2 * 1024 * 1024 {
                return reject(
                    413,
                    "request_too_large",
                    "Recovered history exceeds the 2 MiB plugin limit. Shorten the transcript.",
                );
            }
            ([(header::CONTENT_TYPE, "application/json")], bytes).into_response()
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let token = env::var("PLUGIN_TOKEN").map_err(|_| "PLUGIN_TOKEN is required")?;
    if token.is_empty() || token.contains(char::is_whitespace) {
        return Err("Invalid PLUGIN_TOKEN".into());
    }
    let secret = HeaderValue::from_str(&format!("Bearer {token}"))?;
    let auth = middleware::from_fn(move |request: Request, next: Next| {
        let authorized = request
            .headers()
            .get(header::AUTHORIZATION)
            .is_some_and(|v| v.as_bytes().ct_eq(secret.as_bytes()).into());
        async move {
            if !authorized {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            next.run(request).await
        }
    });
    let app = Router::new()
        .route("/manifest", get(|| async { Json(manifest()) }))
        .route("/hooks/before_request", post(before_request))
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
        .layer(auth);
    let address = match env::var("LISTEN_ADDR") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => "127.0.0.1:8789".into(),
        Err(error) => return Err(error.into()),
    };
    let listener = TcpListener::bind(address).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
