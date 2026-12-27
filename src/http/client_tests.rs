#[cfg(test)]
use crate::Email;
use crate::http::client::test_lock::{lock_user_agent, lock_user_agent_blocking};
use crate::http::client::{DEFAULT_USER_AGENT, set_user_agent, user_agent};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

#[test]
fn default_user_agent_names_crate_version_and_repository() {
    assert_eq!(
        DEFAULT_USER_AGENT,
        format!(
            "mailtrap-rust/{} (https://github.com/m3talsmith/mailtrap)",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn user_agent_defaults_to_default_user_agent() {
    let _guard = lock_user_agent_blocking();
    assert_eq!(user_agent(), DEFAULT_USER_AGENT);
}

#[test]
fn set_user_agent_rejects_empty_value() {
    let _guard = lock_user_agent_blocking();

    assert_eq!(
        set_user_agent("").unwrap_err().to_string(),
        "User-Agent is empty"
    );
    assert_eq!(
        set_user_agent("   ").unwrap_err().to_string(),
        "User-Agent is empty"
    );
    assert_eq!(user_agent(), DEFAULT_USER_AGENT);
}

#[test]
fn set_user_agent_rejects_invalid_header_value() {
    let _guard = lock_user_agent_blocking();
    let error = set_user_agent("bad\nvalue").unwrap_err().to_string();

    assert!(error.starts_with("Invalid User-Agent"), "{}", error);
    assert_eq!(user_agent(), DEFAULT_USER_AGENT);
}

#[test]
fn set_user_agent_trims_and_keeps_value_on_rejection() {
    let _guard = lock_user_agent_blocking();
    set_user_agent("  my-app/1.2 (https://example.com)  ").unwrap();

    assert_eq!(user_agent(), "my-app/1.2 (https://example.com)");
    assert!(set_user_agent("").is_err());
    assert_eq!(user_agent(), "my-app/1.2 (https://example.com)");
}

#[tokio::test]
async fn email_send_uses_custom_user_agent() {
    let _guard = lock_user_agent().await;
    set_user_agent("my-app/1.2 (https://example.com)").unwrap();
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("User-Agent", "my-app/1.2 (https://example.com)"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "success": true, "message_ids": ["id-1"] })),
        )
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = Email::new()
        .from("from@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert!(result.is_ok(), "{:?}", result);
}
