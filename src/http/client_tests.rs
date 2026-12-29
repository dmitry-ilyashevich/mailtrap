#[cfg(test)]
use crate::http::client::test_lock::{lock_user_agent, lock_user_agent_blocking};
use crate::http::client::{
    Client, DEFAULT_API_URL, DEFAULT_BULK_URL, DEFAULT_CONNECT_TIMEOUT, DEFAULT_SEND_URL,
    DEFAULT_TIMEOUT, DEFAULT_USER_AGENT, Region, base_url, endpoint, set_user_agent, user_agent,
};
use crate::{Access, Accounts, BatchEmail, BatchEmailRequest, Email};
use serde_json::json;
use std::time::Duration;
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
fn user_agent_keeps_non_ascii_text() {
    let _guard = lock_user_agent_blocking();
    set_user_agent("my-app/1.0 (café)").unwrap();

    assert_eq!(user_agent(), "my-app/1.0 (café)");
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
    let result = test_email()
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert!(result.is_ok(), "{:?}", result);
}

fn test_email() -> Email {
    Email::new()
        .from("from@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
}

fn sent() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "success": true, "message_ids": ["id-1"] }))
}

fn build_error(builder: crate::ClientBuilder) -> String {
    builder.build().unwrap_err().to_string()
}

/// Reads one HTTP/1.1 request (headers and a `Content-Length` body) from `stream`.
/// Returns `false` when the connection was closed first.
async fn read_request(stream: &mut tokio::net::TcpStream) -> bool {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => return false,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
    let length: usize = headers
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .map(|value| value.trim().parse().unwrap())
        .unwrap_or(0);
    while buf.len() < header_end + length {
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => return false,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    true
}

// Base URLs

#[test]
fn base_url_adds_trailing_slash_to_host() {
    let url = base_url("https://send.api.mailtrap.io").unwrap();

    assert_eq!(url.as_str(), "https://send.api.mailtrap.io/");
}

#[test]
fn base_url_keeps_path_prefix_with_or_without_trailing_slash() {
    for url in [
        "https://proxy.example.com/mailtrap",
        "https://proxy.example.com/mailtrap/",
    ] {
        let base = base_url(url).unwrap();

        assert_eq!(
            endpoint(&base, &["api", "send"]).unwrap().as_str(),
            "https://proxy.example.com/mailtrap/api/send"
        );
    }
}

#[test]
fn base_url_trims_whitespace() {
    let url = base_url("  https://mailtrap.io/  ").unwrap();

    assert_eq!(url.as_str(), "https://mailtrap.io/");
}

#[test]
fn base_url_rejects_empty_url() {
    assert_eq!(base_url("").unwrap_err().to_string(), "URL is empty");
    assert_eq!(base_url("  ").unwrap_err().to_string(), "URL is empty");
}

#[test]
fn base_url_rejects_relative_url() {
    assert_eq!(
        base_url("send.api.mailtrap.io").unwrap_err().to_string(),
        "Invalid URL: relative URL without a base"
    );
}

#[test]
fn base_url_rejects_non_http_scheme() {
    assert_eq!(
        base_url("localhost:8080").unwrap_err().to_string(),
        "Invalid URL: localhost:8080 must start with http:// or https://"
    );
}

#[test]
fn base_url_rejects_full_endpoint() {
    for url in [
        "https://bulk.api.mailtrap.io/api/send",
        "https://bulk.api.mailtrap.io/api/batch",
        "https://bulk.api.mailtrap.io/api/",
        "https://bulk.api.mailtrap.io/api",
        "https://mailtrap.io/api/accounts",
        "https://mailtrap.io/api/accounts/42/account_access",
        "https://proxy.example.com/mailtrap/api/send",
    ] {
        let error = base_url(url).unwrap_err().to_string();

        assert!(
            error.contains("must be a base URL") && error.contains(url),
            "{}",
            error
        );
    }
}

#[test]
fn base_url_allows_api_inside_a_segment_name() {
    // Only a whole `api` segment is an endpoint path.
    let url = base_url("https://proxy.example.com/mailtrap-api").unwrap();

    assert_eq!(url.as_str(), "https://proxy.example.com/mailtrap-api/");
}

#[test]
fn base_url_allows_gateway_prefix_with_api_segment() {
    // A gateway path such as /api/mailtrap/ isn't a Mailtrap endpoint.
    let base = base_url("https://gateway.example.com/api/mailtrap").unwrap();

    assert_eq!(
        endpoint(&base, &["api", "send"]).unwrap().as_str(),
        "https://gateway.example.com/api/mailtrap/api/send"
    );
}

#[test]
fn endpoint_encodes_each_segment() {
    let base = base_url("https://mailtrap.io/").unwrap();

    assert_eq!(
        endpoint(&base, &["api", "accounts", "1/2?x#y"])
            .unwrap()
            .as_str(),
        "https://mailtrap.io/api/accounts/1%2F2%3Fx%23y"
    );
}

#[test]
fn base_url_rejects_query_and_fragment() {
    for url in ["https://mailtrap.io/?a=1", "https://mailtrap.io/#top"] {
        let error = base_url(url).unwrap_err().to_string();

        assert!(
            error.contains("must not have a query or fragment"),
            "{}",
            error
        );
    }
}

// Builder checks

#[test]
fn client_new_uses_default_urls() {
    let client = Client::new("1234").unwrap();

    assert_eq!(client.send_url(), DEFAULT_SEND_URL);
    assert_eq!(client.bulk_url(), DEFAULT_BULK_URL);
    assert!(!client.bulk());
    assert_eq!(client.api_url(), DEFAULT_API_URL);
    assert_eq!(client.region(), Region::Us);
}

// Region

#[test]
fn region_defaults_to_us_with_the_default_urls() {
    assert_eq!(Region::default(), Region::Us);
    assert_eq!(Region::Us.send_url(), DEFAULT_SEND_URL);
    assert_eq!(Region::Us.bulk_url(), DEFAULT_BULK_URL);
    assert_eq!(Region::Us.api_url(), DEFAULT_API_URL);
}

#[test]
fn region_eu_has_the_eu_hosts() {
    assert_eq!(Region::Eu.send_url(), "https://send.api.eu.mailtrap.io/");
    assert_eq!(Region::Eu.bulk_url(), "https://bulk.api.eu.mailtrap.io/");
    assert_eq!(Region::Eu.api_url(), "https://eu.mailtrap.io/");
}

#[test]
fn region_urls_are_valid_base_urls() {
    for region in [Region::Us, Region::Eu] {
        for url in [region.send_url(), region.bulk_url(), region.api_url()] {
            assert_eq!(base_url(url).unwrap().as_str(), url);
        }
    }
}

#[test]
fn client_region_eu_uses_eu_urls() {
    let client = Client::builder()
        .api_key("1234")
        .region(Region::Eu)
        .build()
        .unwrap();

    assert_eq!(client.region(), Region::Eu);
    assert_eq!(client.send_url(), "https://send.api.eu.mailtrap.io/");
    assert_eq!(client.bulk_url(), "https://bulk.api.eu.mailtrap.io/");
    assert_eq!(client.api_url(), "https://eu.mailtrap.io/");
}

#[test]
fn client_last_region_wins() {
    let client = Client::builder()
        .api_key("1234")
        .region(Region::Eu)
        .region(Region::Us)
        .build()
        .unwrap();

    assert_eq!(client.region(), Region::Us);
    assert_eq!(client.api_url(), DEFAULT_API_URL);
}

#[test]
fn explicit_urls_override_the_region_in_either_order() {
    let before = Client::builder()
        .api_key("1234")
        .send_url("https://proxy.example.com/send")
        .region(Region::Eu)
        .build()
        .unwrap();
    let after = Client::builder()
        .api_key("1234")
        .region(Region::Eu)
        .bulk_url("https://proxy.example.com/bulk")
        .api_url("https://proxy.example.com/general")
        .build()
        .unwrap();

    assert_eq!(before.send_url(), "https://proxy.example.com/send/");
    assert_eq!(before.bulk_url(), "https://bulk.api.eu.mailtrap.io/");
    assert_eq!(before.api_url(), "https://eu.mailtrap.io/");
    assert_eq!(after.send_url(), "https://send.api.eu.mailtrap.io/");
    assert_eq!(after.bulk_url(), "https://proxy.example.com/bulk/");
    assert_eq!(after.api_url(), "https://proxy.example.com/general/");
    assert_eq!(after.region(), Region::Eu);
}

#[test]
fn client_region_eu_with_bulk_sends_to_eu_bulk_host() {
    let client = Client::builder()
        .api_key("1234")
        .region(Region::Eu)
        .bulk(true)
        .build()
        .unwrap();

    assert_eq!(
        client.sending_url().as_str(),
        "https://bulk.api.eu.mailtrap.io/"
    );
}

#[test]
fn client_debug_shows_region() {
    let builder = Client::builder().api_key("1234").region(Region::Eu);
    let builder_debug = format!("{:?}", builder);
    let client_debug = format!("{:?}", builder.build().unwrap());

    for debug in [builder_debug, client_debug] {
        assert!(debug.contains("region: Eu"), "{}", debug);
    }
}

#[test]
fn client_bulk_uses_default_bulk_url() {
    let client = Client::builder()
        .api_key("1234")
        .bulk(true)
        .build()
        .unwrap();

    assert!(client.bulk());
    assert_eq!(client.sending_url().as_str(), DEFAULT_BULK_URL);
    assert_eq!(client.send_url(), DEFAULT_SEND_URL);
}

#[test]
fn client_bulk_false_uses_send_url() {
    let client = Client::builder()
        .api_key("1234")
        .bulk(true)
        .bulk(false)
        .bulk_url("https://bulk.api.eu.mailtrap.io/")
        .build()
        .unwrap();

    assert!(!client.bulk());
    assert_eq!(client.sending_url().as_str(), DEFAULT_SEND_URL);
    assert_eq!(client.bulk_url(), "https://bulk.api.eu.mailtrap.io/");
}

#[test]
fn client_uses_default_timeouts() {
    assert_eq!(DEFAULT_TIMEOUT, Duration::from_secs(60));
    assert_eq!(DEFAULT_CONNECT_TIMEOUT, Duration::from_secs(10));

    let client = Client::new("1234").unwrap();
    assert_eq!(client.timeout(), Some(DEFAULT_TIMEOUT));
    assert_eq!(client.connect_timeout(), Some(DEFAULT_CONNECT_TIMEOUT));
}

#[test]
fn client_builder_overrides_and_turns_off_timeouts() {
    let client = Client::builder()
        .api_key("1234")
        .timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    assert_eq!(client.timeout(), Some(Duration::from_secs(5)));
    assert_eq!(client.connect_timeout(), Some(Duration::from_secs(2)));

    // no_timeout turns off the whole-request timeout only.
    let client = Client::builder()
        .api_key("1234")
        .no_timeout()
        .build()
        .unwrap();
    assert_eq!(client.timeout(), None);
    assert_eq!(client.connect_timeout(), Some(DEFAULT_CONNECT_TIMEOUT));

    // The last of timeout and no_timeout wins.
    let client = Client::builder()
        .api_key("1234")
        .timeout(Duration::from_secs(5))
        .no_timeout()
        .build()
        .unwrap();
    assert_eq!(client.timeout(), None);
    let client = Client::builder()
        .api_key("1234")
        .no_timeout()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    assert_eq!(client.timeout(), Some(Duration::from_secs(5)));
}

#[test]
fn custom_http_client_gets_no_default_timeouts() {
    let client = Client::builder()
        .api_key("1234")
        .http_client(reqwest::Client::new())
        .build()
        .unwrap();
    assert_eq!(client.timeout(), None);
    assert_eq!(client.connect_timeout(), None);

    let error = build_error(
        Client::builder()
            .api_key("1234")
            .http_client(reqwest::Client::new())
            .no_timeout(),
    );
    assert!(
        error.contains("can't be combined with http_client"),
        "{}",
        error
    );
}

#[test]
fn per_call_clients_use_default_timeouts() {
    let client = Client::from_args(None, None, Some("1234"), None).unwrap();
    assert_eq!(client.timeout(), Some(DEFAULT_TIMEOUT));
    assert_eq!(client.connect_timeout(), Some(DEFAULT_CONNECT_TIMEOUT));
}

#[test]
fn client_builder_normalises_urls() {
    let client = Client::builder()
        .api_key("1234")
        .send_url("https://send.api.eu.mailtrap.io")
        .api_url("https://proxy.example.com/mailtrap")
        .build()
        .unwrap();

    assert_eq!(client.send_url(), "https://send.api.eu.mailtrap.io/");
    assert_eq!(client.api_url(), "https://proxy.example.com/mailtrap/");
}

#[test]
fn client_builder_normalises_bulk_url() {
    let client = Client::builder()
        .api_key("1234")
        .bulk(true)
        .bulk_url(" https://proxy.example.com/bulk ")
        .build()
        .unwrap();

    assert_eq!(client.bulk_url(), "https://proxy.example.com/bulk/");
}

#[test]
fn client_builder_rejects_bad_bulk_url() {
    assert_eq!(
        build_error(Client::builder().api_key("1234").bulk(true).bulk_url("")),
        "URL is empty"
    );
    assert!(
        build_error(
            Client::builder()
                .api_key("1234")
                .bulk(true)
                .bulk_url("https://bulk.api.mailtrap.io/api/send")
        )
        .contains("must be a base URL")
    );
    // The bulk URL is checked even when it isn't used.
    assert!(
        build_error(
            Client::builder()
                .api_key("1234")
                .bulk_url("https://bulk.api.mailtrap.io/api/batch")
        )
        .contains("must be a base URL")
    );
}

#[test]
fn client_debug_shows_bulk_settings() {
    let builder = Client::builder()
        .api_key("1234")
        .bulk(true)
        .bulk_url("https://bulk.api.eu.mailtrap.io/");
    let builder_debug = format!("{:?}", builder);
    let client_debug = format!("{:?}", builder.build().unwrap());

    for debug in [builder_debug, client_debug] {
        assert!(debug.contains("bulk: true"), "{}", debug);
        assert!(
            debug.contains("https://bulk.api.eu.mailtrap.io/"),
            "{}",
            debug
        );
    }
}

#[test]
fn client_builder_rejects_bad_urls() {
    assert_eq!(
        build_error(Client::builder().api_key("1234").send_url("")),
        "URL is empty"
    );
    assert!(
        build_error(
            Client::builder()
                .api_key("1234")
                .api_url("https://mailtrap.io/api/accounts")
        )
        .contains("must be a base URL")
    );
}

#[test]
fn client_builder_requires_credentials() {
    assert_eq!(
        build_error(Client::builder()),
        "API key or bearer token is required"
    );
    assert_eq!(
        build_error(Client::builder().api_key("")),
        "API key is empty"
    );
    assert_eq!(
        build_error(Client::builder().bearer_token("")),
        "Bearer token is empty"
    );
    assert_eq!(
        build_error(Client::builder().api_key(" \n")),
        "API key is empty"
    );
    assert_eq!(
        build_error(Client::builder().bearer_token("\t\n")),
        "Bearer token is empty"
    );
}

#[test]
fn client_builder_rejects_both_credentials() {
    for builder in [
        Client::builder().api_key("key").bearer_token("token"),
        Client::builder().bearer_token("token").api_key("key"),
        Client::builder().api_key("same").bearer_token("same"),
        Client::builder().api_key("").bearer_token("token"),
    ] {
        assert_eq!(
            build_error(builder),
            "Set an API key or a bearer token, not both"
        );
    }
}

#[tokio::test]
async fn per_call_functions_reject_both_credentials_before_sending() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sent())
        .expect(0)
        .mount(&mock_server)
        .await;

    let error = test_email()
        .send(Some(&mock_server.uri()), Some("key"), Some("token"))
        .await
        .unwrap_err()
        .to_string();

    assert_eq!(error, "Set an API key or a bearer token, not both");
}

/// The headers of a request built by `client`.
fn request_headers(client: &Client) -> reqwest::header::HeaderMap {
    client
        .request(
            reqwest::Method::GET,
            reqwest::Url::parse("https://mailtrap.io/").unwrap(),
        )
        .build()
        .unwrap()
        .headers()
        .clone()
}

#[test]
fn credentials_are_trimmed() {
    let client = Client::builder().api_key("key\n").build().unwrap();

    assert_eq!(request_headers(&client)["Api-Token"], "key");

    let client = Client::builder().bearer_token("  token\n").build().unwrap();

    assert_eq!(request_headers(&client)["Authorization"], "Bearer token");
}

#[test]
fn client_builder_rejects_invalid_credentials() {
    assert!(build_error(Client::builder().api_key("bad\nkey")).starts_with("Invalid API key"));
    assert!(
        build_error(Client::builder().bearer_token("bad\ntoken"))
            .starts_with("Invalid bearer token")
    );
}

#[test]
fn client_builder_rejects_bad_user_agent() {
    assert_eq!(
        build_error(Client::builder().api_key("1234").user_agent("  ")),
        "User-Agent is empty"
    );
    assert!(
        build_error(Client::builder().api_key("1234").user_agent("bad\nvalue"))
            .starts_with("Invalid User-Agent")
    );
}

#[test]
fn client_builder_rejects_zero_timeouts() {
    assert_eq!(
        build_error(Client::builder().api_key("1234").timeout(Duration::ZERO)),
        "Timeout must be greater than zero"
    );
    assert_eq!(
        build_error(
            Client::builder()
                .api_key("1234")
                .connect_timeout(Duration::ZERO)
        ),
        "Connect timeout must be greater than zero"
    );
}

#[test]
fn client_builder_rejects_bad_proxy() {
    assert_eq!(
        build_error(Client::builder().api_key("1234").proxy(" ")),
        "Proxy URL is empty"
    );

    let error = build_error(Client::builder().api_key("1234").proxy("http://[::1"));

    assert!(error.starts_with("Invalid proxy URL"), "{}", error);
}

#[test]
fn invalid_proxy_error_does_not_echo_the_proxy_url() {
    // A proxy URL can carry real credentials (`http://user:password@host:3128`).
    let error = build_error(
        Client::builder()
            .api_key("1234")
            .proxy("http://user:secret@[::1"),
    );

    assert!(error.starts_with("Invalid proxy URL"), "{}", error);
    assert!(!error.contains("secret"), "{}", error);
}

#[test]
fn client_builder_rejects_http_client_with_its_own_settings() {
    let error = build_error(
        Client::builder()
            .api_key("1234")
            .http_client(reqwest::Client::new())
            .timeout(Duration::from_secs(1)),
    );

    assert!(
        error.contains("can't be combined with http_client"),
        "{}",
        error
    );

    let error = build_error(
        Client::builder()
            .api_key("1234")
            .http_client(reqwest::Client::new())
            .proxy("http://proxy.example.com:3128"),
    );

    assert!(
        error.contains("can't be combined with http_client"),
        "{}",
        error
    );
}

#[test]
fn client_debug_hides_credentials_and_proxy() {
    let proxy = "http://user:secret-pass@proxy.example.com:3128";
    let api_key = Client::builder().api_key("secret-key").proxy(proxy);
    let bearer = Client::builder().bearer_token("secret-token").proxy(proxy);
    let debugs = [
        format!("{:?}", api_key),
        format!("{:?}", bearer),
        format!("{:?}", api_key.build().unwrap()),
        format!("{:?}", bearer.build().unwrap()),
    ];

    for debug in debugs {
        assert!(!debug.contains("secret"), "{}", debug);
        assert!(debug.contains("<redacted>"), "{}", debug);
    }
}

#[test]
fn credentials_are_sent_as_sensitive_headers() {
    let client = Client::builder()
        .api_key("key")
        .user_agent("my-app/1.0")
        .build()
        .unwrap();
    let headers = request_headers(&client);

    assert_eq!(headers["Api-Token"], "key");
    assert!(headers["Api-Token"].is_sensitive());
    assert!(!headers.contains_key("Authorization"));
    assert_eq!(headers["User-Agent"], "my-app/1.0");
    assert!(!headers["User-Agent"].is_sensitive());

    let client = Client::builder().bearer_token("token").build().unwrap();
    let headers = request_headers(&client);

    assert_eq!(headers["Authorization"], "Bearer token");
    assert!(headers["Authorization"].is_sensitive());
    assert!(!headers.contains_key("Api-Token"));
}

// Requests through the client

#[tokio::test]
async fn per_call_functions_reuse_one_connection() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::AsyncWriteExt;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = connections.clone();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            counter.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let body = r#"{"success":true,"message_ids":["id-1"]}"#;
                while read_request(&mut stream).await {
                    let response = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    stream.write_all(response.as_bytes()).await.unwrap();
                }
            });
        }
    });

    for _ in 0..3 {
        let response = test_email()
            .send(Some(&url), Some("1234"), None)
            .await
            .unwrap();

        assert_eq!(response.message_ids, vec!["id-1".to_string()]);
    }

    assert_eq!(connections.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn body_read_timeout_names_the_call() {
    use tokio::io::AsyncWriteExt;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_request(&mut stream).await;
        // Promise 100 bytes, send a few, then stall.
        stream
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n{\"succ")
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    let client = Client::builder()
        .api_key("1234")
        .send_url(&url)
        .timeout(Duration::from_millis(300))
        .build()
        .unwrap();

    let error = client.send(&test_email()).await.unwrap_err().to_string();

    assert_eq!(
        error,
        "Failed to send email: failed to read response: request timed out"
    );
}

#[tokio::test]
async fn client_is_reused_and_cloned() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Api-Token", "1234"))
        .respond_with(sent())
        .expect(3)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .build()
        .unwrap();
    let clone = client.clone();
    let email = test_email();

    assert!(client.send(&email).await.is_ok());
    assert!(client.send(&email).await.is_ok());
    assert!(clone.send(&email).await.is_ok());
}

#[tokio::test]
async fn client_send_returns_response() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Authorization", "Bearer 1234"))
        .respond_with(sent())
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .bearer_token("1234")
        .send_url(&mock_server.uri())
        .build()
        .unwrap();

    let response = client.send(&test_email()).await.unwrap();

    assert_eq!(response.message_ids, vec!["id-1"]);
}

#[tokio::test]
async fn client_send_validates_before_sending() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sent())
        .expect(0)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .build()
        .unwrap();

    let error = client
        .send(&test_email().from(""))
        .await
        .unwrap_err()
        .to_string();

    assert_eq!(error, "From email is empty");
}

#[tokio::test]
async fn client_send_batch_returns_response() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(header("Api-Token", "1234"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "responses": [{ "success": true, "message_ids": ["id-1"] }]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .build()
        .unwrap();
    let batch = BatchEmail::new()
        .from("from@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com"));

    let response = client.send_batch(&batch).await.unwrap();

    assert!(response.all_sent());
}

/// Two servers, one for the send URL and one for the bulk URL, each answering
/// `api/send` and `api/batch`. The tests count what each one received.
async fn send_and_bulk_servers() -> (MockServer, MockServer) {
    let send_server = MockServer::start().await;
    let bulk_server = MockServer::start().await;
    for server in [&send_server, &bulk_server] {
        Mock::given(method("POST"))
            .and(path("/api/send"))
            .respond_with(sent())
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/batch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "success": true,
                "responses": [{ "success": true, "message_ids": ["id-1"] }]
            })))
            .mount(server)
            .await;
    }
    (send_server, bulk_server)
}

fn test_batch() -> BatchEmail {
    BatchEmail::new()
        .from("from@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com"))
}

async fn post_count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn client_bulk_sends_to_bulk_url() {
    let (send_server, bulk_server) = send_and_bulk_servers().await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&send_server.uri())
        .bulk_url(&bulk_server.uri())
        .bulk(true)
        .build()
        .unwrap();

    client.send(&test_email()).await.unwrap();
    assert!(client.send_batch(&test_batch()).await.unwrap().all_sent());

    let paths: Vec<String> = bulk_server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_string())
        .collect();
    assert_eq!(paths, ["/api/send", "/api/batch"]);
    assert_eq!(post_count(&send_server).await, 0);
}

#[tokio::test]
async fn client_without_bulk_ignores_bulk_url() {
    let (send_server, bulk_server) = send_and_bulk_servers().await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&send_server.uri())
        .bulk_url(&bulk_server.uri())
        .build()
        .unwrap();

    client.send(&test_email()).await.unwrap();
    client.send_batch(&test_batch()).await.unwrap();

    assert_eq!(post_count(&send_server).await, 2);
    assert_eq!(post_count(&bulk_server).await, 0);
}

#[tokio::test]
async fn client_bulk_keeps_bulk_url_prefix_and_leaves_api_url() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/bulk/api/send"))
        .respond_with(sent())
        .expect(1)
        .mount(&mock_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .bulk(true)
        .bulk_url(&format!("{}/bulk", mock_server.uri()))
        .api_url(&mock_server.uri())
        .build()
        .unwrap();

    client.send(&test_email()).await.unwrap();
    client.list_accounts().await.unwrap();
}

#[tokio::test]
async fn client_list_accounts_uses_api_url() {
    let mock_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts"))
        .and(header("Api-Token", "1234"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            { "id": 1, "name": "Main", "access_levels": [1000] }
        ])))
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .api_url(&mock_server.uri())
        .build()
        .unwrap();

    let accounts = client.list_accounts().await.unwrap();

    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].name, "Main");
}

#[tokio::test]
async fn client_list_and_remove_accesses_use_api_url() {
    let mock_server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts/42/account_access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&mock_server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/accounts/42/account_accesses/7"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": 7 })))
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .api_url(&mock_server.uri())
        .build()
        .unwrap();

    assert!(
        client
            .list_accesses("42", None, None, None)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(client.remove_access("42", "7").await.unwrap().id, 7);
}

#[tokio::test]
async fn client_list_accesses_validates_before_sending() {
    let client = Client::new("1234").unwrap();

    assert_eq!(
        client
            .list_accesses("", None, None, None)
            .await
            .unwrap_err()
            .to_string(),
        "Account ID is empty"
    );
    assert_eq!(
        client
            .list_accesses("42", Some(vec![]), None, None)
            .await
            .unwrap_err()
            .to_string(),
        "Domain IDs are empty"
    );
    assert_eq!(
        client
            .remove_access("42", "")
            .await
            .unwrap_err()
            .to_string(),
        "Account access ID is empty"
    );
}

// Base URL with a path prefix, on the client and on the per-call functions

#[tokio::test]
async fn path_prefix_is_kept_for_every_endpoint() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/proxy/api/send"))
        .respond_with(sent())
        .expect(2)
        .mount(&mock_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/proxy/api/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(2)
        .mount(&mock_server)
        .await;
    Mock::given(method("GET"))
        .and(path("/proxy/api/accounts/42/account_access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&mock_server)
        .await;
    // No trailing slash: `api/send` used to be glued on as `/proxyapi/send`.
    let prefix = format!("{}/proxy", mock_server.uri());
    let client = Client::builder()
        .api_key("1234")
        .send_url(&prefix)
        .api_url(&prefix)
        .build()
        .unwrap();

    assert!(client.send(&test_email()).await.is_ok());
    assert!(client.list_accounts().await.is_ok());
    assert!(
        test_email()
            .send(Some(&prefix), Some("1234"), None)
            .await
            .is_ok()
    );
    assert!(
        Accounts::new()
            .list(Some(&prefix), Some("1234"), None)
            .await
            .is_ok()
    );
    assert!(
        Access::new()
            .list(Some(&prefix), Some("1234"), None, "42", None, None, None)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn full_endpoint_url_is_rejected_before_sending() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sent())
        .expect(0)
        .mount(&mock_server)
        .await;
    let endpoint = format!("{}/api/send", mock_server.uri());
    let batch = BatchEmail::new()
        .from("from@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com"));

    // Used to become `/api/sendapi/batch` and fail with a 404.
    let error = batch
        .send(Some(&endpoint), Some("1234"), None)
        .await
        .unwrap_err()
        .to_string();

    assert!(error.contains("must be a base URL"), "{}", error);
}

// Timeout

#[tokio::test]
async fn timeout_fails_a_slow_request() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(sent().set_delay(Duration::from_secs(5)))
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .timeout(Duration::from_millis(200))
        .build()
        .unwrap();

    let started = std::time::Instant::now();
    let error = client.send(&test_email()).await.unwrap_err().to_string();

    assert_eq!(error, "Failed to send email: request timed out");
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn timeout_longer_than_the_response_succeeds() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(sent().set_delay(Duration::from_millis(100)))
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .timeout(Duration::from_secs(5))
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap();

    assert!(client.send(&test_email()).await.is_ok());
}

// Proxy: the mock server plays the proxy. A plain-HTTP request through a proxy goes to
// the proxy with the target's host, so the mock sees `Host: mailtrap.invalid`, a host
// that can't be reached directly.

#[tokio::test]
async fn proxy_carries_the_request() {
    let proxy = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Host", "mailtrap.invalid"))
        .and(header("Api-Token", "1234"))
        .respond_with(sent())
        .expect(1)
        .mount(&proxy)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url("http://mailtrap.invalid/")
        .proxy(&proxy.uri())
        .build()
        .unwrap();

    assert!(client.send(&test_email()).await.is_ok());
}

#[tokio::test]
async fn proxy_after_no_proxy_wins() {
    let proxy = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/accounts"))
        .and(header("Host", "mailtrap.invalid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&proxy)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .api_url("http://mailtrap.invalid/")
        .no_proxy()
        .proxy(&proxy.uri())
        .build()
        .unwrap();

    assert!(client.list_accounts().await.is_ok());
}

#[tokio::test]
async fn no_proxy_after_proxy_wins() {
    let proxy = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(sent())
        .expect(0)
        .mount(&proxy)
        .await;
    let target = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(sent())
        .expect(1)
        .mount(&target)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&target.uri())
        .proxy(&proxy.uri())
        .no_proxy()
        .build()
        .unwrap();

    assert!(client.send(&test_email()).await.is_ok());
}

// User-Agent on the client

#[tokio::test]
async fn client_user_agent_overrides_global_one() {
    let _guard = lock_user_agent().await;
    set_user_agent("global-app/1.0").unwrap();
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("User-Agent", "client-app/2.0"))
        .respond_with(sent())
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .user_agent("  client-app/2.0  ")
        .build()
        .unwrap();

    assert!(client.send(&test_email()).await.is_ok());
}

#[tokio::test]
async fn client_without_user_agent_uses_global_one_at_request_time() {
    let _guard = lock_user_agent().await;
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("User-Agent", "global-app/1.0"))
        .respond_with(sent())
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .build()
        .unwrap();
    set_user_agent("global-app/1.0").unwrap();

    assert!(client.send(&test_email()).await.is_ok());
}

#[tokio::test]
async fn custom_http_client_still_gets_user_agent_and_credentials() {
    let _guard = lock_user_agent().await;
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("User-Agent", DEFAULT_USER_AGENT))
        .and(header("Api-Token", "1234"))
        .respond_with(sent())
        .expect(1)
        .mount(&mock_server)
        .await;
    let client = Client::builder()
        .api_key("1234")
        .send_url(&mock_server.uri())
        .http_client(reqwest::Client::new())
        .build()
        .unwrap();

    assert!(client.send(&test_email()).await.is_ok());
}
