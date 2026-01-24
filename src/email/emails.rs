//! This module contains the data structures and methods for creating and sending emails
//! using the Mailtrap API.

use anyhow::{Error, Result, anyhow};
use reqwest::{Client, Method, Url};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::{self, Display};

/// Represents an email address with an optional name.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Address {
    /// The name associated with the email address.
    pub name: String,
    /// The email address itself.
    pub email: String,
}

impl Address {
    /// Creates a new empty `Address`.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            email: String::new(),
        }
    }

    /// Converts the `Address` to a string representation.
    ///
    /// If the name is present, returns `"Name" <email@example.com>`.
    /// Otherwise, returns just the email address.
    pub fn to_string(&self) -> String {
        if self.name.is_empty() {
            return self.email.clone();
        }
        format!("\"{}\" <{}>", self.name, self.email)
    }

    /// Creates an `Address` from a string.
    ///
    /// The string can be in the format `"Name" <email@example.com>` or just `email@example.com`.
    pub fn from_string(address: String) -> Result<Self, Error> {
        if address.is_empty() {
            return Err(anyhow!("Empty address"));
        }
        if address.contains('<') {
            let parts = address.splitn(2, '<').collect::<Vec<&str>>();
            if parts.len() == 1 {
                return Ok(Self::new().email(&address));
            }
            let name = parts[0].trim().replace('"', "").to_string();
            let email = parts[1].trim().replace('>', "").to_string();
            return Ok(Self::new().name(&name).email(&email));
        }
        Ok(Self::new().email(&address))
    }

    /// Creates an `Address` from a string slice.
    pub fn from_str(address: &str) -> Result<Self, Error> {
        Self::from_string(address.to_string())
    }

    /// Sets the name field of the `Address`.
    pub fn name(mut self, name: &str) -> Self {
        self.name = name.to_string();
        self
    }

    /// Sets the email field of the `Address`.
    pub fn email(mut self, email: &str) -> Self {
        self.email = email.to_string();
        self
    }
}

impl Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Represents the content type of an email or attachment.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum ContentType {
    /// Plain text content.
    Plain,
    /// HTML content.
    Html,
}

impl ContentType {
    /// Creates a new `ContentType` from a string slice.
    ///
    /// Valid values are "text/plain" and "text/html".
    pub fn new(content_type: &str) -> Result<Self, Error> {
        match content_type {
            "text/plain" => Ok(Self::Plain),
            "text/html" => Ok(Self::Html),
            _ => Err(anyhow!("Invalid content type: {}", content_type)),
        }
    }

    /// Converts the `ContentType` to its string representation.
    pub fn to_string(&self) -> String {
        match self {
            Self::Plain => "text/plain".to_string(),
            Self::Html => "text/html".to_string(),
        }
    }

    /// Creates a new `ContentType` from a `String`.
    pub fn from_string(content_type: String) -> Result<Self, Error> {
        Self::new(&content_type.as_str())
    }

    /// Creates a new `ContentType` from a string slice.
    pub fn from_str(content_type: &str) -> Result<Self, Error> {
        Self::new(content_type)
    }
}

impl Display for ContentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Represents the disposition of an attachment.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum Disposition {
    /// Attachment disposition.
    Attachment,
    /// Inline disposition.
    Inline,
}

impl Disposition {
    /// Creates a new `Disposition` from a string slice.
    ///
    /// Valid values are "attachment" and "inline".
    pub fn new(disposition: &str) -> Result<Self, Error> {
        match disposition {
            "attachment" => Ok(Self::Attachment),
            "inline" => Ok(Self::Inline),
            _ => Err(anyhow!("Invalid disposition: {}", disposition)),
        }
    }

    /// Converts the `Disposition` to its string representation.
    pub fn to_string(&self) -> String {
        match self {
            Self::Attachment => "attachment".to_string(),
            Self::Inline => "inline".to_string(),
        }
    }

    /// Creates a new `Disposition` from a `String`.
    pub fn from_string(disposition: String) -> Result<Self, Error> {
        Self::new(&disposition.as_str())
    }

    /// Creates a new `Disposition` from a string slice.
    pub fn from_str(disposition: &str) -> Result<Self, Error> {
        Self::new(disposition)
    }
}

impl Display for Disposition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Represents an email attachment.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Attachment {
    /// The content of the attachment
    content: Vec<u8>,
    /// The content type of the attachment
    content_type: ContentType,
    /// The filename of the attachment
    filename: String,
    /// The disposition of the attachment
    disposition: Disposition,
    /// The content id of the attachment. Used for inline attachments.
    content_id: Option<Vec<u8>>,
}

impl Attachment {
    /// Creates a new empty `Attachment` with default values.
    ///
    /// Defaults:
    /// - `content_type`: `ContentType::Plain`
    /// - `disposition`: `Disposition::Attachment`
    pub fn new() -> Self {
        Self {
            content: Vec::new(),
            content_type: ContentType::new("text/plain").unwrap(),
            filename: String::new(),
            disposition: Disposition::new("attachment").unwrap(),
            content_id: None,
        }
    }

    /// Sets the content of the attachment.
    pub fn content(mut self, content: Vec<u8>) -> Self {
        self.content = content;
        self
    }

    /// Sets the content type of the attachment.
    pub fn content_type(mut self, content_type: ContentType) -> Self {
        self.content_type = content_type;
        self
    }

    /// Sets the filename of the attachment.
    pub fn filename(mut self, filename: &str) -> Self {
        self.filename = filename.to_string();
        self
    }

    /// Sets the disposition of the attachment.
    pub fn disposition(mut self, disposition: Disposition) -> Self {
        self.disposition = disposition;
        self
    }

    /// Sets the content ID of the attachment (for inline attachments).
    pub fn content_id(mut self, content_id: Option<Vec<u8>>) -> Self {
        self.content_id = content_id;
        self
    }
}

/// Represents an email header key-value pair.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Header {
    key: String,
    value: String,
}

impl Header {
    /// Creates a new empty `Header`.
    pub fn new() -> Self {
        Self {
            key: String::new(),
            value: String::new(),
        }
    }

    /// Creates a `Header` from a string in "Key: Value" format.
    pub fn from_string(header: String) -> Result<Self, Error> {
        if header.is_empty() {
            return Err(anyhow!("Empty header"));
        }
        if !header.contains(':') {
            return Err(anyhow!("Invalid header: {}", header));
        }
        let parts = header.splitn(2, ':').collect::<Vec<&str>>();
        if parts.len() == 1 {
            return Err(anyhow!("Invalid header: {}", header));
        }
        let key = parts[0].trim().to_string();
        let value = parts[1].trim().to_string();
        Ok(Self::new().key(&key).value(&value))
    }

    /// Creates a `Header` from a string slice in "Key: Value" format.
    pub fn from_str(header: &str) -> Result<Self, Error> {
        Self::from_string(header.to_string())
    }

    /// Sets the key of the header.
    pub fn key(mut self, key: &str) -> Self {
        self.key = key.to_string();
        self
    }

    /// Sets the value of the header.
    pub fn value(mut self, value: &str) -> Self {
        self.value = value.to_string();
        self
    }
}

impl Display for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.key, self.value)
    }
}

/// Represents an email message with all its components.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Email {
    from: Address,
    to: Address,
    cc: Vec<Address>,
    bcc: Vec<Address>,
    reply_to: Address,
    attachments: Vec<Attachment>,
    headers: HashMap<String, Header>,
    subject: String,
    html: String,
    text: String,
    category: String,
}

impl Email {
    /// Creates a new empty `Email`.
    pub fn new() -> Self {
        Self {
            from: Address::new(),
            to: Address::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: Address::new(),
            attachments: Vec::new(),
            headers: HashMap::new(),
            subject: String::new(),
            html: String::new(),
            text: String::new(),
            category: String::new(),
        }
    }

    /// Sets the sender address.
    pub fn from(mut self, from: &str) -> Self {
        self.from = Address::from_str(from).unwrap();
        self
    }

    /// Sets the recipient address.
    pub fn to(mut self, to: &str) -> Self {
        self.to = Address::from_str(to).unwrap();
        self
    }

    /// Adds a CC recipient.
    pub fn cc(mut self, cc: &str) -> Self {
        self.cc.push(Address::from_str(cc).unwrap());
        self
    }

    /// Adds a BCC recipient.
    pub fn bcc(mut self, bcc: &str) -> Self {
        self.bcc.push(Address::from_str(bcc).unwrap());
        self
    }

    /// Sets the Reply-To address.
    pub fn reply_to(mut self, reply_to: &str) -> Self {
        self.reply_to = Address::from_str(reply_to).unwrap();
        self
    }

    /// Sets the attachments for the email.
    pub fn attachments(mut self, attachments: Vec<Attachment>) -> Self {
        self.attachments = attachments;
        self
    }

    /// Sets multiple headers from a vector.
    pub fn headers(mut self, headers: Vec<Header>) -> Self {
        for header in headers {
            self.headers.insert(header.key.clone(), header);
        }
        self
    }

    /// Adds a single header.
    pub fn header(mut self, key: &str, value: &str) -> Self {
        self.headers
            .insert(key.to_string(), Header::new().key(key).value(value));
        self
    }

    /// Sets the subject of the email.
    pub fn subject(mut self, subject: &str) -> Self {
        self.subject = subject.to_string();
        self
    }

    /// Sets the HTML content of the email.
    pub fn html(mut self, html: &str) -> Self {
        self.html = html.to_string();
        self
    }

    /// Sets the plain text content of the email.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// Sets the category of the email.
    pub fn category(mut self, category: &str) -> Self {
        self.category = category.to_string();
        self
    }

    /// Sends the email using the Mailtrap API.
    ///
    /// # Arguments
    ///
    /// * `url` - The base URL of the Mailtrap API (e.g., "https://send.api.mailtrap.io/").
    /// * `api_key` - Optional API Token for authentication.
    /// * `bearer_token` - Optional Bearer Token for authentication.
    ///
    /// One of `api_key` or `bearer_token` must be provided.
    ///
    /// # Returns
    ///
    /// Returns `Ok(true)` if the email was sent successfully, or an `Error` if validation failed or the API returned an error.
    pub async fn send(
        &self,
        url: &str,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
    ) -> Result<bool, Error> {
        if url.is_empty() {
            return Err(anyhow!("URL is empty"));
        }

        let url = match Url::parse(url) {
            Ok(url) => url,
            Err(e) => return Err(anyhow!("Invalid URL: {}", e)),
        };

        if api_key.is_none() && bearer_token.is_none() {
            return Err(anyhow!("API key or bearer token is required"));
        }

        if api_key.is_some_and(|key| key.is_empty()) {
            return Err(anyhow!("API key is empty"));
        }

        if bearer_token.is_some_and(|token| token.is_empty()) {
            return Err(anyhow!("Bearer token is empty"));
        }

        if self.to.email.is_empty() {
            return Err(anyhow!("To email is empty"));
        }

        if self.from.email.is_empty() {
            return Err(anyhow!("From email is empty"));
        }

        if self.subject.is_empty() {
            return Err(anyhow!("Subject is empty"));
        }

        if self.text.is_empty() && self.html.is_empty() {
            return Err(anyhow!("Text or HTML is empty"));
        }

        let client = Client::new();
        let mut request = client.request(Method::POST, format!("{}api/send", url));

        if api_key.is_some() {
            request = request.header("Api-Token", api_key.unwrap());
        }

        if bearer_token.is_some() {
            request = request.header("Authorization", format!("Bearer {}", bearer_token.unwrap()));
        }

        let response = match request.json(&self).send().await {
            Ok(response) => response,
            Err(e) => return Err(anyhow!("Failed to send email: {}", e)),
        };

        let status = response.status();

        let body = match response.json::<EmailResponse>().await {
            Ok(body) => body,
            Err(e) => return Err(anyhow!("Failed to parse response: {}", e)),
        };

        if !status.is_success() {
            return Err(anyhow!("Failed to send email: {}", body.errors.join(": ")));
        }

        Ok(body.success)
    }
}

/// Represents the response from the Mailtrap API.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct EmailResponse {
    /// Indicates if the operation was successful.
    success: bool,
    /// List of error messages, if any.
    errors: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{header, method, path},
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
        assert_eq!(attachment.content_type.to_string(), "text/plain");
        assert_eq!(attachment.filename, String::new());
        assert_eq!(attachment.disposition.to_string(), "attachment");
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
        assert_eq!(attachment.content_type.to_string(), "text/html");
    }

    #[test]
    fn attachment_set_filename() {
        let attachment = Attachment::new().filename("test.txt");
        assert_eq!(attachment.filename, "test.txt");
    }

    #[test]
    fn attachment_set_disposition() {
        let attachment = Attachment::new().disposition(Disposition::Inline);
        assert_eq!(attachment.disposition.to_string(), "inline");
    }

    #[test]
    fn attachment_set_content_id() {
        let attachment = Attachment::new().content_id(Some(vec![1, 2, 3]));
        assert_eq!(attachment.content_id, Some(vec![1, 2, 3]));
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
        assert_eq!(email.to.to_string(), "");
        assert_eq!(email.cc.len(), 0);
        assert_eq!(email.bcc.len(), 0);
        assert_eq!(email.reply_to.to_string(), "");
        assert_eq!(email.attachments.len(), 0);
        assert_eq!(email.headers.len(), 0);
        assert_eq!(email.subject, String::new());
        assert_eq!(email.html, String::new());
        let email = Email::new();
        assert_eq!(email.from.to_string(), "");
        assert_eq!(email.to.to_string(), "");
        assert_eq!(email.cc.len(), 0);
        assert_eq!(email.bcc.len(), 0);
        assert_eq!(email.reply_to.to_string(), "");
        assert_eq!(email.attachments.len(), 0);
        assert_eq!(email.headers.len(), 0);
        assert_eq!(email.subject, String::new());
        assert_eq!(email.html, String::new());
        assert_eq!(email.text, String::new());
        assert_eq!(email.category, String::new());
    }

    #[test]
    fn email_set_from() {
        let email = Email::new().from("test@example.com");
        assert_eq!(email.from.to_string(), "test@example.com");
    }

    #[test]
    fn email_set_to() {
        let email = Email::new().to("test@example.com");
        assert_eq!(email.to.to_string(), "test@example.com");
    }

    #[test]
    fn email_set_cc() {
        let email = Email::new().cc("test@example.com");
        assert_eq!(email.cc.len(), 1);
        assert_eq!(email.cc[0].to_string(), "test@example.com");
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
        assert_eq!(email.reply_to.to_string(), "test@example.com");
    }

    #[test]
    fn email_set_attachments() {
        let email = Email::new().attachments(vec![Attachment::new()]);
        assert_eq!(email.attachments.len(), 1);
        assert_eq!(email.attachments[0].content, Vec::<u8>::new());
        assert_eq!(email.attachments[0].content_type.to_string(), "text/plain");
        assert_eq!(email.attachments[0].filename, String::new());
        assert_eq!(email.attachments[0].disposition.to_string(), "attachment");
        assert_eq!(email.attachments[0].content_id, None);
    }

    #[test]
    fn email_set_headers() {
        let email = Email::new().headers(vec![Header::new().key("test").value("test")]);
        assert_eq!(email.headers.len(), 1);
        assert_eq!(email.headers.get("test").unwrap().value, "test");
    }

    #[test]
    fn email_set_header() {
        let email = Email::new().header("test", "test");
        assert_eq!(email.headers.len(), 1);

        let header = email.headers.get("test");
        assert!(header.is_some());

        let header = header.unwrap();
        assert_eq!(header.to_string(), "test: test");
        assert_eq!(header.key, "test");
        assert_eq!(header.value, "test");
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

    #[tokio::test]
    async fn email_send_fails_with_empty_url() {
        let email = Email::new();
        let result = email.send("", None, None).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "URL is empty");
    }

    #[tokio::test]
    async fn email_send_fails_with_empty_to_email() {
        let url = "https://example.com";
        let email = Email::new();
        let result = email.send(url, Some("1234"), None).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "To email is empty");
    }

    #[tokio::test]
    async fn email_send_fails_with_empty_from_email() {
        let url = "https://example.com";
        let email = Email::new().to("test@example.com");
        let result = email.send(url, Some("1234"), None).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "From email is empty");
    }

    #[tokio::test]
    async fn email_send_fails_with_empty_subject() {
        let url = "https://example.com";
        let email = Email::new().from("test@example.com").to("test@example.com");
        let result = email.send(url, Some("1234"), None).await;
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
        let result = email.send(url, Some("1234"), None).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Text or HTML is empty");
    }

    #[tokio::test]
    async fn email_send_fails_with_invalid_url() {
        let url = "invalid";
        let email = Email::new();
        let result = email.send(url, None, None).await;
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
        let result = email.send(url, None, None).await;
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
        let result = email.send(url, Some(""), None).await;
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
        let result = email.send(url, None, Some("")).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().to_string(), "Bearer token is empty");
    }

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
        let response_body = EmailResponse {
            success: true,
            errors: Vec::new(),
        };
        let response_template = ResponseTemplate::new(200).set_body_json(response_body);
        Mock::given(method("POST"))
            .and(path("/api/send"))
            .and(header("Api-Token", "1234"))
            .respond_with(response_template)
            .expect(1)
            .mount(&mock_server)
            .await;
        let result = email.send(url.as_str(), Some("1234"), None).await;
        assert_eq!(result.is_ok(), true);
        assert_eq!(result.unwrap(), true);
    }

    #[tokio::test]
    async fn email_send_succeeds_with_400() {
        let mock_server = MockServer::start().await;
        let url = mock_server.uri();
        let email = setup_email();
        let error_message = "Bad request. Fix errors listed in response before retrying.";
        let response_body = EmailResponse {
            success: false,
            errors: vec![error_message.to_string()],
        };
        let response_template = ResponseTemplate::new(400).set_body_json(response_body);
        Mock::given(method("POST"))
            .and(path("/api/send"))
            .and(header("Api-Token", "1234"))
            .respond_with(response_template)
            .expect(1)
            .mount(&mock_server)
            .await;
        let result = email.send(url.as_str(), Some("1234"), None).await;
        assert_eq!(result.is_err(), true);
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("Failed to send email: {}", error_message)
        );
    }

    #[tokio::test]
    async fn email_send_succeeds_with_401() {
        let mock_server = MockServer::start().await;
        let url = mock_server.uri();
        let email = setup_email();
        let error_message = "Unauthorized. Make sure you are sending correct credentials with the request before retrying.";
        let response_body = EmailResponse {
            success: false,
            errors: vec![error_message.to_string()],
        };
        let response_template = ResponseTemplate::new(401).set_body_json(response_body);
        Mock::given(method("POST"))
            .and(path("/api/send"))
            .and(header("Api-Token", "1234"))
            .respond_with(response_template)
            .expect(1)
            .mount(&mock_server)
            .await;
        let result = email.send(url.as_str(), Some("1234"), None).await;
        assert_eq!(result.is_err(), true);
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("Failed to send email: {}", error_message)
        );
    }

    #[tokio::test]
    async fn email_send_succeeds_with_403() {
        let mock_server = MockServer::start().await;
        let url = mock_server.uri();
        let email = setup_email();
        let error_message = "Forbidden. Make sure domain verification process is completed.";
        let response_body = EmailResponse {
            success: false,
            errors: vec![error_message.to_string()],
        };
        let response_template = ResponseTemplate::new(403).set_body_json(response_body);
        Mock::given(method("POST"))
            .and(path("/api/send"))
            .and(header("Api-Token", "1234"))
            .respond_with(response_template)
            .expect(1)
            .mount(&mock_server)
            .await;
        let result = email.send(url.as_str(), Some("1234"), None).await;
        assert_eq!(result.is_err(), true);
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("Failed to send email: {}", error_message)
        );
    }

    #[tokio::test]
    async fn email_send_succeeds_with_500() {
        let mock_server = MockServer::start().await;
        let url = mock_server.uri();
        let email = setup_email();
        let error_message =
            "Internal error. Mail was not delivered. Retry later or contact support.";
        let response_body = EmailResponse {
            success: false,
            errors: vec![error_message.to_string()],
        };
        let response_template = ResponseTemplate::new(500).set_body_json(response_body);
        Mock::given(method("POST"))
            .and(path("/api/send"))
            .and(header("Api-Token", "1234"))
            .respond_with(response_template)
            .expect(1)
            .mount(&mock_server)
            .await;
        let result = email.send(url.as_str(), Some("1234"), None).await;
        assert_eq!(result.is_err(), true);
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("Failed to send email: {}", error_message)
        );
    }
}
