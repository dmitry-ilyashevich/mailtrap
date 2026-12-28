//! The crate's [`Error`] type, so callers can tell a rejected request (401, 422, 429) from
//! a timeout or a validation error, and read the status, the API's errors and
//! `Retry-After`, instead of matching on text.

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use std::time::Duration;

/// A `Result` whose error is this crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong in this crate.
///
/// Each variant's message is what `to_string()` gives. Match on the variant, or use the
/// helpers ([`status`](Error::status), [`errors`](Error::errors),
/// [`retry_after`](Error::retry_after), [`is_timeout`](Error::is_timeout)), instead of
/// on the text. New variants and fields may be added, so a `match` needs a `_` arm and
/// struct variants need `..`.
///
/// ```rust,no_run
/// use mailtrap::{Client, Email, Error};
///
/// # async fn run(client: Client, email: Email) {
/// match client.send(&email).await {
///     Ok(response) => println!("Sent: {:?}", response.message_ids),
///     Err(Error::Api { status, errors, .. }) if status.as_u16() == 401 => {
///         eprintln!("Check the API token: {}", errors.join(", "))
///     }
///     Err(e) if e.status().is_some_and(|s| s.as_u16() == 429) => {
///         eprintln!("Rate limited, retry after {:?}", e.retry_after())
///     }
///     Err(Error::Invalid(message)) => eprintln!("Fix the email: {}", message),
///     Err(e) => eprintln!("Error: {}", e),
/// }
/// # }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The data given to a call was rejected before anything was sent: an empty or
    /// missing address, a field over its limit, a subject with a template, an empty
    /// account ID, an unknown content type, and so on.
    #[error("{0}")]
    Invalid(String),

    /// A client setting was rejected: a base URL, a missing, empty or invalid token, both
    /// tokens, a `User-Agent`, a timeout or a proxy URL.
    #[error("{0}")]
    Config(String),

    /// The request, or reading its response, took longer than the client's timeout.
    #[error("{context}: request timed out")]
    #[non_exhaustive]
    Timeout {
        /// What was being done, such as `Failed to send email`.
        context: String,
        /// The underlying reqwest error.
        #[source]
        source: reqwest::Error,
    },

    /// The request failed before a response came back (connecting, TLS, a proxy), or
    /// reading the response failed.
    #[error("{context}: {source}")]
    #[non_exhaustive]
    Http {
        /// What was being done, such as `Failed to send email`.
        context: String,
        /// The underlying reqwest error.
        #[source]
        source: reqwest::Error,
    },

    /// The API answered with a failure: an HTTP error status (401, 403, 404, 422, 429,
    /// 5xx), or a 200 with `"success": false`.
    #[error("{context}: {}", api_detail(.status, .errors, .body))]
    #[non_exhaustive]
    Api {
        /// What was being done, such as `Failed to send email`.
        context: String,
        /// The HTTP status.
        status: StatusCode,
        /// The API's error messages, if the body had any.
        errors: Vec<String>,
        /// The raw response body, such as an HTML error page from a proxy.
        body: String,
        /// The `Retry-After` header, in seconds, if the API sent one (as on a 429).
        retry_after: Option<Duration>,
    },

    /// A successful response's body wasn't the JSON this crate expects.
    #[error("Failed to parse response: {source} (body: {body})")]
    #[non_exhaustive]
    Parse {
        /// The JSON error.
        #[source]
        source: serde_json::Error,
        /// The raw response body.
        body: String,
    },
}

/// The text after the context in an [`Error::Api`] message: the API's errors, or the
/// status and the raw body when there are none.
pub(crate) fn api_detail(status: &StatusCode, errors: &[String], body: &str) -> String {
    if !errors.is_empty() {
        errors.join(": ")
    } else if body.trim().is_empty() {
        status.to_string()
    } else {
        format!("{} {}", status, body)
    }
}

impl Error {
    /// The HTTP status of an [`Error::Api`], such as 401, 422 or 429.
    pub fn status(&self) -> Option<StatusCode> {
        match self {
            Error::Api { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// The API's error messages of an [`Error::Api`]; empty for any other error.
    pub fn errors(&self) -> &[String] {
        match self {
            Error::Api { errors, .. } => errors,
            _ => &[],
        }
    }

    /// The `Retry-After` of an [`Error::Api`], if the API sent one in seconds.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Error::Api { retry_after, .. } => *retry_after,
            _ => None,
        }
    }

    /// Whether the request, or reading its response, timed out.
    pub fn is_timeout(&self) -> bool {
        matches!(self, Error::Timeout { .. })
    }

    /// A reqwest error, as [`Error::Timeout`] when it timed out and [`Error::Http`]
    /// otherwise.
    pub(crate) fn request(context: impl Into<String>, source: reqwest::Error) -> Self {
        let context = context.into();
        if source.is_timeout() {
            Error::Timeout { context, source }
        } else {
            Error::Http { context, source }
        }
    }
}

/// The `Retry-After` header in seconds. The HTTP-date form isn't parsed.
pub(crate) fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
        .map(Duration::from_secs)
}

/// Builds an [`Error::Invalid`] from `format!` arguments.
macro_rules! invalid {
    ($($arg:tt)*) => {
        $crate::error::errors::Error::Invalid(format!($($arg)*))
    };
}
pub(crate) use invalid;

/// Builds an [`Error::Config`] from `format!` arguments.
macro_rules! config {
    ($($arg:tt)*) => {
        $crate::error::errors::Error::Config(format!($($arg)*))
    };
}
pub(crate) use config;
