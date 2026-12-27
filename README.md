# Mailtrap

An unofficial Rust library for interacting with the [Mailtrap](https://mailtrap.io) API. This library allows you to create and send emails programmatically using Mailtrap's sending API.

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
mailtrap = "0.3.1"
```

## Usage

Here's a simple example of how to send an email:

```rust,no_run
use mailtrap::Email;

#[tokio::main]
async fn main() {
    let email = Email::new()
        .from("sender@example.com")
        .to("recipient@example.com")
        .subject("Hello from Rust")
        .text("This is a test email sent from Rust using the Mailtrap API.")
        .category("test");

    // send returns a Result<EmailResponse, Error>, with one message ID per recipient
    // You need to provide the API endpoint and your API token.
    // The API endpoint is usually "https://send.api.mailtrap.io/" for production.
    // For accounts hosted in the EU region, use "https://send.api.eu.mailtrap.io/".
    let res = email.send(
        None,
        Some("YOUR_API_TOKEN"),
        None
    ).await;

    match res {
        Ok(response) => println!("Email sent: {:?}", response.message_ids),
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

## Advanced Usage

You can also send emails with HTML content, attachments, and custom headers.

```rust,no_run
use mailtrap::{Email, Attachment, ContentType, Disposition};

#[tokio::main]
async fn main() {
    // Create an attachment
    let attachment = Attachment::new()
        .content("Attachment content".as_bytes().to_vec())
        .filename("test.txt")
        .content_type(ContentType::Plain)
        .disposition(Disposition::Attachment);

    // Any MIME type works, e.g. a PDF read from disk
    let pdf = Attachment::new()
        .content(std::fs::read("invoice.pdf").unwrap())
        .filename("invoice.pdf")
        .content_type(ContentType::new("application/pdf").unwrap());

    // Inline image, referenced from the HTML as <img src="cid:logo">
    let logo = Attachment::new()
        .content(std::fs::read("logo.png").unwrap())
        .filename("logo.png")
        .content_type(ContentType::new("image/png").unwrap())
        .disposition(Disposition::Inline)
        .content_id("logo");

    let email = Email::new()
        .from("\"Sender Name\" <sender@example.com>")
        // `to()` adds a recipient; call it again to add more,
        // or use `tos()` to add several at once.
        .to("recipient@example.com")
        .to("\"Second Recipient\" <second@example.com>")
        .tos(vec!["third@example.com", "fourth@example.com"])
        // `cc()`/`ccs()` and `bcc()`/`bccs()` work the same way. An email needs at
        // least one recipient in `to`, `cc` or `bcc`, so BCC-only sends work too.
        .cc("cc@example.com")
        .bcc("bcc@example.com")
        .reply_to("reply@example.com")
        .subject("Advanced Email Test")
        .text("Plain text content")
        .html("<h1>HTML Content</h1><p>This is an email with HTML.</p><img src=\"cid:logo\">")
        .attachments(vec![attachment, pdf, logo])
        .header("X-Custom-Header", "Custom Value")
        .category("integration-test");

    let res = email.send(
        None,
        Some("YOUR_API_TOKEN"),
        None
    ).await;
    
    // handle response...
}
```

## Sending with a Template

A single email can use a Mailtrap template instead of its own content. The template provides the subject, text, HTML and category, so don't set them: the API rejects an email that has both. Fill in the template with template variables. Custom variables work with or without a template and are stored with the message.

```rust,no_run
use mailtrap::Email;

#[tokio::main]
async fn main() {
    let email = Email::new()
        .from("sender@example.com")
        .to("recipient@example.com")
        .template_uuid("YOUR_TEMPLATE_UUID")
        .template_variable("user_name", "Alice")
        .custom_variable("user_id", "42");

    match email.send(None, Some("YOUR_API_TOKEN"), None).await {
        Ok(_) => println!("Email sent!"),
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

## Batch Sending and Templates

You can send emails to multiple recipients in a batch, and use templates with variable substitution.

Fields set on the batch apply to every request, and a request's own fields override them. A template provides the subject, text, HTML and category, so a message that uses `template_uuid` can't set any of them, on the batch or on a request: the API rejects it with `'subject' is not allowed with 'template_uuid'`. To vary them per recipient, use template variables.

The API's limits are checked before sending: at most 500 requests per batch, 1000 addresses each in `to`, `cc` and `bcc`, a category of at most 255 characters, and a 50 MB batch payload, attachments included (base64 makes them about a third larger).

```rust,no_run
use mailtrap::{BatchEmail, BatchEmailRequest};

#[tokio::main]
async fn main() {
    // Create a request for a specific recipient
    let request1 = BatchEmailRequest::new()
        .to("recipient1@example.com")
        .template_variable("user_name", "Alice");

    let request2 = BatchEmailRequest::new()
        .to("recipient2@example.com")
        .template_variable("user_name", "Bob");

    // Create the batch email. Fields set here go in `base` and apply to every
    // request; a request's own fields override them.
    let batch_email = BatchEmail::new()
        .from("sender@example.com")
        .template_uuid("YOUR_TEMPLATE_UUID")
        .request(request1)
        .request(request2);

    let res = batch_email.send(
        None,
        Some("YOUR_API_TOKEN"),
        None
    ).await;

    // The API accepts a batch even when some of its messages fail, so check
    // each message's result. Don't retry the whole batch on a partial failure:
    // the other messages were already sent.
    match res {
        Ok(response) if response.all_sent() => println!("All emails sent!"),
        Ok(response) => {
            for (i, failed) in response.failures() {
                eprintln!("Request {} failed: {}", i, failed.errors.join(", "));
            }
        }
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

## User-Agent

Mailtrap's API documentation asks clients to send a `User-Agent`:

> Use a normal HTTP client `User-Agent` (as typical browsers and `curl` do); bare requests without one may be blocked by edge protection.

Every request this crate makes sends `mailtrap-rust/<version> (https://github.com/m3talsmith/mailtrap)` (`mailtrap::DEFAULT_USER_AGENT`). To identify your own application, set it once at startup, before sending:

```rust
mailtrap::set_user_agent("my-app/1.2 (https://example.com)").expect("valid User-Agent");
```

The value applies to every request made after the call, from any thread. An empty value, or one that isn't a valid HTTP header value, is rejected and the current value is kept. `mailtrap::user_agent()` returns the value in use.

## Account Access

You can manage and inspect account access permissions using the `Access` client.

```rust,no_run
use mailtrap::Access;

#[tokio::main]
async fn main() {
    let access = Access::new();
    let account_id = "YOUR_ACCOUNT_ID";

    // list returns a Result<Vec<AccessRecord>, Error>
    let res = access.list(
        None, // Use default API URL
        Some("YOUR_API_TOKEN"),
        None, // Or use Bearer token if preferred
        account_id,
        None, // Optional: Filter by domain_ids
        None, // Optional: Filter by inbox_ids
        None  // Optional: Filter by project_ids
    ).await;

    match res {
        Ok(records) => {
            for record in records {
                println!("Access Record: {:?}", record);
            }
        }
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

### Remove Access

```rust,no_run
use mailtrap::Access;

#[tokio::main]
async fn main() {
    let access = Access::new();

    // remove returns a Result<AccessRemoveResponse, Error>
    let res = access.remove(
        None, // Use default API URL
        Some("YOUR_API_TOKEN"),
        None, // Or use Bearer token if preferred
        "YOUR_ACCOUNT_ID",
        "ACCESS_ID_TO_REMOVE"
    ).await;

    match res {
        Ok(response) => println!("Removed access with ID: {}", response.id),
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

## Accounts

You can list all accounts available to the authenticated user using the `Accounts` client.

```rust,no_run
use mailtrap::Accounts;

#[tokio::main]
async fn main() {
    let accounts_client = Accounts::new();

    // list returns a Result<Vec<Account>, Error>
    let res = accounts_client.list(
        None, // Use default API URL
        Some("YOUR_API_TOKEN"),
        None, // Or use Bearer token if preferred
    ).await;

    match res {
        Ok(accounts) => {
            for account in accounts {
                println!("Account: ID={}, Name={}", account.id, account.name);
                for level in account.access_levels {
                    println!(" - Access Level: {}", level);
                }
            }
        }
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

## Features

- **Simple Builder API**: Create emails with a fluent interface.
- **Multiple Content Types**: Support for both plain text and HTML content.
- **Attachments**: Attach files of any MIME type (PDFs, images, …), including inline images referenced by content ID.
- **Custom Headers**: Add any custom headers to your emails.
- **Batch Sending**: Send emails to multiple recipients in a single API call.
- **Templates**: Send single or batch emails from Mailtrap templates, with template and custom variables.
- **Categories**: Tag your emails with categories for analytics.
- **User-Agent**: Sent on every request, as Mailtrap asks, and configurable with `set_user_agent`.
- **Account Management**: List all accounts available to the authenticated user.
- **Access Control**: Manage and inspect account access permissions.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
