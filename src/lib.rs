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
//! ```rust,no_run
//! use mailtrap::Email;
//!
//! #[tokio::main]
//! async fn main() {
//!     let email = Email::new()
//!         .from("sender@example.com")
//!         .to("recipient@example.com")
//!         .subject("Hello from Rust")
//!         .text("This is a test email sent from Rust using the Mailtrap API.")
//!         .category("test");
//!
//!     // send returns a Result<EmailResponse, Error>, with one message ID per recipient
//!     let res = email.send(
//!         None, // Use default API URL
//!         Some("YOUR_API_TOKEN"),
//!         None
//!     ).await;
//!
//!     match res {
//!         Ok(response) => println!("Email sent: {:?}", response.message_ids),
//!         Err(e) => eprintln!("Error: {}", e),
//!     }
//! }
//! ```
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
