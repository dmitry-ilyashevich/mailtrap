# Mailtrap

An unofficial Rust library for interacting with the [Mailtrap](https://mailtrap.io) API. It lets you create and send emails programmatically, manage accounts, and handle access permissions.

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
mailtrap = "0.3.1"
tokio = { version = "1", features = ["full"] }
```

## Usage

Here's a simple example of how to send an email. Create a `Client` once and reuse it: it holds the connection pool, your API token and the settings.

```rust,no_run
use mailtrap::{Client, Email};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Uses the default region's hosts, such as https://send.api.mailtrap.io/. For an
    // account in the EU region, use
    // Client::builder().api_key("YOUR_API_TOKEN").region(mailtrap::Region::Eu).build()?.
    let client = Client::new("YOUR_API_TOKEN")?;

    let email = Email::new()
        .from("sender@example.com")
        .to("recipient@example.com")
        .subject("Hello from Rust")
        .text("This is a test email sent from Rust using the Mailtrap API.")
        .category("test");

    // send returns a Result<EmailResponse, Error>, with one message ID per recipient
    match client.send(&email).await {
        Ok(response) => println!("Email sent: {:?}", response.message_ids),
        Err(e) => eprintln!("Error: {}", e),
    }
    Ok(())
}
```

The per-call functions, such as `email.send(url, api_key, bearer_token)`, still work and are used in the examples below. They use the default timeouts and can't change them or set a proxy (the proxy comes from the environment, read on the first call), and they share one connection pool.

## Client: Region, Timeout, Proxy, Base URLs and Bulk Stream

`Client::builder()` sets everything up front, and `build()` checks it and returns an error instead of panicking:

```rust,no_run
use mailtrap::{Client, Email, Region};
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::builder()
        .api_key("YOUR_API_TOKEN")        // or .bearer_token("YOUR_API_TOKEN")
        .region(Region::Eu)               // an account in the EU region (default Region::Us)
        .timeout(Duration::from_secs(30))  // the whole request (default 60 s)
        .connect_timeout(Duration::from_secs(5)) // default 10 s
        .proxy("http://user:password@proxy.example.com:3128")
        .user_agent("my-app/1.2 (https://example.com)")
        .build()?;

    let email = Email::new()
        .from("sender@example.com")
        .to("recipient@example.com")
        .subject("Hello")
        .text("Sent through a shared client.");

    let response = client.send(&email).await?;
    println!("{:?}", response.message_ids);

    // The same client sends batches and calls the general API:
    // client.send_batch(&batch), client.list_accounts(),
    // client.list_accesses(account_id, None, None, None),
    // client.remove_access(account_id, access_id).
    Ok(())
}
```

- **Credentials:** `api_key` sends the API token in the `Api-Token` header, and `bearer_token` sends the same token as `Authorization: Bearer <token>`; Mailtrap accepts either. Set exactly one: setting both fails `build()` with `Set an API key or a bearer token, not both`, and so do the per-call functions given both.
- **Region:** each region has its own hosts, and `region(Region::Eu)` switches all of them: `https://send.api.eu.mailtrap.io/`, `https://bulk.api.eu.mailtrap.io/` and `https://eu.mailtrap.io/` (the general API, for accounts and access). The default, `Region::Us`, uses `https://send.api.mailtrap.io/`, `https://bulk.api.mailtrap.io/` and `https://mailtrap.io/`. Use your account's region for every call, not just for sending: an EU account's token gets a 401 from `https://mailtrap.io/`. A URL set with `send_url`, `bulk_url` or `api_url` overrides the region's, such as a proxy in front of the EU host. The per-call functions take the URLs instead: pass `Some(Region::Eu.send_url())`, `Some(Region::Eu.bulk_url())` or `Some(Region::Eu.api_url())`.
- **Timeout:** 60 seconds for the whole request (`DEFAULT_TIMEOUT`) and 10 seconds to connect (`DEFAULT_CONNECT_TIMEOUT`) by default, so a server that never answers can't hang a call. A request that takes longer fails with `Failed to send email: request timed out` (or the matching message for the call), an `Error::Timeout`. Change them with `timeout` and `connect_timeout`, or turn the whole-request one off with `no_timeout()`. Raise `timeout` to upload a batch near the 50 MB limit over a slow connection.
- **Proxy:** `proxy` sends HTTP and HTTPS requests through the given proxy, and `no_proxy` turns proxies off. Without either, the `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` environment variables are used. An empty or invalid proxy URL fails `build()`.
- **Base URLs:** `send_url` (default `https://send.api.mailtrap.io/`, the transactional stream) is used for sending, `bulk_url` (default `https://bulk.api.mailtrap.io/`) for sending after `bulk(true)`, and `api_url` (default `https://mailtrap.io/`) for accounts and access. The defaults come from the region. Give the base URL, not an endpoint: the path, such as `api/send`, is joined onto it, and a path prefix such as `https://proxy.example.com/mailtrap` is kept, with or without a trailing slash. A full endpoint (a path ending in `api`, or containing `api/send`, `api/batch` or `api/accounts`, such as `https://bulk.api.mailtrap.io/api/send`), a query or a fragment is rejected; a gateway prefix such as `https://gateway.example.com/api/mailtrap/` is fine. Path segments built from IDs, such as an account ID, are percent-encoded. Credentials are trimmed (so a trailing newline from a file or an environment variable is fine) and sent as sensitive headers. The per-call functions follow the same rules.
- **Bulk stream:** `bulk(true)` sends `client.send` and `client.send_batch` through the bulk stream (`bulk_url`), which Mailtrap meant for marketing and other high-volume mail, instead of the transactional one (`send_url`); `bulk(false)` is the default. It takes a `bool`, so it can come from your configuration, and the URL that isn't in use is still checked but otherwise ignored. The stream is per client, so an app that sends both builds two clients. The per-call functions take the URL instead: pass `Some(mailtrap::DEFAULT_BULK_URL)`.

  ```rust,no_run
  fn main() -> Result<(), mailtrap::Error> {
      let bulk_client = mailtrap::Client::builder()
          .api_key("YOUR_API_TOKEN")
          .bulk(true)
          .region(mailtrap::Region::Eu) // https://bulk.api.eu.mailtrap.io/; leave it out for the default
          .build()?;
      assert!(bulk_client.bulk());
      // bulk_client.send(&email) and bulk_client.send_batch(&batch) now use the bulk stream.
      Ok(())
  }
  ```

- **Your own reqwest client:** `http_client(reqwest::Client)` uses it for everything else reqwest supports. The User-Agent and credentials are still added to each request, but set the timeouts and proxy on your reqwest client: the default timeouts don't apply to it, and combining `timeout`, `no_timeout`, `connect_timeout`, `proxy` or `no_proxy` with `http_client` fails `build()`.
- **Cloning:** a `Client` is cheap to clone, and clones share the connection pool.

## Errors

Every call returns `mailtrap::Error`, so you can tell a rejected token, a rate limit or a timeout apart without matching on text:

```rust,no_run
use mailtrap::{Client, Email, Error};

#[tokio::main]
async fn main() {
    let client = Client::new("YOUR_API_TOKEN").expect("valid client settings");
    let email = Email::new()
        .from("sender@example.com")
        .to("recipient@example.com")
        .subject("Hello")
        .text("Hello from Rust.");

    match client.send(&email).await {
        Ok(response) => println!("Sent: {:?}", response.message_ids),
        Err(Error::Api { status, errors, .. }) if status.as_u16() == 401 => {
            eprintln!("Check the API token: {}", errors.join(", "))
        }
        Err(e) if e.status().is_some_and(|s| s.as_u16() == 429) => {
            eprintln!("Rate limited, retry after {:?}", e.retry_after())
        }
        Err(e) if e.is_timeout() => eprintln!("Timed out: {}", e),
        Err(Error::Invalid(message)) => eprintln!("Fix the email: {}", message),
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

- **`Error::Invalid`:** the data given to a call was rejected before anything was sent, such as an empty address, a field over its limit, or an empty account ID.
- **`Error::Config`:** a client setting was rejected: a base URL, a missing or invalid token, both tokens, a User-Agent, a timeout or a proxy URL.
- **`Error::Timeout`** and **`Error::Http`:** the request failed or timed out before a response came back, or while reading it. The reqwest error is the `source()`.
- **`Error::Api`:** the API answered with a failure: an HTTP error status (401, 403, 404, 422, 429, 5xx), or a 200 with `"success": false`. It has the `status`, the API's `errors`, the raw `body` (such as an HTML page from a proxy) and `retry_after` from the `Retry-After` header, in seconds.
- **`Error::Parse`:** a successful response wasn't the expected JSON; it has the raw `body`.
- **Helpers:** `status()`, `errors()`, `retry_after()` and `is_timeout()`, so common checks don't need a `match`.
- **Messages:** `to_string()` gives the same messages as before, such as `Failed to send email: request timed out`.
- **Matching:** variants and fields may be added later, so a `match` needs a `_` arm, and struct variants need `..`.
- **Compatibility:** `Error` implements `std::error::Error` and is `Send + Sync`, so `?` into `Box<dyn std::error::Error>` or `anyhow::Error` works. `mailtrap::Result<T>` is `Result<T, mailtrap::Error>`.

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

You can send emails to multiple recipients in a batch, and use templates with variable substitution. For marketing mail, send the batch through a client built with `bulk(true)` (see [the bulk stream](#client-region-timeout-proxy-base-urls-and-bulk-stream)).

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
assert_eq!(mailtrap::user_agent(), "my-app/1.2 (https://example.com)");
```

The value applies to every request made after the call, from any thread. An empty value, or one that isn't a valid HTTP header value, is rejected and the current value is kept. `mailtrap::user_agent()` returns the value in use. A `Client` built with `.user_agent(...)` sends its own value instead.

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
        None, // Default API URL (https://mailtrap.io/); EU accounts: Some(mailtrap::Region::Eu.api_url())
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
        None, // Default API URL (https://mailtrap.io/); EU accounts: Some(mailtrap::Region::Eu.api_url())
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
        None, // Default API URL (https://mailtrap.io/); EU accounts: Some(mailtrap::Region::Eu.api_url())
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
- **Typed Errors**: `mailtrap::Error` tells validation, client settings, timeouts, network failures and API rejections apart, with the HTTP status, the API's errors and `Retry-After`.
- **Shared Client**: One `Client` with a connection pool, credentials, base URLs, timeout and proxy settings.
- **Bulk Stream**: Send through Mailtrap's bulk stream with `ClientBuilder::bulk(true)`.
- **Regions**: Accounts in the EU region use `ClientBuilder::region(Region::Eu)` for every host.
- **User-Agent**: Sent on every request, as Mailtrap asks, and configurable with `set_user_agent` or `ClientBuilder::user_agent`.
- **Account Management**: List all accounts available to the authenticated user.
- **Access Control**: Manage and inspect account access permissions.

## License

This project is licensed under the MIT License - see the [LICENSE](https://github.com/m3talsmith/mailtrap/blob/main/LICENSE) file for details.
