#[cfg(test)]
use crate::email::emails::{
    Address, Attachment, BatchEmail, BatchEmailInnerResponse, BatchEmailRequest,
    BatchEmailResponse, ContentType, Disposition, Email, EmailResponse, Header,
};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};

#[test]
fn address_new() {
    let address = Address::new();
    assert_eq!(address.name, String::new());
    assert_eq!(address.email, String::new());
}

#[test]
fn address_new_with_empty_string() {
    let address = Address::from_string("".to_string()).unwrap_err();
    assert_eq!(address.to_string(), "Empty address");
}

#[test]
fn address_from_string_with_quoted_name() {
    let address = Address::from_string("\"test\" <test@example.com>".to_string()).unwrap();
    assert_eq!(address.name, "test");
    assert_eq!(address.email, "test@example.com");
}

#[test]
fn address_from_string_without_quoted_name() {
    let address = Address::from_string("test <test@example.com>".to_string()).unwrap();
    assert_eq!(address.name, "test");
    assert_eq!(address.email, "test@example.com");
}

#[test]
fn address_from_str_with_only_email() {
    let address = Address::from_str("test@example.com").unwrap();
    assert_eq!(address.name, String::new());
    assert_eq!(address.email, "test@example.com");
}

#[test]
fn address_from_str_with_wrapped_email() {
    let address = Address::from_str("<test@example.com>").unwrap();
    assert_eq!(address.name, String::new());
    assert_eq!(address.email, "test@example.com");
}

#[test]
fn address_to_string_with_name() {
    let address = Address::new().name("test").email("test@example.com");
    assert_eq!(address.to_string(), "\"test\" <test@example.com>");
}

#[test]
fn address_to_string_without_name() {
    let address = Address::new().email("test@example.com");
    assert_eq!(address.to_string(), "test@example.com");
}

#[test]
fn content_type_new() {
    let content_type = ContentType::new("text/plain").unwrap();
    assert_eq!(content_type.to_string(), "text/plain");
}

#[test]
fn content_type_new_with_invalid_content_type() {
    let result = ContentType::new("invalid");
    assert!(result.is_err());
}

#[test]
fn content_type_from_string() {
    let content_type = ContentType::from_string("text/plain".to_string()).unwrap();
    assert_eq!(content_type.to_string(), "text/plain");
}

#[test]
fn content_type_from_str() {
    let content_type = ContentType::from_str("text/plain").unwrap();
    assert_eq!(content_type.to_string(), "text/plain");
}

#[test]
fn content_type_to_string() {
    let content_type = ContentType::Plain;
    assert_eq!(content_type.to_string(), "text/plain");
}

#[test]
fn disposition_new() {
    let disposition = Disposition::new("attachment").unwrap();
    assert_eq!(disposition.to_string(), "attachment");
}

#[test]
fn disposition_new_with_invalid_disposition() {
    let result = Disposition::new("invalid");
    assert!(result.is_err());
}

#[test]
fn disposition_from_string() {
    let disposition = Disposition::from_string("attachment".to_string()).unwrap();
    assert_eq!(disposition.to_string(), "attachment");
}

#[test]
fn disposition_from_str() {
    let disposition = Disposition::from_str("attachment").unwrap();
    assert_eq!(disposition.to_string(), "attachment");
}

#[test]
fn attachment_new() {
    let attachment = Attachment::new();
    assert_eq!(attachment.content, Vec::<u8>::new());
    assert_eq!(attachment.content_type, None);
    assert_eq!(attachment.filename, String::new());
    assert_eq!(attachment.disposition, None);
    assert_eq!(attachment.content_id, None);
}

#[test]
fn attachment_set_content() {
    let attachment = Attachment::new().content(vec![1, 2, 3]);
    assert_eq!(attachment.content, vec![1, 2, 3]);
}

#[test]
fn attachment_set_content_type() {
    let attachment = Attachment::new().content_type(ContentType::Html);
    assert_eq!(attachment.content_type, Some(ContentType::Html));
}

#[test]
fn attachment_set_filename() {
    let attachment = Attachment::new().filename("test.txt");
    assert_eq!(attachment.filename, "test.txt");
}

#[test]
fn attachment_set_disposition() {
    let attachment = Attachment::new().disposition(Disposition::Inline);
    assert_eq!(attachment.disposition, Some(Disposition::Inline));
}

#[test]
fn attachment_set_content_id() {
    let attachment = Attachment::new().content_id("logo");
    assert_eq!(attachment.content_id, Some("logo".to_string()));
}

#[test]
fn attachment_serializes_to_api_shape() {
    let attachment = Attachment::new()
        .content(b"Hello".to_vec())
        .filename("hello.txt")
        .content_type(ContentType::Plain)
        .disposition(Disposition::Attachment);
    assert_eq!(
        serde_json::to_value(&attachment).unwrap(),
        json!({
            "content": "SGVsbG8=",
            "type": "text/plain",
            "filename": "hello.txt",
            "disposition": "attachment"
        })
    );
}

#[test]
fn attachment_serializes_inline_with_content_id() {
    let attachment = Attachment::new()
        .content(b"img".to_vec())
        .filename("logo.png")
        .content_type(ContentType::new("image/png").unwrap())
        .disposition(Disposition::Inline)
        .content_id("logo");
    let json = serde_json::to_value(&attachment).unwrap();
    assert_eq!(json["type"], "image/png");
    assert_eq!(json["disposition"], "inline");
    assert_eq!(json["content_id"], "logo");
}

#[test]
fn attachment_omits_unset_optional_fields() {
    let attachment = Attachment::new().content(b"x".to_vec()).filename("x.bin");
    assert_eq!(
        serde_json::to_value(&attachment).unwrap(),
        json!({ "content": "eA==", "filename": "x.bin" })
    );
}

#[test]
fn content_type_accepts_any_mime_type() {
    assert_eq!(
        ContentType::new("application/pdf").unwrap().to_string(),
        "application/pdf"
    );
    assert!(ContentType::new("application/").is_err());
}

#[test]
fn header_new() {
    let header = Header::new();
    assert_eq!(header.key, String::new());
    assert_eq!(header.value, String::new());
}

#[test]
fn header_from_string() {
    let header = Header::from_string("test: test".to_string()).unwrap();
    assert_eq!(header.key, "test");
    assert_eq!(header.value, "test");
}

#[test]
fn header_from_str() {
    let header = Header::from_str("test: test").unwrap();
    assert_eq!(header.key, "test");
    assert_eq!(header.value, "test");
}

#[test]
fn header_to_string() {
    let header = Header::new().key("test").value("test");
    assert_eq!(header.to_string(), "test: test");
}

#[test]
fn header_from_string_with_invalid_header() {
    let result = Header::from_string("test".to_string());
    assert!(result.is_err());
}

#[test]
fn header_from_str_with_invalid_header() {
    let result = Header::from_str("test");
    assert!(result.is_err());
}

#[test]
fn header_to_string_with_key_and_value() {
    let header = Header::new().key("test").value("test");
    assert_eq!(header.to_string(), "test: test");
}

#[test]
fn header_to_string_without_key() {
    let header = Header::new().value("test");
    assert_eq!(header.to_string(), ": test");
}

#[test]
fn header_from_string_with_only_value() {
    let result = Header::from_string("test".to_string());
    assert!(result.is_err());
}

#[test]
fn email_new_with_empty_email() {
    let email = Email::new();
    assert_eq!(email.from.to_string(), "");
    assert_eq!(email.to.len(), 0);
    assert_eq!(email.cc.len(), 0);
    assert_eq!(email.bcc.len(), 0);
    assert!(email.reply_to.is_none());
    assert_eq!(email.attachments.len(), 0);
    assert_eq!(email.headers.len(), 0);
    assert_eq!(email.subject, String::new());
    assert_eq!(email.html, String::new());
    let email = Email::new();
    assert_eq!(email.from.to_string(), "");
    assert_eq!(email.to.len(), 0);
    assert_eq!(email.cc.len(), 0);
    assert_eq!(email.bcc.len(), 0);
    assert!(email.reply_to.is_none());
    assert_eq!(email.attachments.len(), 0);
    assert_eq!(email.headers.len(), 0);
    assert_eq!(email.subject, String::new());
    assert_eq!(email.html, String::new());
    assert_eq!(email.text, String::new());
    assert_eq!(email.category, String::new());
    assert_eq!(email.custom_variables.len(), 0);
    assert_eq!(email.template_uuid, String::new());
    assert_eq!(email.template_variables.len(), 0);
}

#[test]
fn email_set_from() {
    let email = Email::new().from("test@example.com");
    assert_eq!(email.from.to_string(), "test@example.com");
}

#[test]
fn email_set_tos() {
    let email = Email::new().tos(vec!["test@example.com"]);
    assert_eq!(email.to.len(), 1);
    assert_eq!(email.to[0].to_string(), "test@example.com");
}

#[test]
fn email_set_to() {
    let email = Email::new().to("test@example.com");
    assert_eq!(email.to.len(), 1);
    assert_eq!(email.to[0].to_string(), "test@example.com");
}

#[test]
fn email_set_ccs() {
    let email = Email::new().ccs(vec!["test@example.com"]);
    assert_eq!(email.cc.len(), 1);
    assert_eq!(email.cc[0].to_string(), "test@example.com");
}

#[test]
fn email_set_cc() {
    let email = Email::new().cc("test@example.com");
    assert_eq!(email.cc.len(), 1);
    assert_eq!(email.cc[0].to_string(), "test@example.com");
}

#[test]
fn email_set_bccs() {
    let email = Email::new().bccs(vec!["test@example.com"]);
    assert_eq!(email.bcc.len(), 1);
    assert_eq!(email.bcc[0].to_string(), "test@example.com");
}

#[test]
fn email_set_bcc() {
    let email = Email::new().bcc("test@example.com");
    assert_eq!(email.bcc.len(), 1);
    assert_eq!(email.bcc[0].to_string(), "test@example.com");
}

#[test]
fn email_set_reply_to() {
    let email = Email::new().reply_to("test@example.com");
    assert_eq!(email.reply_to.unwrap().to_string(), "test@example.com");
}

#[test]
fn email_set_attachments() {
    let email = Email::new().attachments(vec![Attachment::new()]);
    assert_eq!(email.attachments.len(), 1);
    assert_eq!(email.attachments[0].content, Vec::<u8>::new());
    assert_eq!(email.attachments[0].content_type, None);
    assert_eq!(email.attachments[0].filename, String::new());
    assert_eq!(email.attachments[0].disposition, None);
    assert_eq!(email.attachments[0].content_id, None);
}

#[test]
fn email_set_headers() {
    let email = Email::new().headers(vec![Header::new().key("test").value("test")]);
    assert_eq!(email.headers.len(), 1);
    assert_eq!(email.headers.get("test").unwrap(), "test");
}

#[test]
fn email_set_header() {
    let email = Email::new().header("test", "test");
    assert_eq!(email.headers.len(), 1);

    let header = email.headers.get("test");
    assert!(header.is_some());
    assert_eq!(header, Some(&"test".to_string()));
}

#[test]
fn email_serializes_headers_as_string_map() {
    let email = Email::new().header("X-Test", "test");
    let json = serde_json::to_value(&email).unwrap();
    assert_eq!(json["headers"], json!({ "X-Test": "test" }));
}

#[test]
fn email_omits_empty_headers() {
    let json = serde_json::to_value(&Email::new()).unwrap();
    assert!(json.get("headers").is_none());
}

#[test]
fn email_serializes_only_set_fields() {
    let email = Email::new()
        .from("from@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t");
    let json = serde_json::to_value(&email).unwrap();
    assert_eq!(
        json,
        json!({
            "from": { "email": "from@example.com" },
            "to": [{ "email": "to@example.com" }],
            "subject": "s",
            "text": "t"
        })
    );
}

#[test]
fn address_serializes_name_when_set() {
    let email = Email::new().from("\"Sender\" <from@example.com>");
    let json = serde_json::to_value(&email).unwrap();
    assert_eq!(
        json["from"],
        json!({ "name": "Sender", "email": "from@example.com" })
    );
}

#[test]
fn email_set_text() {
    let email = Email::new().text("test text");
    assert_eq!(email.text, "test text");
}

#[test]
fn email_set_category() {
    let email = Email::new().category("test category");
    assert_eq!(email.category, "test category");
}

#[test]
fn email_set_custom_variables() {
    let email = Email::new().custom_variables(vec![("a", "1"), ("b", "2")]);

    assert_eq!(email.custom_variables.len(), 2);
    assert_eq!(email.custom_variables.get("b").unwrap(), "2");
}

#[test]
fn email_set_custom_variable() {
    let email = Email::new().custom_variable("user_id", "42");

    assert_eq!(email.custom_variables.get("user_id").unwrap(), "42");
}

#[test]
fn email_set_template_uuid() {
    let email = Email::new().template_uuid("test template uuid");

    assert_eq!(email.template_uuid, "test template uuid");
}

#[test]
fn email_set_template_variables() {
    let email = Email::new().template_variables(vec![("a", "1"), ("b", "2")]);

    assert_eq!(email.template_variables.len(), 2);
    assert_eq!(email.template_variables.get("a").unwrap(), "1");
}

#[test]
fn email_set_template_variable() {
    let email = Email::new().template_variable("name", "Alice");

    assert_eq!(email.template_variables.get("name").unwrap(), "Alice");
}

fn setup_template_email() -> Email {
    Email::new()
        .from("from@example.com")
        .to("to@example.com")
        .template_uuid("test template uuid")
        .template_variable("name", "Alice")
}

#[test]
fn email_serializes_template_fields() {
    let json = serde_json::to_value(&setup_template_email()).unwrap();

    assert_eq!(
        json,
        json!({
            "from": { "email": "from@example.com" },
            "to": [{ "email": "to@example.com" }],
            "template_uuid": "test template uuid",
            "template_variables": { "name": "Alice" }
        })
    );
}

#[test]
fn email_serializes_custom_variables() {
    let email = setup_template_email().custom_variable("user_id", "42");
    let json = serde_json::to_value(&email).unwrap();

    assert_eq!(json["custom_variables"], json!({ "user_id": "42" }));
}

#[tokio::test]
async fn email_send_fails_with_template_and_subject() {
    let email = setup_template_email().subject("own subject");

    assert_eq!(
        email_validation_error(email).await,
        "'subject' is not allowed with 'template_uuid'"
    );
}

#[tokio::test]
async fn email_send_fails_with_template_and_category() {
    let email = setup_template_email().category("test category");

    assert_eq!(
        email_validation_error(email).await,
        "'category' is not allowed with 'template_uuid'"
    );
}

#[tokio::test]
async fn email_send_succeeds_with_template() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(body_json(json!({
            "from": { "email": "from@example.com" },
            "to": [{ "email": "to@example.com" }],
            "template_uuid": "test template uuid",
            "template_variables": { "name": "Alice" },
            "custom_variables": { "user_id": "42" }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "message_ids": ["id-1"]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;
    let email = setup_template_email().custom_variable("user_id", "42");
    let result = email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert_eq!(result.unwrap().message_ids, vec!["id-1"]);
}

#[tokio::test]
async fn email_send_fails_with_empty_url() {
    let email = Email::new();
    let result = email.send(Some(""), None, None).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "URL is empty");
}

#[tokio::test]
async fn email_send_fails_without_recipients() {
    let url = "https://example.com";
    let email = Email::new();
    let result = email.send(Some(url), Some("1234"), None).await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "'to', 'cc' or 'bcc' address is required"
    );
}

async fn email_validation_error(email: Email) -> String {
    email
        .send(Some("https://example.com"), Some("1234"), None)
        .await
        .unwrap_err()
        .to_string()
}

#[tokio::test]
async fn email_send_fails_with_empty_to_email() {
    let mut email = Email::new().from("test@example.com").subject("s").text("t");
    email.to.push(Address::new());
    assert_eq!(email_validation_error(email).await, "To email is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_cc_email() {
    let mut email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t");
    email.cc.push(Address::new());
    assert_eq!(email_validation_error(email).await, "CC email is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_bcc_email() {
    let mut email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t");
    email.bcc.push(Address::new());
    assert_eq!(email_validation_error(email).await, "BCC email is empty");
}

#[test]
fn email_serializes_without_to_when_empty() {
    let email = Email::new().from("from@example.com").bcc("bcc@example.com");
    let json = serde_json::to_value(&email).unwrap();
    assert!(json.get("to").is_none());
    assert_eq!(json["bcc"], json!([{ "email": "bcc@example.com" }]));
}

#[tokio::test]
async fn email_send_succeeds_with_only_bcc() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(body_json(json!({
            "from": { "email": "from@example.com" },
            "bcc": [{ "email": "bcc@example.com" }],
            "subject": "test subject",
            "text": "test text"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "message_ids": ["id-1"]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;
    let email = Email::new()
        .from("from@example.com")
        .bcc("bcc@example.com")
        .subject("test subject")
        .text("test text");
    let result = email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;
    assert_eq!(result.unwrap().message_ids, vec!["id-1"]);
}

#[tokio::test]
async fn email_send_fails_with_empty_from_email() {
    let url = "https://example.com";
    let email = Email::new().to("test@example.com");
    let result = email.send(Some(url), Some("1234"), None).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "From email is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_subject() {
    let url = "https://example.com";
    let email = Email::new().from("test@example.com").to("test@example.com");
    let result = email.send(Some(url), Some("1234"), None).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "Subject is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_text_and_html() {
    let url = "https://example.com";
    let email = Email::new()
        .from("test@example.com")
        .to("test@example.com")
        .subject("test subject");
    let result = email.send(Some(url), Some("1234"), None).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "Text or HTML is empty");
}

#[tokio::test]
async fn email_send_fails_with_invalid_url() {
    let url = "invalid";
    let email = Email::new();
    let result = email.send(Some(url), None, None).await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "Invalid URL: relative URL without a base"
    );
}

#[tokio::test]
async fn email_send_fails_with_no_api_key_or_bearer_token() {
    let url = "https://example.com";
    let email = Email::new()
        .from("test@example.com")
        .to("test@example.com")
        .subject("test subject")
        .text("test text");
    let result = email.send(Some(url), None, None).await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "API key or bearer token is required"
    );
}

#[tokio::test]
async fn email_send_fails_with_empty_api_key() {
    let url = "https://example.com";
    let email = Email::new()
        .from("test@example.com")
        .to("test@example.com")
        .subject("test subject")
        .text("test text");
    let result = email.send(Some(url), Some(""), None).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "API key is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_bearer_token() {
    let url = "https://example.com";
    let email = Email::new()
        .from("test@example.com")
        .to("test@example.com")
        .subject("test subject")
        .text("test text");
    let result = email.send(Some(url), None, Some("")).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "Bearer token is empty");
}

#[cfg(test)]
fn setup_email() -> Email {
    Email::new()
        .from("test@example.com")
        .to("test@example.com")
        .subject("test subject")
        .text("test text")
}

#[tokio::test]
async fn email_send_succeeds_with_200() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let email = setup_email();
    let response_body = json!({
        "success": true,
        "message_ids": ["0c7fd939-02cf-11ed-88c2-0a58a9feac02"]
    });
    let response_template = ResponseTemplate::new(200).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;

    let result = email.send(Some(url.as_str()), Some("1234"), None).await;
    let response = result.unwrap();

    assert!(response.success);
    assert_eq!(
        response.message_ids,
        vec!["0c7fd939-02cf-11ed-88c2-0a58a9feac02"]
    );
}

#[tokio::test]
async fn email_send_fails_with_400() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let email = setup_email();
    let error_message = "Bad request. Fix errors listed in response before retrying.";
    let response_body = json!({
        "success": false,
        "errors": [error_message]
    });
    let response_template = ResponseTemplate::new(400).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = email.send(Some(url.as_str()), Some("1234"), None).await;
    assert_eq!(result.is_err(), true);
    assert_eq!(
        result.unwrap_err().to_string(),
        format!("Failed to send email: {}", error_message)
    );
}

#[tokio::test]
async fn email_send_fails_with_401() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let email = setup_email();
    let error_message = "Unauthorized. Make sure you are sending correct credentials with the request before retrying.";
    let response_body = json!({
        "success": false,
        "errors": [error_message]
    });
    let response_template = ResponseTemplate::new(401).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = email.send(Some(url.as_str()), Some("1234"), None).await;
    assert_eq!(result.is_err(), true);
    assert_eq!(
        result.unwrap_err().to_string(),
        format!("Failed to send email: {}", error_message)
    );
}

#[tokio::test]
async fn email_send_fails_with_403() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let email = setup_email();
    let error_message = "Forbidden. Make sure domain verification process is completed.";
    let response_body = json!({
        "success": false,
        "errors": [error_message]
    });
    let response_template = ResponseTemplate::new(403).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = email.send(Some(url.as_str()), Some("1234"), None).await;
    assert_eq!(result.is_err(), true);
    assert_eq!(
        result.unwrap_err().to_string(),
        format!("Failed to send email: {}", error_message)
    );
}

#[tokio::test]
async fn email_send_fails_with_500() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let email = setup_email();
    let error_message = "Internal error. Mail was not delivered. Retry later or contact support.";
    let response_body = json!({
        "success": false,
        "errors": [error_message]
    });
    let response_template = ResponseTemplate::new(500).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = email.send(Some(url.as_str()), Some("1234"), None).await;
    assert_eq!(result.is_err(), true);
    assert_eq!(
        result.unwrap_err().to_string(),
        format!("Failed to send email: {}", error_message)
    );
}

#[test]
fn batch_email_new() {
    let batch_email = BatchEmail::new();
    assert!(batch_email.base.from.is_none());
    assert!(batch_email.base.reply_to.is_none());
    assert_eq!(batch_email.base.subject, String::new());
    assert_eq!(batch_email.base.html, String::new());
    assert_eq!(batch_email.base.text, String::new());
    assert_eq!(batch_email.base.attachments.len(), 0);
    assert_eq!(batch_email.base.headers.len(), 0);
    assert_eq!(batch_email.base.category, String::new());
    assert_eq!(batch_email.base.custom_variables.len(), 0);
    assert_eq!(batch_email.base.template_uuid, String::new());
    assert_eq!(batch_email.base.template_variables.len(), 0);
    assert_eq!(batch_email.requests.len(), 0);
}

#[test]
fn batch_email_set_from() {
    let batch_email = BatchEmail::new().from("test@example.com");
    assert_eq!(
        batch_email.base.from.unwrap().to_string(),
        "test@example.com"
    );
}

#[test]
fn batch_email_set_reply_to() {
    let batch_email = BatchEmail::new().reply_to("test@example.com");
    assert_eq!(
        batch_email.base.reply_to.unwrap().to_string(),
        "test@example.com"
    );
}

#[test]
fn batch_email_set_subject() {
    let batch_email = BatchEmail::new().subject("test subject");
    assert_eq!(batch_email.base.subject, "test subject");
}

#[test]
fn batch_email_set_html() {
    let batch_email = BatchEmail::new().html("test html");
    assert_eq!(batch_email.base.html, "test html");
}

#[test]
fn batch_email_set_text() {
    let batch_email = BatchEmail::new().text("test text");
    assert_eq!(batch_email.base.text, "test text");
}

#[test]
fn batch_email_set_attachments() {
    let batch_email = BatchEmail::new().attachments(vec![Attachment::new()]);
    assert_eq!(batch_email.base.attachments.len(), 1);
}

#[test]
fn batch_email_set_attachment() {
    let batch_email = BatchEmail::new().attachment(Attachment::new());
    assert_eq!(batch_email.base.attachments.len(), 1);
}

#[test]
fn batch_email_set_headers() {
    let batch_email = BatchEmail::new().headers(vec![Header::new().key("test").value("test")]);
    assert_eq!(batch_email.base.headers.len(), 1);
    assert_eq!(batch_email.base.headers.get("test").unwrap(), "test");
}

#[test]
fn batch_email_set_header() {
    let batch_email = BatchEmail::new().header("test", "test");
    assert_eq!(batch_email.base.headers.len(), 1);
}

#[test]
fn batch_email_omits_empty_headers() {
    let batch_email = BatchEmail::new().from("from@example.com");
    let json = serde_json::to_value(&batch_email).unwrap();
    assert!(json["base"].get("headers").is_none());
}

#[test]
fn batch_email_omits_empty_base() {
    let batch_email = BatchEmail::new().request(BatchEmailRequest::new().to("to@example.com"));
    let json = serde_json::to_value(&batch_email).unwrap();
    assert_eq!(
        json,
        json!({ "requests": [{ "to": [{ "email": "to@example.com" }] }] })
    );
}

#[test]
fn batch_email_nests_shared_fields_under_base() {
    let batch_email = BatchEmail::new()
        .from("from@example.com")
        .subject("shared subject")
        .text("shared text")
        .request(BatchEmailRequest::new().to("to@example.com"));
    let json = serde_json::to_value(&batch_email).unwrap();
    assert_eq!(
        json,
        json!({
            "base": {
                "from": { "email": "from@example.com" },
                "subject": "shared subject",
                "text": "shared text"
            },
            "requests": [{ "to": [{ "email": "to@example.com" }] }]
        })
    );
}

#[test]
fn batch_email_serializes_only_set_fields() {
    let batch_email = BatchEmail::new()
        .from("from@example.com")
        .request(BatchEmailRequest::new().to("to@example.com"));
    let json = serde_json::to_value(&batch_email).unwrap();
    assert_eq!(
        json,
        json!({
            "base": { "from": { "email": "from@example.com" } },
            "requests": [{ "to": [{ "email": "to@example.com" }] }]
        })
    );
}

#[test]
fn batch_email_set_custom_variables() {
    let batch_email = BatchEmail::new().custom_variables(vec![("test", "test")]);
    assert_eq!(batch_email.base.custom_variables.len(), 1);
}

#[test]
fn batch_email_set_custom_variable() {
    let batch_email = BatchEmail::new().custom_variable("test", "test");
    assert_eq!(batch_email.base.custom_variables.len(), 1);
}

#[test]
fn batch_email_set_template_uuid() {
    let batch_email = BatchEmail::new().template_uuid("test");
    assert_eq!(batch_email.base.template_uuid, "test");
}

#[test]
fn batch_email_set_template_variables() {
    let batch_email = BatchEmail::new().template_variables(vec![("test", "test")]);
    assert_eq!(batch_email.base.template_variables.len(), 1);
}

#[test]
fn batch_email_set_template_variable() {
    let batch_email = BatchEmail::new().template_variable("test", "test");
    assert_eq!(batch_email.base.template_variables.len(), 1);
}

#[test]
fn batch_email_set_requests() {
    let batch_email = BatchEmail::new().requests(vec![BatchEmailRequest::new()]);
    assert_eq!(batch_email.requests.len(), 1);
}

#[test]
fn batch_email_set_request() {
    let batch_email = BatchEmail::new().request(BatchEmailRequest::new());
    assert_eq!(batch_email.requests.len(), 1);
}

#[test]
fn batch_request_new() {
    let batch_request = BatchEmailRequest::new();
    assert!(batch_request.from.is_none());
    assert_eq!(batch_request.to.len(), 0);
    assert_eq!(batch_request.cc.len(), 0);
    assert_eq!(batch_request.bcc.len(), 0);
    assert!(batch_request.reply_to.is_none());
    assert_eq!(batch_request.subject, String::new());
}

#[test]
fn batch_request_set_from() {
    let batch_request = BatchEmailRequest::new().from("test@example.com");
    assert_eq!(batch_request.from.unwrap().to_string(), "test@example.com");
}

#[test]
fn batch_request_set_tos() {
    let batch_request = BatchEmailRequest::new().tos(vec!["test@example.com"]);
    assert_eq!(batch_request.to.len(), 1);
}

#[test]
fn batch_request_set_to() {
    let batch_request = BatchEmailRequest::new().to("test@example.com");
    assert_eq!(batch_request.to.len(), 1);
}

#[test]
fn batch_request_set_ccs() {
    let batch_request = BatchEmailRequest::new().ccs(vec!["test@example.com"]);
    assert_eq!(batch_request.cc.len(), 1);
}

#[test]
fn batch_request_set_cc() {
    let batch_request = BatchEmailRequest::new().cc("test@example.com");
    assert_eq!(batch_request.cc.len(), 1);
}

#[test]
fn batch_request_set_bccs() {
    let batch_request = BatchEmailRequest::new().bccs(vec!["test@example.com"]);
    assert_eq!(batch_request.bcc.len(), 1);
}

#[test]
fn batch_request_set_bcc() {
    let batch_request = BatchEmailRequest::new().bcc("test@example.com");
    assert_eq!(batch_request.bcc.len(), 1);
}

#[test]
fn batch_request_set_reply_to() {
    let batch_request = BatchEmailRequest::new().reply_to("test@example.com");
    assert_eq!(
        batch_request.reply_to.unwrap().to_string(),
        "test@example.com"
    );
}

#[test]
fn batch_request_set_subject() {
    let batch_request = BatchEmailRequest::new().subject("test subject");
    assert_eq!(batch_request.subject, "test subject");
}

#[test]
fn batch_request_set_html() {
    let batch_request = BatchEmailRequest::new().html("test html");
    assert_eq!(batch_request.html, "test html");
}

#[test]
fn batch_request_set_text() {
    let batch_request = BatchEmailRequest::new().text("test text");
    assert_eq!(batch_request.text, "test text");
}

#[test]
fn batch_request_set_attachments() {
    let batch_request = BatchEmailRequest::new().attachments(vec![Attachment::new()]);
    assert_eq!(batch_request.attachments.len(), 1);
}

#[test]
fn batch_request_set_attachment() {
    let batch_request = BatchEmailRequest::new().attachment(Attachment::new());
    assert_eq!(batch_request.attachments.len(), 1);
}

#[test]
fn batch_request_set_headers() {
    let batch_request =
        BatchEmailRequest::new().headers(vec![Header::new().key("test").value("test")]);
    assert_eq!(batch_request.headers.len(), 1);
    assert_eq!(batch_request.headers.get("test").unwrap(), "test");
}

#[test]
fn batch_request_set_header() {
    let batch_request = BatchEmailRequest::new().header("test", "test");
    assert_eq!(batch_request.headers.len(), 1);
}

#[test]
fn batch_request_serializes_headers_as_string_map() {
    let batch_request = BatchEmailRequest::new().header("X-Test", "test");
    let json = serde_json::to_value(&batch_request).unwrap();
    assert_eq!(json["headers"], json!({ "X-Test": "test" }));
}

#[test]
fn batch_request_omits_empty_headers() {
    let json = serde_json::to_value(&BatchEmailRequest::new()).unwrap();
    assert!(json.get("headers").is_none());
}

#[test]
fn batch_request_serializes_only_set_fields() {
    let batch_request = BatchEmailRequest::new()
        .from("from@example.com")
        .to("to@example.com");
    let json = serde_json::to_value(&batch_request).unwrap();
    assert_eq!(
        json,
        json!({
            "from": { "email": "from@example.com" },
            "to": [{ "email": "to@example.com" }]
        })
    );
}

#[test]
fn batch_request_set_category() {
    let batch_request = BatchEmailRequest::new().category("test category");
    assert_eq!(batch_request.category, "test category");
}

#[test]
fn batch_request_set_custom_variables() {
    let batch_request = BatchEmailRequest::new().custom_variables(vec![("test", "test")]);
    assert_eq!(batch_request.custom_variables.len(), 1);
}

#[test]
fn batch_request_set_custom_variable() {
    let batch_request = BatchEmailRequest::new().custom_variable("test", "test");
    assert_eq!(batch_request.custom_variables.len(), 1);
}

#[test]
fn batch_request_set_template_uuid() {
    let batch_request = BatchEmailRequest::new().template_uuid("test");
    assert_eq!(batch_request.template_uuid, "test");
}

#[test]
fn batch_request_set_template_variables() {
    let batch_request = BatchEmailRequest::new().template_variables(vec![("test", "test")]);
    assert_eq!(batch_request.template_variables.len(), 1);
}

#[test]
fn batch_request_set_template_variable() {
    let batch_request = BatchEmailRequest::new().template_variable("test", "test");
    assert_eq!(batch_request.template_variables.len(), 1);
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_url() {
    let batch_email = BatchEmail::new();
    let result = batch_email.send(Some(""), None, None).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "URL is empty");
}

#[tokio::test]
async fn batch_email_send_fails_with_no_token_and_bearer_token() {
    let batch_email = BatchEmail::new();
    let result = batch_email
        .send(Some("https://example.com"), None, None)
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "API key or bearer token is required"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_token() {
    let batch_email = BatchEmail::new();
    let result = batch_email
        .send(Some("https://example.com"), Some(""), None)
        .await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "API key is empty");
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_bearer_token() {
    let batch_email = BatchEmail::new();
    let result = batch_email
        .send(Some("https://example.com"), None, Some(""))
        .await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "Bearer token is empty");
}

async fn batch_validation_error(batch_email: BatchEmail) -> String {
    batch_email
        .send(Some("https://example.com"), Some("1234"), None)
        .await
        .unwrap_err()
        .to_string()
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_requests() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text");
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Requests are empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_too_many_requests() {
    let requests = (0..501)
        .map(|_| BatchEmailRequest::new().to("to@example.com"))
        .collect();
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text")
        .requests(requests);
    assert_eq!(
        batch_validation_error(batch_email).await,
        "A batch can have at most 500 requests"
    );
}

#[tokio::test]
async fn batch_email_send_fails_without_any_from() {
    let batch_email = BatchEmail::new()
        .subject("test subject")
        .text("test text")
        .request(BatchEmailRequest::new().to("to@example.com"));
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: From email is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_without_request_recipients() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text")
        .request(BatchEmailRequest::new());
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: 'to', 'cc' or 'bcc' address is required"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_request_bcc_email() {
    let mut request = BatchEmailRequest::new().to("to@example.com");
    request.bcc.push(Address::new());
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text")
        .request(request);
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: BCC email is empty"
    );
}

#[test]
fn batch_request_serializes_without_to_when_empty() {
    let request = BatchEmailRequest::new().cc("cc@example.com");
    let json = serde_json::to_value(&request).unwrap();
    assert_eq!(json, json!({ "cc": [{ "email": "cc@example.com" }] }));
}

#[tokio::test]
async fn batch_email_send_succeeds_with_only_cc() {
    let mock_server = MockServer::start().await;
    mount_batch_success(
        &mock_server,
        json!({
            "base": {
                "from": { "email": "from@example.com" },
                "subject": "test subject",
                "text": "test text"
            },
            "requests": [{ "cc": [{ "email": "cc@example.com" }] }]
        }),
    )
    .await;
    let batch_email = BatchEmail::new()
        .from("from@example.com")
        .subject("test subject")
        .text("test text")
        .request(BatchEmailRequest::new().cc("cc@example.com"));
    let result = batch_email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;
    assert!(result.unwrap().all_sent());
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_base_reply_to() {
    let mut batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text")
        .request(BatchEmailRequest::new().to("to@example.com"));
    batch_email.base.reply_to = Some(Address::new());
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Base: Reply-to email is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_without_any_subject() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .text("test text")
        .request(BatchEmailRequest::new().to("to@example.com"));
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: Subject is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_without_any_text_or_html() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .request(
            BatchEmailRequest::new()
                .to("one@example.com")
                .text("own text"),
        )
        .request(BatchEmailRequest::new().to("two@example.com"));
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 1: Text or HTML is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_template_and_subject() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .template_uuid("test template uuid")
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .subject("test subject"),
        );
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: 'subject' is not allowed with 'template_uuid'"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_template_and_base_category() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .category("test category")
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .template_uuid("test template uuid"),
        );
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: 'category' is not allowed with 'template_uuid'"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_base_attachment_filename() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text")
        .attachment(Attachment::new().content(b"x".to_vec()))
        .request(BatchEmailRequest::new().to("to@example.com"));

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Base: Attachment filename is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_request_attachment_content() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("test subject")
        .text("test text")
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .attachment(Attachment::new().filename("x.txt")),
        );

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: Attachment content is empty"
    );
}

async fn mount_batch_success(mock_server: &MockServer, expected_body: serde_json::Value) {
    let response_body = json!({
        "success": true,
        "responses": [{ "success": true, "message_ids": ["id-1"] }]
    });
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(body_json(expected_body))
        .respond_with(ResponseTemplate::new(200).set_body_json(response_body))
        .expect(1)
        .mount(mock_server)
        .await;
}

#[tokio::test]
async fn batch_email_send_uses_base_for_shared_fields() {
    let mock_server = MockServer::start().await;
    mount_batch_success(
        &mock_server,
        json!({
            "base": {
                "from": { "email": "from@example.com" },
                "subject": "shared subject",
                "text": "shared text"
            },
            "requests": [
                { "to": [{ "email": "one@example.com" }] },
                { "to": [{ "email": "two@example.com" }], "subject": "own subject" }
            ]
        }),
    )
    .await;
    let batch_email = BatchEmail::new()
        .from("from@example.com")
        .subject("shared subject")
        .text("shared text")
        .request(BatchEmailRequest::new().to("one@example.com"))
        .request(
            BatchEmailRequest::new()
                .to("two@example.com")
                .subject("own subject"),
        );
    let result = batch_email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;
    assert!(result.unwrap().all_sent());
}

#[tokio::test]
async fn batch_email_send_succeeds_with_template_in_base() {
    let mock_server = MockServer::start().await;
    mount_batch_success(
        &mock_server,
        json!({
            "base": {
                "from": { "email": "from@example.com" },
                "template_uuid": "test template uuid"
            },
            "requests": [{
                "to": [{ "email": "to@example.com" }],
                "template_variables": { "user_name": "Alice" }
            }]
        }),
    )
    .await;
    let batch_email = BatchEmail::new()
        .from("from@example.com")
        .template_uuid("test template uuid")
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .template_variable("user_name", "Alice"),
        );
    let result = batch_email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;
    assert!(result.unwrap().all_sent());
}

#[tokio::test]
async fn batch_email_send_uses_request_from_without_base() {
    let mock_server = MockServer::start().await;
    mount_batch_success(
        &mock_server,
        json!({
            "requests": [{
                "from": { "email": "from@example.com" },
                "to": [{ "email": "to@example.com" }],
                "subject": "own subject",
                "html": "<p>own html</p>"
            }]
        }),
    )
    .await;
    let batch_email = BatchEmail::new().request(
        BatchEmailRequest::new()
            .from("from@example.com")
            .to("to@example.com")
            .subject("own subject")
            .html("<p>own html</p>"),
    );
    let result = batch_email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;
    assert!(result.unwrap().all_sent());
}

#[tokio::test]
async fn batch_email_send_reports_partial_failure() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "responses": [
                { "success": true, "message_ids": ["id-1"] },
                { "success": false, "errors": ["'to' address is invalid"] }
            ]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let batch_email = BatchEmail::new()
        .from("from@example.com")
        .subject("test subject")
        .text("test text")
        .request(BatchEmailRequest::new().to("one@example.com"))
        .request(BatchEmailRequest::new().to("not-an-email"));
    let response = batch_email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await
        .unwrap();
    let failures: Vec<_> = response.failures().collect();

    assert!(!response.all_sent());
    assert_eq!(response.responses[0].message_ids, vec!["id-1"]);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].0, 1);
    assert_eq!(failures[0].1.errors, vec!["'to' address is invalid"]);
}

#[tokio::test]
async fn batch_email_send_fails_when_success_is_false() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": false,
            "errors": ["test error"]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = setup_batch_email()
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert_eq!(
        result.unwrap_err().to_string(),
        "Failed to send batch email: test error"
    );
}

#[test]
fn batch_response_all_sent() {
    let mut response = BatchEmailResponse::new();

    assert!(!response.all_sent());

    response.success = true;
    assert!(response.all_sent());

    response.responses.push(BatchEmailInnerResponse::new());
    assert!(!response.all_sent());
    assert_eq!(response.failures().count(), 1);
}

fn setup_batch_email() -> BatchEmail {
    BatchEmail::new()
        .from("test@example.com")
        .reply_to("test@example.com")
        .subject("test subject")
        .text("test text")
        .category("test category")
        .requests(vec![
            BatchEmailRequest::new()
                .to("test@example.com")
                .html("test html"),
        ])
}

#[tokio::test]
async fn batch_email_send_succeeds_with_200() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let batch_email = setup_batch_email();
    let response_body = json!({
        "success": true,
        "responses": [
            { "success": true, "message_ids": ["test template uuid"] }
        ]
    });
    let response_template = ResponseTemplate::new(200).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = batch_email
        .send(Some(url.as_str()), Some("1234"), None)
        .await;
    assert!(result.unwrap().all_sent());
}

#[tokio::test]
async fn batch_email_send_fails_with_400() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let batch_email = setup_batch_email();
    let response_body = json!({
        "success": false,
        "errors": ["test error"]
    });
    let response_template = ResponseTemplate::new(400).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = batch_email
        .send(Some(url.as_str()), Some("1234"), None)
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "Failed to send batch email: test error"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_401() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let batch_email = setup_batch_email();
    let response_body = json!({
        "success": false,
        "errors": ["test error"]
    });
    let response_template = ResponseTemplate::new(401).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = batch_email
        .send(Some(url.as_str()), Some("1234"), None)
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "Failed to send batch email: test error"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_500() {
    let mock_server = MockServer::start().await;
    let url = mock_server.uri();
    let batch_email = setup_batch_email();
    let response_body = json!({
        "success": false,
        "errors": ["test error"]
    });
    let response_template = ResponseTemplate::new(500).set_body_json(response_body);
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(header("Api-Token", "1234"))
        .respond_with(response_template)
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = batch_email
        .send(Some(url.as_str()), Some("1234"), None)
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().to_string(),
        "Failed to send batch email: test error"
    );
}

fn many_addresses(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("user{}@example.com", i)).collect()
}

fn as_strs(addresses: &[String]) -> Vec<&str> {
    addresses.iter().map(String::as_str).collect()
}

async fn mount_send_success(mock_server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "success": true, "message_ids": ["id-1"] })),
        )
        .expect(1)
        .mount(mock_server)
        .await;
}

#[tokio::test]
async fn email_send_fails_with_too_many_to_addresses() {
    let to = many_addresses(1001);
    let email = Email::new()
        .from("test@example.com")
        .tos(as_strs(&to))
        .subject("s")
        .text("t");

    assert_eq!(
        email_validation_error(email).await,
        "Too many 'to' addresses (at most 1000)"
    );
}

#[tokio::test]
async fn email_send_fails_with_too_many_cc_addresses() {
    let cc = many_addresses(1001);
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .ccs(as_strs(&cc))
        .subject("s")
        .text("t");

    assert_eq!(
        email_validation_error(email).await,
        "Too many 'cc' addresses (at most 1000)"
    );
}

#[tokio::test]
async fn email_send_fails_with_too_many_bcc_addresses() {
    let bcc = many_addresses(1001);
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .bccs(as_strs(&bcc))
        .subject("s")
        .text("t");

    assert_eq!(
        email_validation_error(email).await,
        "Too many 'bcc' addresses (at most 1000)"
    );
}

#[tokio::test]
async fn email_send_succeeds_with_1000_addresses_in_each_field() {
    let mock_server = MockServer::start().await;
    mount_send_success(&mock_server).await;

    let addresses = many_addresses(1000);
    let email = Email::new()
        .from("test@example.com")
        .tos(as_strs(&addresses))
        .ccs(as_strs(&addresses))
        .bccs(as_strs(&addresses))
        .subject("s")
        .text("t");
    let result = email
        .send(Some(&format!("{}/", mock_server.uri())), Some("1234"), None)
        .await;

    assert!(result.is_ok(), "{:?}", result);
}

#[tokio::test]
async fn email_send_fails_with_category_over_255_characters() {
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
        .category(&"a".repeat(256));

    assert_eq!(
        email_validation_error(email).await,
        "category must be shorter than 256 characters"
    );
}

#[tokio::test]
async fn email_send_succeeds_with_255_character_category() {
    // 255 two-byte characters: the limit counts characters, not bytes.
    let mock_server = MockServer::start().await;
    mount_send_success(&mock_server).await;

    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
        .category(&"é".repeat(255));
    let result = email
        .send(Some(&format!("{}/", mock_server.uri())), Some("1234"), None)
        .await;

    assert!(result.is_ok(), "{:?}", result);
}

#[tokio::test]
async fn batch_email_send_fails_with_too_many_request_cc_addresses() {
    let cc = many_addresses(1001);
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("s")
        .text("t")
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .ccs(as_strs(&cc)),
        );

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: Too many 'cc' addresses (at most 1000)"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_base_category_over_255_characters() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("s")
        .text("t")
        .category(&"a".repeat(256))
        .request(BatchEmailRequest::new().to("to@example.com"));

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: category must be shorter than 256 characters"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_request_category_over_255_characters() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com"))
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .category(&"a".repeat(256)),
        );

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 1: category must be shorter than 256 characters"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_payload_over_50_mb() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&mock_server)
        .await;

    // 40 MiB of content is about 53 MiB once base64-encoded.
    let attachment = Attachment::new()
        .filename("big.bin")
        .content(vec![0u8; 40 * 1024 * 1024]);
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("s")
        .text("t")
        .request(
            BatchEmailRequest::new()
                .to("to@example.com")
                .attachment(attachment),
        );
    let error = batch_email
        .send(Some(&format!("{}/", mock_server.uri())), Some("1234"), None)
        .await
        .unwrap_err()
        .to_string();

    assert!(error.starts_with("Batch payload is "), "{}", error);
    assert!(
        error.ends_with(" bytes, more than the 50 MB limit"),
        "{}",
        error
    );
}

#[tokio::test]
async fn email_send_fails_with_empty_attachment_filename() {
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
        .attachments(vec![Attachment::new().content(b"x".to_vec())]);

    assert_eq!(
        email_validation_error(email).await,
        "Attachment filename is empty"
    );
}

#[tokio::test]
async fn email_send_fails_with_empty_attachment_content() {
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .subject("s")
        .text("t")
        .attachments(vec![Attachment::new().filename("x.txt")]);

    assert_eq!(
        email_validation_error(email).await,
        "Attachment content is empty"
    );
}

#[tokio::test]
async fn email_send_fails_when_success_is_false() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": false,
            "errors": ["something went wrong"]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let result = setup_email()
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert_eq!(
        result.unwrap_err().to_string(),
        "Failed to send email: something went wrong"
    );
}

#[tokio::test]
async fn email_send_returns_one_message_id_per_recipient() {
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "message_ids": ["id-to", "id-bcc"]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;

    let email = setup_email().bcc("bcc@example.com");
    let response = email
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await
        .unwrap();

    assert_eq!(
        response,
        EmailResponse {
            success: true,
            message_ids: vec!["id-to".to_string(), "id-bcc".to_string()],
            errors: vec![],
        }
    );
}

#[test]
fn address_from_string_with_whitespace_only() {
    assert!(Address::from_str("   ").is_err());
}

#[test]
fn address_from_string_trims_whitespace() {
    let address = Address::from_str("  \"Name\"  <  test@example.com >  ").unwrap();

    assert_eq!(address.name, "Name");
    assert_eq!(address.email, "test@example.com");
}

#[test]
fn email_builders_with_empty_address_do_not_panic() {
    let email = Email::new()
        .from("")
        .to("")
        .tos(vec![""])
        .cc("")
        .ccs(vec![""])
        .bcc("")
        .bccs(vec![""])
        .reply_to("");

    assert_eq!(email.from, Address::new());
    assert_eq!(email.to, vec![Address::new(), Address::new()]);
    assert_eq!(email.cc, vec![Address::new(), Address::new()]);
    assert_eq!(email.bcc, vec![Address::new(), Address::new()]);
    assert_eq!(email.reply_to, Some(Address::new()));
}

#[test]
fn batch_builders_with_empty_address_do_not_panic() {
    let batch_email = BatchEmail::new().from(" ").reply_to("").request(
        BatchEmailRequest::new()
            .from("")
            .to("")
            .tos(vec![""])
            .cc("")
            .ccs(vec![""])
            .bcc("")
            .bccs(vec![""])
            .reply_to(""),
    );

    assert_eq!(batch_email.base.from, Some(Address::new()));
    assert_eq!(batch_email.base.reply_to, Some(Address::new()));

    let request = &batch_email.requests[0];
    assert_eq!(request.from, Some(Address::new()));
    assert_eq!(request.to, vec![Address::new(), Address::new()]);
    assert_eq!(request.cc, vec![Address::new(), Address::new()]);
    assert_eq!(request.bcc, vec![Address::new(), Address::new()]);
    assert_eq!(request.reply_to, Some(Address::new()));
}

#[tokio::test]
async fn email_send_fails_with_empty_to_string() {
    let email = Email::new()
        .from("test@example.com")
        .to("")
        .subject("s")
        .text("t");

    assert_eq!(email_validation_error(email).await, "To email is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_from_string() {
    let email = Email::new()
        .from("")
        .to("to@example.com")
        .subject("s")
        .text("t");

    assert_eq!(email_validation_error(email).await, "From email is empty");
}

#[tokio::test]
async fn email_send_fails_with_whitespace_cc_string() {
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .cc("  ")
        .subject("s")
        .text("t");
    assert_eq!(email_validation_error(email).await, "CC email is empty");
}

#[tokio::test]
async fn email_send_fails_with_empty_reply_to_email() {
    let email = Email::new()
        .from("test@example.com")
        .to("to@example.com")
        .reply_to("")
        .subject("s")
        .text("t");

    assert_eq!(
        email_validation_error(email).await,
        "Reply-to email is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_from_string() {
    let batch_email = BatchEmail::new()
        .from("")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com"));
    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: From email is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_request_to_string() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to(""));

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: To email is empty"
    );
}

#[tokio::test]
async fn batch_email_send_fails_with_empty_request_reply_to_string() {
    let batch_email = BatchEmail::new()
        .from("test@example.com")
        .subject("s")
        .text("t")
        .request(BatchEmailRequest::new().to("to@example.com").reply_to(""));

    assert_eq!(
        batch_validation_error(batch_email).await,
        "Request 0: Reply-to email is empty"
    );
}

#[tokio::test]
async fn email_send_sends_default_user_agent() {
    let _guard = crate::http::client::test_lock::lock_user_agent().await;
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/send"))
        .and(header("User-Agent", crate::DEFAULT_USER_AGENT))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "success": true, "message_ids": ["id-1"] })),
        )
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = setup_email()
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert!(result.is_ok(), "{:?}", result);
}

#[tokio::test]
async fn batch_email_send_sends_default_user_agent() {
    let _guard = crate::http::client::test_lock::lock_user_agent().await;
    let mock_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/batch"))
        .and(header("User-Agent", crate::DEFAULT_USER_AGENT))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "responses": [{ "success": true, "message_ids": ["id-1"] }]
        })))
        .expect(1)
        .mount(&mock_server)
        .await;
    let result = setup_batch_email()
        .send(Some(mock_server.uri().as_str()), Some("1234"), None)
        .await;

    assert!(result.unwrap().all_sent());
}
