use crate::error::errors::{Error, api_detail, retry_after};
use crate::{Access, Accounts, BatchEmail, BatchEmailRequest, Client, Email};
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use serde_json::json;
use std::error::Error as _;
use std::time::Duration;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn test_email() -> Email {
    Email::new()
        .from("from@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
}

/// A client for `server`, with a short timeout.
fn client(server: &MockServer) -> Client {
    Client::builder()
        .api_key("1234")
        .send_url(&server.uri())
        .api_url(&server.uri())
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap()
}

/// Sends `test_email()` to a mock that answers with `response`.
async fn send_error(response: ResponseTemplate) -> Error {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(response)
        .mount(&server)
        .await;
    client(&server).send(&test_email()).await.unwrap_err()
}

// The type itself

#[test]
fn error_is_send_sync_and_static() {
    fn check<T: std::error::Error + Send + Sync + 'static>() {}
    check::<Error>();
}

#[test]
fn error_converts_into_a_boxed_error() {
    fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Err(Error::Invalid("To email is empty".into()))?;
        Ok(())
    }

    assert_eq!(run().unwrap_err().to_string(), "To email is empty");
}

#[test]
fn api_detail_prefers_errors_then_status_and_body() {
    let errors = vec!["a".to_string(), "b".to_string()];

    assert_eq!(
        api_detail(&StatusCode::UNPROCESSABLE_ENTITY, &errors, "{}"),
        "a: b"
    );
    assert_eq!(
        api_detail(&StatusCode::BAD_GATEWAY, &[], "<html>"),
        "502 Bad Gateway <html>"
    );
    assert_eq!(
        api_detail(&StatusCode::INTERNAL_SERVER_ERROR, &[], " \n"),
        "500 Internal Server Error"
    );
}

#[test]
fn retry_after_reads_seconds_only() {
    let mut headers = HeaderMap::new();
    assert_eq!(retry_after(&headers), None);

    headers.insert(RETRY_AFTER, HeaderValue::from_static("120"));
    assert_eq!(retry_after(&headers), Some(Duration::from_secs(120)));

    headers.insert(RETRY_AFTER, HeaderValue::from_static(" 5 "));
    assert_eq!(retry_after(&headers), Some(Duration::from_secs(5)));

    headers.insert(
        RETRY_AFTER,
        HeaderValue::from_static("Wed, 21 Oct 2026 07:28:00 GMT"),
    );
    assert_eq!(retry_after(&headers), None);
}

#[test]
fn helpers_are_empty_for_errors_without_a_response() {
    let error = Error::Invalid("To email is empty".into());

    assert_eq!(error.status(), None);
    assert!(error.errors().is_empty());
    assert_eq!(error.retry_after(), None);
    assert!(!error.is_timeout());
}

// Before sending

#[tokio::test]
async fn validation_errors_are_invalid() {
    let error = Email::new()
        .from("from@example.com")
        .subject("s")
        .text("t")
        .send(Some("http://127.0.0.1:9/"), Some("1234"), None)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Invalid(_)), "{:?}", error);

    let error = BatchEmail::new()
        .from("from@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new())
        .send(Some("http://127.0.0.1:9/"), Some("1234"), None)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Invalid(_)), "{:?}", error);

    let error = Access::new()
        .list(None, Some("1234"), None, "", None, None, None)
        .await
        .unwrap_err();
    assert!(matches!(&error, Error::Invalid(m) if m == "Account ID is empty"));
}

#[test]
fn parse_errors_of_values_are_invalid() {
    assert!(matches!(
        crate::ContentType::new("").unwrap_err(),
        Error::Invalid(_)
    ));
    assert!(matches!(
        crate::AccountAccessLevel::from_str("x").unwrap_err(),
        Error::Invalid(m) if m == "Invalid access level: x"
    ));
    assert!(matches!(
        crate::AccessResourceAccessLevel::from_string("abc".into()).unwrap_err(),
        Error::Invalid(m) if m == "Invalid access level: abc"
    ));
}

#[test]
fn client_settings_errors_are_config() {
    for result in [
        Client::builder().build(),
        Client::builder().api_key("k").bearer_token("t").build(),
        Client::builder().api_key("k").send_url("ftp://x/").build(),
        Client::builder().api_key("k").proxy("").build(),
        Client::builder()
            .api_key("k")
            .timeout(Duration::ZERO)
            .build(),
    ] {
        let error = result.unwrap_err();
        assert!(matches!(error, Error::Config(_)), "{:?}", error);
    }

    assert!(matches!(
        crate::set_user_agent("").unwrap_err(),
        Error::Config(_)
    ));
}

// Requests

#[tokio::test]
async fn connection_failure_is_http_with_a_source() {
    // Bind a port, then free it, so nothing is listening there.
    let address = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let client = Client::builder()
        .api_key("1234")
        .send_url(&format!("http://{}/", address))
        .build()
        .unwrap();

    let error = client.send(&test_email()).await.unwrap_err();

    assert!(
        matches!(&error, Error::Http { context, .. } if context == "Failed to send email"),
        "{:?}",
        error
    );
    assert!(error.source().is_some());
    assert!(!error.is_timeout());
}

#[tokio::test]
async fn timeout_is_timeout_with_a_source() {
    let error = send_error(ResponseTemplate::new(200).set_delay(Duration::from_secs(5))).await;

    assert!(error.is_timeout());
    assert!(matches!(&error, Error::Timeout { context, .. } if context == "Failed to send email"));
    assert!(error.source().is_some());
    assert_eq!(error.to_string(), "Failed to send email: request timed out");
}

#[tokio::test]
async fn unauthorized_is_api_with_status_and_errors() {
    let error = send_error(
        ResponseTemplate::new(401)
            .set_body_json(json!({ "success": false, "errors": ["Unauthorized"] })),
    )
    .await;

    assert_eq!(error.status(), Some(StatusCode::UNAUTHORIZED));
    assert_eq!(error.errors(), ["Unauthorized"]);
    assert_eq!(error.to_string(), "Failed to send email: Unauthorized");
    match error {
        Error::Api {
            context, status, ..
        } => {
            assert_eq!(context, "Failed to send email");
            assert_eq!(status.as_u16(), 401);
        }
        other => panic!("expected Error::Api, got {:?}", other),
    }
}

#[tokio::test]
async fn rate_limit_is_api_with_retry_after() {
    let error = send_error(
        ResponseTemplate::new(429)
            .insert_header("Retry-After", "30")
            .set_body_json(json!({ "success": false, "errors": ["Too many requests"] })),
    )
    .await;

    assert_eq!(error.status(), Some(StatusCode::TOO_MANY_REQUESTS));
    assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
    assert_eq!(error.to_string(), "Failed to send email: Too many requests");
}

#[tokio::test]
async fn success_false_is_api_with_status_200() {
    let error = send_error(
        ResponseTemplate::new(200)
            .set_body_json(json!({ "success": false, "errors": ["something went wrong"] })),
    )
    .await;

    assert_eq!(error.status(), Some(StatusCode::OK));
    assert_eq!(error.errors(), ["something went wrong"]);
}

#[tokio::test]
async fn non_json_failure_is_api_with_the_raw_body() {
    let error =
        send_error(ResponseTemplate::new(502).set_body_string("<html>Bad Gateway</html>")).await;

    assert_eq!(error.status(), Some(StatusCode::BAD_GATEWAY));
    assert!(error.errors().is_empty());
    assert!(matches!(&error, Error::Api { body, .. } if body == "<html>Bad Gateway</html>"));
    assert_eq!(
        error.to_string(),
        "Failed to send email: 502 Bad Gateway <html>Bad Gateway</html>"
    );
}

#[tokio::test]
async fn non_json_success_is_parse_with_the_raw_body() {
    let error = send_error(ResponseTemplate::new(200).set_body_string("not json")).await;

    assert!(
        matches!(&error, Error::Parse { body, .. } if body == "not json"),
        "{:?}",
        error
    );
    assert!(error.source().is_some());
    assert!(error.to_string().starts_with("Failed to parse response: "));
    assert_eq!(error.status(), None);
}

#[tokio::test]
async fn batch_failure_is_api() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .respond_with(
            ResponseTemplate::new(422)
                .set_body_json(json!({ "success": false, "errors": ["bad batch"] })),
        )
        .mount(&server)
        .await;
    let batch = BatchEmail::new()
        .from("from@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com"));
    let error = client(&server).send_batch(&batch).await.unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::UNPROCESSABLE_ENTITY));
    assert_eq!(error.to_string(), "Failed to send batch email: bad batch");
}

#[tokio::test]
async fn accounts_failures_are_api() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts"))
        .respond_with(
            ResponseTemplate::new(401).set_body_json(json!({ "error": "Incorrect API token" })),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/accounts"))
        .respond_with(ResponseTemplate::new(500).set_body_string("oops"))
        .mount(&server)
        .await;
    let client = client(&server);
    let error = client.list_accounts().await.unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::UNAUTHORIZED));
    assert_eq!(error.errors(), ["Incorrect API token"]);
    assert_eq!(
        error.to_string(),
        "Failed to list accounts: Incorrect API token"
    );

    let error = client.list_accounts().await.unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::INTERNAL_SERVER_ERROR));
    assert_eq!(
        error.to_string(),
        "Failed to list accounts: 500 Internal Server Error oops"
    );
}

#[tokio::test]
async fn accounts_non_json_success_is_parse() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_string("[{"))
        .mount(&server)
        .await;
    let error = Accounts::new()
        .list(Some(&server.uri()), Some("1234"), None)
        .await
        .unwrap_err();

    assert!(
        matches!(&error, Error::Parse { body, .. } if body == "[{"),
        "{:?}",
        error
    );
}

#[tokio::test]
async fn access_failures_are_api() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts/1/account_access"))
        .respond_with(
            ResponseTemplate::new(403).set_body_json(json!({ "errors": ["Access forbidden"] })),
        )
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/accounts/1/account_accesses/2"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({ "error": "Not Found" })))
        .mount(&server)
        .await;
    let client = client(&server);

    let error = client
        .list_accesses("1", None, None, None)
        .await
        .unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::FORBIDDEN));
    assert_eq!(error.errors(), ["Access forbidden"]);
    assert_eq!(
        error.to_string(),
        "Failed to get access list: Access forbidden"
    );

    let error = client.remove_access("1", "2").await.unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::NOT_FOUND));
    assert_eq!(error.to_string(), "Failed to remove access: Not Found");
}

#[tokio::test]
async fn access_failure_with_an_unexpected_body_shows_status_and_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts/1/account_access"))
        .respond_with(ResponseTemplate::new(401).set_body_string("<html>denied</html>"))
        .mount(&server)
        .await;

    let error = client(&server)
        .list_accesses("1", None, None, None)
        .await
        .unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::UNAUTHORIZED));
    assert_eq!(
        error.to_string(),
        "Failed to get access list: 401 Unauthorized <html>denied</html>"
    );
}
