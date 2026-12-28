//! # Mailtrap
//!
//! `mailtrap` is an unofficial Rust library for interacting with the [Mailtrap](https://mailtrap.io) API.
//! It allows you to create and send emails programmatically, manage accounts, and handle access permissions.
//!
//! ## Usage
//!
//! Add this to your `Cargo.toml`:
//!
//! ```toml
//! [dependencies]
//! mailtrap = "0.3.1"
//! tokio = { version = "1", features = ["full"] }
//! ```
//!
//! ## Examples
//!
//! ### Basic Email Sending
//!
//! Create a [`Client`] once and reuse it: it holds the connection pool, your API token
//! and the settings.
//!
//! ```rust,no_run
//! use mailtrap::{Client, Email};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Uses https://send.api.mailtrap.io/ for sending. For accounts hosted in the
//!     // EU region, use Client::builder().send_url("https://send.api.eu.mailtrap.io/").
//!     let client = Client::new("YOUR_API_TOKEN")?;
//!
//!     let email = Email::new()
//!         .from("sender@example.com")
//!         .to("recipient@example.com")
//!         .subject("Hello from Rust")
//!         .text("This is a test email sent from Rust using the Mailtrap API.")
//!         .category("test");
//!
//!     // send returns a Result<EmailResponse, Error>, with one message ID per recipient
//!     match client.send(&email).await {
//!         Ok(response) => println!("Email sent: {:?}", response.message_ids),
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//!     Ok(())
//! }
//! ```
//!
//! The per-call functions, such as `email.send(url, api_key, bearer_token)`, still work
//! and are used in the examples below. They have no timeout or proxy setting (the proxy
//! comes from the environment, read on the first call), and they share one connection
//! pool.
//!
//! ### Client: Timeout, Proxy and Base URLs
//!
//! [`Client::builder`] sets everything up front, and [`ClientBuilder::build`] checks it
//! and returns an error instead of panicking:
//!
//! ```rust,no_run
//! use mailtrap::{Client, Email};
//! use std::time::Duration;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let client = Client::builder()
//!         .api_key("YOUR_API_TOKEN")        // or .bearer_token("YOUR_API_TOKEN")
//!         .send_url("https://send.api.eu.mailtrap.io/")
//!         .timeout(Duration::from_secs(30))  // the whole request
//!         .connect_timeout(Duration::from_secs(10))
//!         .proxy("http://user:password@proxy.example.com:3128")
//!         .user_agent("my-app/1.2 (https://example.com)")
//!         .build()?;
//!
//!     let email = Email::new()
//!         .from("sender@example.com")
//!         .to("recipient@example.com")
//!         .subject("Hello")
//!         .text("Sent through a shared client.");
//!
//!     let response = client.send(&email).await?;
//!     println!("{:?}", response.message_ids);
//!
//!     // The same client sends batches and calls the general API:
//!     // client.send_batch(&batch), client.list_accounts(),
//!     // client.list_accesses(account_id, None, None, None),
//!     // client.remove_access(account_id, access_id).
//!     Ok(())
//! }
//! ```
//!
//! - **Credentials:** [`ClientBuilder::api_key`] sends the API token in the `Api-Token`
//!   header, and [`ClientBuilder::bearer_token`] sends the same token as
//!   `Authorization: Bearer <token>`; Mailtrap accepts either. Set exactly one: both
//!   fails `build()`, and so do the per-call functions given both.
//! - **Timeout:** none by default. A request that takes longer fails with
//!   `Failed to send email: request timed out` (or the matching message for the call).
//! - **Proxy:** [`ClientBuilder::proxy`] sends HTTP and HTTPS requests through the given
//!   proxy, and [`ClientBuilder::no_proxy`] turns proxies off. Without either, the
//!   `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` environment variables are
//!   used.
//! - **Base URLs:** [`ClientBuilder::send_url`] (default [`DEFAULT_SEND_URL`]) is used for
//!   sending, and [`ClientBuilder::api_url`] (default [`DEFAULT_API_URL`]) for accounts and
//!   access. Give the base URL, not an endpoint: the path, such as `api/send`, is joined
//!   onto it, and a path prefix such as `https://proxy.example.com/mailtrap` is kept, with
//!   or without a trailing slash. A full endpoint (a path ending in `api`, or containing
//!   `api/send`, `api/batch` or `api/accounts`), a query or a fragment is rejected; a
//!   gateway prefix such as `https://gateway.example.com/api/mailtrap/` is fine. The
//!   per-call functions follow the same rules. Credentials are trimmed, so a trailing
//!   newline from a file or an environment variable is fine.
//! - **Your own reqwest client:** [`ClientBuilder::http_client`]. The User-Agent and
//!   credentials are still added to each request.
//!
//! ### Errors
//!
//! Every call returns [`Error`], so you can tell a rejected token, a rate limit or a
//! timeout apart without matching on text:
//!
//! ```rust,no_run
//! use mailtrap::{Client, Email, Error};
//!
//! #[tokio::main]
//! async fn main() {
//!     let client = Client::new("YOUR_API_TOKEN").expect("valid client settings");
//!     let email = Email::new()
//!         .from("sender@example.com")
//!         .to("recipient@example.com")
//!         .subject("Hello")
//!         .text("Hello from Rust.");
//!
//!     match client.send(&email).await {
//!         Ok(response) => println!("Sent: {:?}", response.message_ids),
//!         Err(Error::Api { status, errors, .. }) if status.as_u16() == 401 => {
//!             eprintln!("Check the API token: {}", errors.join(", "))
//!         }
//!         Err(e) if e.status().is_some_and(|s| s.as_u16() == 429) => {
//!             eprintln!("Rate limited, retry after {:?}", e.retry_after())
//!         }
//!         Err(e) if e.is_timeout() => eprintln!("Timed out: {}", e),
//!         Err(Error::Invalid(message)) => eprintln!("Fix the email: {}", message),
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```
//!
//! - [`Error::Invalid`]: the data given to a call was rejected before anything was sent.
//! - [`Error::Config`]: a client setting was rejected.
//! - [`Error::Timeout`] and [`Error::Http`]: the request failed or timed out before a
//!   response came back, or while reading it.
//! - [`Error::Api`]: the API answered with a failure (an HTTP error status, or
//!   `"success": false`), with the status, the API's errors, the raw body and
//!   `Retry-After`.
//! - [`Error::Parse`]: a successful response wasn't the expected JSON.
//!
//! [`Error::status`], [`Error::errors`], [`Error::retry_after`] and [`Error::is_timeout`]
//! cover the common checks. Variants and fields may be added, so a `match` needs a `_`
//! arm. `Error` is `Send + Sync`, so `?` into `Box<dyn std::error::Error>` or
//! `anyhow::Error` works.
//!
//! ### Advanced Email (Attachments, HTML, Headers)
//!
//! ```rust,no_run
//! use mailtrap::{Email, Attachment, ContentType, Disposition};
//!
//! #[tokio::main]
//! async fn main() {
//!     let attachment = Attachment::new()
//!         .content("Attachment content".as_bytes().to_vec())
//!         .filename("test.txt")
//!         .content_type(ContentType::Plain)
//!         .disposition(Disposition::Attachment);
//!
//!     // Any MIME type works, e.g. a PDF read from disk
//!     let pdf = Attachment::new()
//!         .content(std::fs::read("invoice.pdf").unwrap())
//!         .filename("invoice.pdf")
//!         .content_type(ContentType::new("application/pdf").unwrap());
//!
//!     // Inline image, referenced from the HTML as <img src="cid:logo">
//!     let logo = Attachment::new()
//!         .content(std::fs::read("logo.png").unwrap())
//!         .filename("logo.png")
//!         .content_type(ContentType::new("image/png").unwrap())
//!         .disposition(Disposition::Inline)
//!         .content_id("logo");
//!
//!     let email = Email::new()
//!         .from("sender@example.com")
//!         // `to()` adds a recipient; call it again to add more,
//!         // or use `tos()` to add several at once. `cc()` and `bcc()` work the
//!         // same way; at least one of `to`, `cc` or `bcc` is required.
//!         .to("recipient@example.com")
//!         .to("\"Second Recipient\" <second@example.com>")
//!         .tos(vec!["third@example.com", "fourth@example.com"])
//!         .subject("Advanced Email Test")
//!         .text("Plain text content")
//!         .html("<h1>HTML Content</h1><img src=\"cid:logo\">")
//!         .attachments(vec![attachment, pdf, logo])
//!         .header("X-Custom-Header", "Custom Value");
//!
//!     let res = email.send(None, Some("YOUR_API_TOKEN"), None).await;
//!     
//!     match res {
//!         Ok(_) => println!("Advanced email sent!"),
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```
//!
//! ### Sending with a Template
//!
//! The template provides the subject, text, HTML and category, so an email that
//! uses `template_uuid` must not set them.
//!
//! ```rust,no_run
//! use mailtrap::Email;
//!
//! #[tokio::main]
//! async fn main() {
//!     let email = Email::new()
//!         .from("sender@example.com")
//!         .to("recipient@example.com")
//!         .template_uuid("YOUR_TEMPLATE_UUID")
//!         .template_variable("user_name", "Alice")
//!         .custom_variable("user_id", "42");
//!
//!     match email.send(None, Some("YOUR_API_TOKEN"), None).await {
//!         Ok(_) => println!("Email sent!"),
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```
//!
//! ### Batch Sending and Templates
//!
//! Fields set on the batch apply to every request, and a request's own fields
//! override them. A template provides the subject, text, HTML and category, so a
//! message that uses `template_uuid` can't set any of them; use template
//! variables to vary them per recipient.
//!
//! The API's limits are checked before sending: at most 500 requests per batch,
//! 1000 addresses each in `to`, `cc` and `bcc`, a category of at most 255
//! characters, and a 50 MB batch payload, attachments included (base64 makes
//! them about a third larger).
//!
//! ```rust,no_run
//! use mailtrap::{BatchEmail, BatchEmailRequest};
//!
//! #[tokio::main]
//! async fn main() {
//!     let request1 = BatchEmailRequest::new()
//!         .to("recipient1@example.com")
//!         .template_variable("user_name", "Alice");
//!
//!     let request2 = BatchEmailRequest::new()
//!         .to("recipient2@example.com")
//!         .template_variable("user_name", "Bob");
//!
//!     // Fields set on the batch go in `base` and apply to every request;
//!     // a request's own fields override them.
//!     let batch_email = BatchEmail::new()
//!         .from("sender@example.com")
//!         .template_uuid("YOUR_TEMPLATE_UUID")
//!         .request(request1)
//!         .request(request2);
//!
//!     let res = batch_email.send(None, Some("YOUR_API_TOKEN"), None).await;
//!     
//!     // A batch can be accepted with some messages failed: check each result.
//!     match res {
//!         Ok(response) if response.all_sent() => println!("All emails sent!"),
//!         Ok(response) => {
//!             for (i, failed) in response.failures() {
//!                 eprintln!("Request {} failed: {}", i, failed.errors.join(", "));
//!             }
//!         }
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```
//!
//! ### User-Agent
//!
//! Mailtrap's API documentation asks clients to send a `User-Agent`:
//!
//! > Use a normal HTTP client `User-Agent` (as typical browsers and `curl` do); bare
//! > requests without one may be blocked by edge protection.
//!
//! Every request this crate makes sends [`DEFAULT_USER_AGENT`]. To identify your own
//! application, set it once at startup, before sending:
//!
//! ```rust
//! mailtrap::set_user_agent("my-app/1.2 (https://example.com)").expect("valid User-Agent");
//! assert_eq!(mailtrap::user_agent(), "my-app/1.2 (https://example.com)");
//! ```
//!
//! The value applies to every request made after the call. An empty value, or one that
//! isn't a valid HTTP header value, is rejected and the current value is kept.
//! A [`Client`] built with [`ClientBuilder::user_agent`] sends its own value instead.
//!
//! ### Account Access
//!
//! ```rust,no_run
//! use mailtrap::Access;
//!
//! #[tokio::main]
//! async fn main() {
//!     let access = Access::new();
//!     let account_id = "YOUR_ACCOUNT_ID";
//!
//!     // List access permissions
//!     let res = access.list(
//!         None,
//!         Some("YOUR_API_TOKEN"),
//!         None,
//!         account_id,
//!         None, None, None
//!     ).await;
//!     
//!     match res {
//!         Ok(records) => println!("Found {} access records", records.len()),
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```
//!
//! ### Accounts
//!
//! ```rust,no_run
//! use mailtrap::Accounts;
//!
//! #[tokio::main]
//! async fn main() {
//!     let accounts_client = Accounts::new();
//!
//!     // List available accounts
//!     let res = accounts_client.list(
//!         None,
//!         Some("YOUR_API_TOKEN"),
//!         None
//!     ).await;
//!
//!     match res {
//!         Ok(accounts) => {
//!             for account in accounts {
//!                 println!("Account: {}", account.name);
//!             }
//!         }
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```

pub mod email;
pub use email::*;

pub mod access;
pub use access::*;

pub mod accounts;
pub use accounts::*;

pub mod http;
pub use http::*;

pub mod error;
pub use error::*;
