//! This module contains the data structures and methods for creating and sending emails
//! using the Mailtrap API.

use crate::error::errors::{Error, Result, invalid};
use crate::http::client::{Client, RawResponse, endpoint, read_response};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::{self, Display};

/// Represents an email address with an optional name.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq)]
pub struct Address {
    /// The name associated with the email address.
    #[serde(default, skip_serializing_if = "String::is_empty")]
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
    /// Surrounding whitespace is ignored, so an empty or whitespace-only string is an error.
    pub fn from_string(address: String) -> Result<Self, Error> {
        let address = address.trim();
        if address.is_empty() {
            return Err(invalid!("Empty address"));
        }
        if address.contains('<') {
            let parts = address.splitn(2, '<').collect::<Vec<&str>>();
            if parts.len() == 1 {
                return Ok(Self::new().email(address));
            }
            let name = parts[0].replace('"', "");
            let email = parts[1].replace('>', "");
            return Ok(Self::new().name(name.trim()).email(email.trim()));
        }
        Ok(Self::new().email(address))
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

/// Parses an address for a builder. An address that can't be parsed (an empty or
/// whitespace-only string) becomes an empty `Address` instead of a panic, and `send`
/// reports it, such as `To email is empty`.
fn parse_address(address: &str) -> Address {
    Address::from_str(address).unwrap_or_default()
}

mod base64_content {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(s).map_err(serde::de::Error::custom)
    }
}

/// Represents the content type of an email or attachment.
#[derive(Debug, PartialEq)]
pub enum ContentType {
    /// Plain text content.
    Plain,
    /// HTML content.
    Html,
    /// Any other MIME type, e.g. "image/png" or "application/pdf".
    Other(String),
}

impl ContentType {
    /// Creates a new `ContentType` from a string slice.
    ///
    /// Valid values are "text/plain" and "text/html".
    pub fn new(content_type: &str) -> Result<Self, Error> {
        match content_type {
            "text/plain" => Ok(Self::Plain),
            "text/html" => Ok(Self::Html),
            t if t
                .split_once("/")
                .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) =>
            {
                Ok(Self::Other(t.to_string()))
            }
            _ => Err(invalid!("Invalid content type: {}", content_type)),
        }
    }

    /// Converts the `ContentType` to its string representation.
    pub fn to_string(&self) -> String {
        match self {
            Self::Plain => "text/plain".to_string(),
            Self::Html => "text/html".to_string(),
            Self::Other(t) => t.clone(),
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

impl Serialize for ContentType {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ContentType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::new(&s).map_err(serde::de::Error::custom)
    }
}

/// Represents the disposition of an attachment.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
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
            _ => Err(invalid!("Invalid disposition: {}", disposition)),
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
    #[serde(with = "base64_content")]
    pub content: Vec<u8>,
    /// The content type of the attachment
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<ContentType>,
    /// The filename of the attachment
    pub filename: String,
    /// The disposition of the attachment
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<Disposition>,
    /// The content id of the attachment. Used for inline attachments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_id: Option<String>,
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
            content_type: None,
            filename: String::new(),
            disposition: None,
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
        self.content_type = Some(content_type);
        self
    }

    /// Sets the filename of the attachment.
    pub fn filename(mut self, filename: &str) -> Self {
        self.filename = filename.to_string();
        self
    }

    /// Sets the disposition of the attachment.
    pub fn disposition(mut self, disposition: Disposition) -> Self {
        self.disposition = Some(disposition);
        self
    }

    /// Sets the content ID of the attachment (for inline attachments).
    pub fn content_id(mut self, content_id: &str) -> Self {
        self.content_id = Some(content_id.to_string());
        self
    }
}

/// Represents an email header key-value pair.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Header {
    pub key: String,
    pub value: String,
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
            return Err(invalid!("Empty header"));
        }
        if !header.contains(':') {
            return Err(invalid!("Invalid header: {}", header));
        }
        let parts = header.splitn(2, ':').collect::<Vec<&str>>();
        if parts.len() == 1 {
            return Err(invalid!("Invalid header: {}", header));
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
    pub from: Address,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cc: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bcc: Vec<Address>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub html: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub custom_variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_uuid: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub template_variables: HashMap<String, String>,
}

impl Email {
    /// Creates a new empty `Email`.
    pub fn new() -> Self {
        Self {
            from: Address::new(),
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: None,
            attachments: Vec::new(),
            headers: HashMap::new(),
            subject: String::new(),
            html: String::new(),
            text: String::new(),
            category: String::new(),
            custom_variables: HashMap::new(),
            template_uuid: String::new(),
            template_variables: HashMap::new(),
        }
    }

    /// Sets the sender address.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn from(mut self, from: &str) -> Self {
        self.from = parse_address(from);
        self
    }

    /// Adds multiple recipients.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn tos(mut self, tos: Vec<&str>) -> Self {
        for to in tos {
            self.to.push(parse_address(to));
        }
        self
    }

    /// Adds the recipient.
    ///
    /// The API accepts at most 1000 addresses in `to`.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn to(mut self, to: &str) -> Self {
        self.to.push(parse_address(to));
        self
    }

    /// Adds multiple CC recipients.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn ccs(mut self, ccs: Vec<&str>) -> Self {
        for cc in ccs {
            self.cc.push(parse_address(cc));
        }
        self
    }

    /// Adds a CC recipient.
    ///
    /// The API accepts at most 1000 addresses in `cc`.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn cc(mut self, cc: &str) -> Self {
        self.cc.push(parse_address(cc));
        self
    }

    /// Adds multiple BCC recipients.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn bccs(mut self, bccs: Vec<&str>) -> Self {
        for bcc in bccs {
            self.bcc.push(parse_address(bcc));
        }
        self
    }

    /// Adds a BCC recipient.
    ///
    /// The API accepts at most 1000 addresses in `bcc`.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn bcc(mut self, bcc: &str) -> Self {
        self.bcc.push(parse_address(bcc));
        self
    }

    /// Sets the Reply-To address.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn reply_to(mut self, reply_to: &str) -> Self {
        self.reply_to = Some(parse_address(reply_to));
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
            self.headers.insert(header.key, header.value);
        }
        self
    }

    /// Adds a single header.
    pub fn header(mut self, key: &str, value: &str) -> Self {
        self.headers.insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the subject of the email.
    ///
    /// Not allowed when the email uses a template (`template_uuid`): the template
    /// provides it, and the API rejects the email.
    pub fn subject(mut self, subject: &str) -> Self {
        self.subject = subject.to_string();
        self
    }

    /// Sets the HTML content of the email.
    ///
    /// Not allowed when the email uses a template (`template_uuid`): the template
    /// provides it, and the API rejects the email.
    pub fn html(mut self, html: &str) -> Self {
        self.html = html.to_string();
        self
    }

    /// Sets the plain text content of the email.
    ///
    /// Not allowed when the email uses a template (`template_uuid`): the template
    /// provides it, and the API rejects the email.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// Sets the category of the email.
    ///
    /// Not allowed when the email uses a template (`template_uuid`): the template
    /// provides it, and the API rejects the email.
    ///
    /// At most 255 characters.
    pub fn category(mut self, category: &str) -> Self {
        self.category = category.to_string();
        self
    }

    /// Sets custom variables for the email.
    pub fn custom_variables(mut self, custom_variables: Vec<(&str, &str)>) -> Self {
        for (key, value) in custom_variables {
            self.custom_variables
                .insert(key.to_string(), value.to_string());
        }
        self
    }

    /// Adds a single custom variable.
    pub fn custom_variable(mut self, key: &str, value: &str) -> Self {
        self.custom_variables
            .insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the template UUID to use.
    ///
    /// The template provides the subject, text, HTML and category, so the API
    /// rejects an email that also sets any of them.
    pub fn template_uuid(mut self, template_uuid: &str) -> Self {
        self.template_uuid = template_uuid.to_string();
        self
    }

    /// Sets template variables.
    pub fn template_variables(mut self, template_variables: Vec<(&str, &str)>) -> Self {
        for (key, value) in template_variables {
            self.template_variables
                .insert(key.to_string(), value.to_string());
        }
        self
    }

    /// Adds a single template variable.
    pub fn template_variable(mut self, key: &str, value: &str) -> Self {
        self.template_variables
            .insert(key.to_string(), value.to_string());
        self
    }

    /// Sends the email using the Mailtrap API.
    ///
    /// # Arguments
    ///
    /// * `url` - Optional base URL of the Mailtrap API (e.g., `"https://send.api.mailtrap.io/"`). If not provided, the default URL ([`DEFAULT_SEND_URL`](crate::DEFAULT_SEND_URL), the transactional stream) will be used; pass [`DEFAULT_BULK_URL`](crate::DEFAULT_BULK_URL) for the bulk stream, or [`Region::send_url`](crate::Region::send_url) and [`Region::bulk_url`](crate::Region::bulk_url) for the EU region. It must be a base URL, not an endpoint: see [`ClientBuilder::send_url`](crate::ClientBuilder::send_url).
    /// * `api_key` - Optional API token, sent in the `Api-Token` header.
    /// * `bearer_token` - Optional API token (the same token), sent as `Authorization: Bearer`.
    ///
    /// Exactly one of `api_key` or `bearer_token` must be provided: both is an error.
    ///
    /// Builds a [`Client`] for this call, sharing one connection pool with the other
    /// per-call functions, with the default timeouts. To change them or set a proxy, build a `Client` once and call [`Client::send`](crate::Client::send).
    ///
    /// # Returns
    ///
    /// Returns the API's [`EmailResponse`], with one message ID per recipient in
    /// `message_ids`, or an `Error` if validation failed or the API rejected the email.
    pub async fn send(
        &self,
        url: Option<&str>,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
    ) -> Result<EmailResponse, Error> {
        let client = Client::from_args(url, None, api_key, bearer_token)?;
        client.send(self).await
    }

    /// Checks the email against the API's rules before it's sent.
    fn validate(&self) -> Result<(), Error> {
        check_recipients(&self.to, &self.cc, &self.bcc).map_err(|e| invalid!("{}", e))?;

        if self.from.email.is_empty() {
            return Err(invalid!("From email is empty"));
        }

        if self.reply_to.as_ref().is_some_and(|a| a.email.is_empty()) {
            return Err(invalid!("Reply-to email is empty"));
        }

        check_content(
            &self.template_uuid,
            &self.subject,
            &self.text,
            &self.html,
            &self.category,
        )
        .map_err(|e| invalid!("{}", e))?;

        check_attachments(&self.attachments).map_err(|e| invalid!("{}", e))?;

        Ok(())
    }
}

impl Client {
    /// Sends an email to `api/send` on the client's send URL, or on its bulk URL after
    /// [`ClientBuilder::bulk`](crate::ClientBuilder::bulk).
    ///
    /// # Returns
    ///
    /// Returns the API's [`EmailResponse`], with one message ID per recipient in
    /// `message_ids`, or an `Error` if validation failed, the request failed or timed
    /// out, or the API rejected the email.
    pub async fn send(&self, email: &Email) -> Result<EmailResponse, Error> {
        email.validate()?;

        let url = endpoint(self.sending_url(), &["api", "send"])?;
        let response = self
            .request(Method::POST, url)
            .json(email)
            .send()
            .await
            .map_err(|e| Error::request("Failed to send email", e))?;

        let raw = read_response(response, "Failed to send email").await?;
        send_result(raw, "Failed to send email", |body: &EmailResponse| {
            (body.success, body.errors.clone())
        })
    }

    /// Sends a batch to `api/batch` on the client's send URL, or on its bulk URL after
    /// [`ClientBuilder::bulk`](crate::ClientBuilder::bulk).
    ///
    /// # Returns
    ///
    /// Returns the API's [`BatchEmailResponse`] when the batch was accepted, or an `Error`
    /// if validation failed, the request failed or timed out, or the API rejected the
    /// whole batch.
    ///
    /// An accepted batch can still contain failed messages: the API answers HTTP 200 and
    /// reports each message's result in `responses`, in the order of `requests`. Check
    /// [`BatchEmailResponse::all_sent`] or [`BatchEmailResponse::failures`]. Don't retry the
    /// whole batch on a partial failure: the other messages were already sent.
    ///
    /// The API accepts at most 500 requests and a 50 MB payload, attachments included
    /// (base64 makes them about a third larger). A larger batch is rejected before it's sent.
    pub async fn send_batch(&self, batch: &BatchEmail) -> Result<BatchEmailResponse, Error> {
        batch.validate()?;

        // Serialize once, so the size can be checked before anything is uploaded.
        let body = serde_json::to_vec(batch)
            .map_err(|e| invalid!("Failed to serialize batch email: {}", e))?;
        if body.len() > MAX_BATCH_BYTES {
            return Err(invalid!(
                "Batch payload is {} bytes, more than the 50 MB limit",
                body.len()
            ));
        }

        let url = endpoint(self.sending_url(), &["api", "batch"])?;
        let response = self
            .request(Method::POST, url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await
            .map_err(|e| Error::request("Failed to send batch email", e))?;

        let raw = read_response(response, "Failed to send batch email").await?;
        send_result(
            raw,
            "Failed to send batch email",
            |body: &BatchEmailResponse| (body.success, body.errors.clone()),
        )
    }
}

/// Turns a send or batch response into its body, or an [`Error::Api`] when the status
/// is a failure or the body says `"success": false`. A failure body that isn't JSON
/// (such as a 502 HTML page) is reported with the status and the raw body.
fn send_result<T: DeserializeOwned>(
    raw: RawResponse,
    context: &str,
    outcome: impl FnOnce(&T) -> (bool, Vec<String>),
) -> Result<T> {
    match raw.json::<T>() {
        Ok(body) => {
            let (success, errors) = outcome(&body);
            if raw.status.is_success() && success {
                Ok(body)
            } else {
                Err(raw.api_error(context, errors))
            }
        }
        Err(_) if !raw.status.is_success() => Err(raw.api_error(context, Vec::new())),
        Err(e) => Err(e),
    }
}

/// Represents the response from the Mailtrap API to a single email.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct EmailResponse {
    /// Indicates if the operation was successful.
    pub success: bool,
    /// IDs of the sent messages, one per recipient (to, cc and bcc), present on success.
    #[serde(default)]
    pub message_ids: Vec<String>,
    /// Error messages (present on failure).
    #[serde(default)]
    pub errors: Vec<String>,
}

/// Represents a request for a single email within a batch.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct BatchEmailRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cc: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bcc: Vec<Address>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Address>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub html: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub custom_variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_uuid: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub template_variables: HashMap<String, String>,
}

impl BatchEmailRequest {
    /// Creates a new empty `BatchEmailRequest`.
    pub fn new() -> Self {
        Self {
            from: None,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: None,
            subject: String::new(),
            html: String::new(),
            text: String::new(),
            attachments: Vec::new(),
            headers: HashMap::new(),
            category: String::new(),
            custom_variables: HashMap::new(),
            template_uuid: String::new(),
            template_variables: HashMap::new(),
        }
    }

    /// Sets the sender address for this request, overriding the batch's.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn from(mut self, from: &str) -> Self {
        self.from = Some(parse_address(from));
        self
    }

    /// Adds multiple recipients for this request.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn tos(mut self, tos: Vec<&str>) -> Self {
        for to in tos {
            self.to.push(parse_address(to));
        }
        self
    }

    /// Adds the recipient address for this request.
    ///
    /// The API accepts at most 1000 addresses in `to`.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn to(mut self, to: &str) -> Self {
        self.to.push(parse_address(to));
        self
    }

    /// Adds multiple CC recipients.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn ccs(mut self, ccs: Vec<&str>) -> Self {
        for cc in ccs {
            self.cc.push(parse_address(cc));
        }
        self
    }

    /// Adds a single CC recipient.
    ///
    /// The API accepts at most 1000 addresses in `cc`.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn cc(mut self, cc: &str) -> Self {
        self.cc.push(parse_address(cc));
        self
    }

    /// Adds multiple BCC recipients.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn bccs(mut self, bccs: Vec<&str>) -> Self {
        for bcc in bccs {
            self.bcc.push(parse_address(bcc));
        }
        self
    }

    /// Adds a single BCC recipient.
    ///
    /// The API accepts at most 1000 addresses in `bcc`.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn bcc(mut self, bcc: &str) -> Self {
        self.bcc.push(parse_address(bcc));
        self
    }

    /// Sets the Reply-To address.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn reply_to(mut self, reply_to: &str) -> Self {
        self.reply_to = Some(parse_address(reply_to));
        self
    }

    /// Sets the subject of the email.
    ///
    /// Not allowed when this request or the batch uses a template (`template_uuid`):
    /// the template provides it, and the API rejects the message.
    pub fn subject(mut self, subject: &str) -> Self {
        self.subject = subject.to_string();
        self
    }

    /// Sets the HTML content of the email.
    ///
    /// Not allowed when this request or the batch uses a template (`template_uuid`):
    /// the template provides it, and the API rejects the message.
    pub fn html(mut self, html: &str) -> Self {
        self.html = html.to_string();
        self
    }

    /// Sets the plain text content of the email.
    ///
    /// Not allowed when this request or the batch uses a template (`template_uuid`):
    /// the template provides it, and the API rejects the message.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// Sets the attachments for the email.
    pub fn attachments(mut self, attachments: Vec<Attachment>) -> Self {
        self.attachments = attachments;
        self
    }

    /// Adds a single attachment.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Sets multiple headers.
    pub fn headers(mut self, headers: Vec<Header>) -> Self {
        for header in headers {
            self.headers.insert(header.key, header.value);
        }
        self
    }

    /// Adds a single header.
    pub fn header(mut self, key: &str, value: &str) -> Self {
        self.headers.insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the category of the email.
    ///
    /// Not allowed when this request or the batch uses a template (`template_uuid`):
    /// the template provides it, and the API rejects the message.
    ///
    /// At most 255 characters.
    pub fn category(mut self, category: &str) -> Self {
        self.category = category.to_string();
        self
    }

    /// Sets custom variables for the email.
    pub fn custom_variables(mut self, custom_variables: Vec<(&str, &str)>) -> Self {
        for (key, value) in custom_variables {
            self.custom_variables
                .insert(key.to_string(), value.to_string().to_string());
        }
        self
    }

    /// Adds a single custom variable.
    pub fn custom_variable(mut self, key: &str, value: &str) -> Self {
        self.custom_variables
            .insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the template UUID to use.
    ///
    /// The template provides the subject, text, HTML and category, so the API
    /// rejects a message that also sets any of them, on the request or the batch.
    pub fn template_uuid(mut self, template_uuid: &str) -> Self {
        self.template_uuid = template_uuid.to_string();
        self
    }

    /// Sets template variables.
    pub fn template_variables(mut self, template_variables: Vec<(&str, &str)>) -> Self {
        for (key, value) in template_variables {
            self.template_variables
                .insert(key.to_string(), value.to_string().to_string());
        }
        self
    }

    /// Adds a single template variable.
    pub fn template_variable(mut self, key: &str, value: &str) -> Self {
        self.template_variables
            .insert(key.to_string(), value.to_string());
        self
    }
}

/// The most requests the API accepts in one batch.
const MAX_BATCH_REQUESTS: usize = 500;

/// The most addresses the API accepts in each of to, cc and bcc.
const MAX_RECIPIENTS: usize = 1000;

/// The longest category the API accepts, in characters.
const MAX_CATEGORY_CHARS: usize = 255;

/// The largest batch payload the API accepts, attachments included (50 MB).
const MAX_BATCH_BYTES: usize = 50 * 1024 * 1024;

/// Returns the request's own value, or the base's when the request leaves it empty.
fn own_or_base<'a>(own: &'a str, base: &'a str) -> &'a str {
    if own.is_empty() { base } else { own }
}

/// Rejects attachments without a filename or content (both required by the API).
fn check_attachments(attachments: &[Attachment]) -> Result<(), &'static str> {
    if attachments.iter().any(|a| a.filename.is_empty()) {
        return Err("Attachment filename is empty");
    }

    if attachments.iter().any(|a| a.content.is_empty()) {
        return Err("Attachment content is empty");
    }

    Ok(())
}

/// Checks recipients the way the API does: at least one of to, cc or bcc,
/// at most 1000 addresses in each, and no address without an email.
fn check_recipients(to: &[Address], cc: &[Address], bcc: &[Address]) -> Result<(), &'static str> {
    if to.is_empty() && cc.is_empty() && bcc.is_empty() {
        return Err("'to', 'cc' or 'bcc' address is required");
    }
    if to.len() > MAX_RECIPIENTS {
        return Err("Too many 'to' addresses (at most 1000)");
    }
    if cc.len() > MAX_RECIPIENTS {
        return Err("Too many 'cc' addresses (at most 1000)");
    }
    if bcc.len() > MAX_RECIPIENTS {
        return Err("Too many 'bcc' addresses (at most 1000)");
    }
    if to.iter().any(|a| a.email.is_empty()) {
        return Err("To email is empty");
    }
    if cc.iter().any(|a| a.email.is_empty()) {
        return Err("CC email is empty");
    }
    if bcc.iter().any(|a| a.email.is_empty()) {
        return Err("BCC email is empty");
    }
    Ok(())
}

/// Checks the message content the way the API does: a template provides the subject,
/// text, HTML and category, so none of them may be set with one; without a template,
/// a subject and text or HTML are required, and the category is at most 255 characters.
fn check_content(
    template: &str,
    subject: &str,
    text: &str,
    html: &str,
    category: &str,
) -> Result<(), String> {
    if !template.is_empty() {
        for (name, value) in [
            ("subject", subject),
            ("text", text),
            ("html", html),
            ("category", category),
        ] {
            if !value.is_empty() {
                return Err(format!("'{}' is not allowed with 'template_uuid'", name));
            }
        }
        return Ok(());
    }
    if subject.is_empty() {
        return Err("Subject is empty".to_string());
    }
    if text.is_empty() && html.is_empty() {
        return Err("Text or HTML is empty".to_string());
    }
    if category.chars().count() > MAX_CATEGORY_CHARS {
        return Err(format!(
            "category must be shorter than {} characters",
            MAX_CATEGORY_CHARS + 1
        ));
    }
    Ok(())
}

/// Fields shared by every request in a batch. A request's own fields override these.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BatchBase {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Address>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Address>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub html: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub custom_variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_uuid: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub template_variables: HashMap<String, String>,
}

impl BatchBase {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Represents a batch of emails to be sent.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct BatchEmail {
    #[serde(default, skip_serializing_if = "BatchBase::is_empty")]
    pub base: BatchBase,
    pub requests: Vec<BatchEmailRequest>,
}

impl BatchEmail {
    /// Creates a new empty `BatchEmail`.
    pub fn new() -> Self {
        Self {
            base: BatchBase::default(),
            requests: Vec::new(),
        }
    }

    /// Sets the sender address for the batch.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn from(mut self, from: &str) -> Self {
        self.base.from = Some(parse_address(from));
        self
    }

    /// Sets the Reply-To address for the batch.
    ///
    /// An empty address doesn't panic: `send` returns an error for it.
    pub fn reply_to(mut self, reply_to: &str) -> Self {
        self.base.reply_to = Some(parse_address(reply_to));
        self
    }

    /// Sets the subject for the batch.
    ///
    /// Not allowed when the batch or a request uses a template (`template_uuid`):
    /// the template provides it, and the API rejects those messages.
    pub fn subject(mut self, subject: &str) -> Self {
        self.base.subject = subject.to_string();
        self
    }

    /// Sets the HTML content for the batch.
    ///
    /// Not allowed when the batch or a request uses a template (`template_uuid`):
    /// the template provides it, and the API rejects those messages.
    pub fn html(mut self, html: &str) -> Self {
        self.base.html = html.to_string();
        self
    }

    /// Sets the plain text content for the batch.
    ///
    /// Not allowed when the batch or a request uses a template (`template_uuid`):
    /// the template provides it, and the API rejects those messages.
    pub fn text(mut self, text: &str) -> Self {
        self.base.text = text.to_string();
        self
    }

    /// Sets the attachments for the batch.
    pub fn attachments(mut self, attachments: Vec<Attachment>) -> Self {
        self.base.attachments = attachments;
        self
    }

    /// Adds a single attachment to the batch.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.base.attachments.push(attachment);
        self
    }

    /// Sets multiple headers for the batch.
    pub fn headers(mut self, headers: Vec<Header>) -> Self {
        for header in headers {
            self.base.headers.insert(header.key, header.value);
        }
        self
    }

    /// Adds a single header to the batch.
    pub fn header(mut self, key: &str, value: &str) -> Self {
        self.base.headers.insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the category for the batch.
    ///
    /// Not allowed when the batch or a request uses a template (`template_uuid`):
    /// the template provides it, and the API rejects those messages.
    ///
    /// At most 255 characters.
    pub fn category(mut self, category: &str) -> Self {
        self.base.category = category.to_string();
        self
    }

    /// Sets custom variables for the batch.
    pub fn custom_variables(mut self, custom_variables: Vec<(&str, &str)>) -> Self {
        for (key, value) in custom_variables {
            self.base
                .custom_variables
                .insert(key.to_string(), value.to_string().to_string());
        }
        self
    }

    /// Adds a single custom variable to the batch.
    pub fn custom_variable(mut self, key: &str, value: &str) -> Self {
        self.base
            .custom_variables
            .insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the template UUID for the batch.
    ///
    /// The template provides the subject, text, HTML and category, so the API
    /// rejects a message that also sets any of them, on the request or the batch.
    pub fn template_uuid(mut self, template_uuid: &str) -> Self {
        self.base.template_uuid = template_uuid.to_string();
        self
    }

    /// Sets template variables for the batch.
    pub fn template_variables(mut self, template_variables: Vec<(&str, &str)>) -> Self {
        for (key, value) in template_variables {
            self.base
                .template_variables
                .insert(key.to_string(), value.to_string().to_string());
        }
        self
    }

    /// Adds a single template variable to the batch.
    pub fn template_variable(mut self, key: &str, value: &str) -> Self {
        self.base
            .template_variables
            .insert(key.to_string(), value.to_string());
        self
    }

    /// Sets the requests for the batch.
    pub fn requests(mut self, requests: Vec<BatchEmailRequest>) -> Self {
        self.requests = requests;
        self
    }

    /// Adds a single request to the batch.
    pub fn request(mut self, request: BatchEmailRequest) -> Self {
        self.requests.push(request);
        self
    }

    /// Checks the batch the way the API does: each request is merged with
    /// `base` (request fields win) and the merged message is validated.
    fn validate(&self) -> Result<(), Error> {
        let base = &self.base;

        if self.requests.is_empty() {
            return Err(invalid!("Requests are empty"));
        }
        if self.requests.len() > MAX_BATCH_REQUESTS {
            return Err(invalid!(
                "A batch can have at most {} requests",
                MAX_BATCH_REQUESTS
            ));
        }
        if base.reply_to.as_ref().is_some_and(|a| a.email.is_empty()) {
            return Err(invalid!("Base: Reply-to email is empty"));
        }
        check_attachments(&base.attachments).map_err(|e| invalid!("Base: {}", e))?;

        for (i, r) in self.requests.iter().enumerate() {
            let from = r.from.as_ref().or(base.from.as_ref());
            if from.is_none_or(|a| a.email.is_empty()) {
                return Err(invalid!("Request {}: From email is empty", i));
            }
            check_recipients(&r.to, &r.cc, &r.bcc).map_err(|e| invalid!("Request {}: {}", i, e))?;

            if r.reply_to.as_ref().is_some_and(|a| a.email.is_empty()) {
                return Err(invalid!("Request {}: Reply-to email is empty", i));
            }

            let template = own_or_base(&r.template_uuid, &base.template_uuid);
            let subject = own_or_base(&r.subject, &base.subject);
            let text = own_or_base(&r.text, &base.text);
            let html = own_or_base(&r.html, &base.html);
            let category = own_or_base(&r.category, &base.category);

            check_content(template, subject, text, html, category)
                .map_err(|e| invalid!("Request {}: {}", i, e))?;

            check_attachments(&r.attachments).map_err(|e| invalid!("Request {}: {}", i, e))?;
        }

        Ok(())
    }

    /// Sends the batch email using the Mailtrap API.
    ///
    /// # Arguments
    ///
    /// * `url` - Optional base URL of the Mailtrap API. If not provided, [`DEFAULT_SEND_URL`](crate::DEFAULT_SEND_URL) (the transactional stream) will be used; pass [`DEFAULT_BULK_URL`](crate::DEFAULT_BULK_URL) for the bulk stream, or [`Region::send_url`](crate::Region::send_url) and [`Region::bulk_url`](crate::Region::bulk_url) for the EU region. It must be a base URL, not an endpoint: see [`ClientBuilder::send_url`](crate::ClientBuilder::send_url).
    /// * `api_key` - Optional API token, sent in the `Api-Token` header.
    /// * `bearer_token` - Optional API token (the same token), sent as `Authorization: Bearer`.
    ///
    /// Exactly one of `api_key` or `bearer_token` must be provided: both is an error.
    ///
    /// Builds a [`Client`] for this call, sharing one connection pool with the other
    /// per-call functions, with the default timeouts. To change them or set a proxy, build a `Client` once and call [`Client::send_batch`](crate::Client::send_batch).
    ///
    /// # Returns
    ///
    /// Returns the API's [`BatchEmailResponse`] when the batch was accepted, or an `Error` if
    /// validation failed or the API rejected the whole batch.
    ///
    /// An accepted batch can still contain failed messages: the API answers HTTP 200 and
    /// reports each message's result in `responses`, in the order of `requests`. Check
    /// [`BatchEmailResponse::all_sent`] or [`BatchEmailResponse::failures`]. Don't retry the
    /// whole batch on a partial failure: the other messages were already sent.
    ///
    /// The API accepts at most 500 requests and a 50 MB payload, attachments included
    /// (base64 makes them about a third larger). A larger batch is rejected before it's sent.
    pub async fn send(
        &self,
        url: Option<&str>,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
    ) -> Result<BatchEmailResponse, Error> {
        let client = Client::from_args(url, None, api_key, bearer_token)?;
        client.send_batch(self).await
    }
}

/// Represents the response for a single email in a batch.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct BatchEmailInnerResponse {
    /// Indicates if the operation was successful.
    pub success: bool,
    /// List of message IDs.
    #[serde(default)]
    pub message_ids: Vec<String>,
    /// List of error messages, if any.
    #[serde(default)]
    pub errors: Vec<String>,
}

impl BatchEmailInnerResponse {
    /// Creates a new empty `BatchEmailInnerResponse`.
    pub fn new() -> Self {
        Self {
            success: false,
            message_ids: Vec::new(),
            errors: Vec::new(),
        }
    }
}

/// Represents the response from the Mailtrap API for a batch email request.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct BatchEmailResponse {
    /// Indicates if the overall operation was successful.
    pub success: bool,
    /// List of responses for each email in the batch.
    #[serde(default)]
    pub responses: Vec<BatchEmailInnerResponse>,
    /// List of global error messages, if any.
    #[serde(default)]
    pub errors: Vec<String>,
}

impl BatchEmailResponse {
    /// Creates a new empty `BatchEmailResponse`.
    pub fn new() -> Self {
        Self {
            success: false,
            responses: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Returns `true` when every message in the batch was sent.
    pub fn all_sent(&self) -> bool {
        self.success && self.responses.iter().all(|r| r.success)
    }

    /// Returns the messages that failed, each with its index in the batch's `requests`
    /// (`responses` follow the order of `requests`).
    pub fn failures(&self) -> impl Iterator<Item = (usize, &BatchEmailInnerResponse)> {
        self.responses
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.success)
    }
}
