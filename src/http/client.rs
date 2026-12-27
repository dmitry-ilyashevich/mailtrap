//! The HTTP client used by every request, and its `User-Agent`.
//!
//! Mailtrap's API documentation asks clients to send a `User-Agent`:
//!
//! > Use a normal HTTP client `User-Agent` (as typical browsers and `curl` do); bare
//! > requests without one may be blocked by edge protection.
//!
//! Every request this crate makes sends [`DEFAULT_USER_AGENT`], unless you set your own
//! with [`set_user_agent`].

use anyhow::{Error, anyhow};
use reqwest::Client;
use reqwest::header::HeaderValue;
use std::sync::RwLock;

/// The `User-Agent` sent when none is set with [`set_user_agent`]:
/// `mailtrap-rust/<version> (<repository>)`, built from `Cargo.toml`.
///
/// Mailtrap's API documentation asks for one: "Use a normal HTTP client `User-Agent`
/// (as typical browsers and `curl` do); bare requests without one may be blocked by edge
/// protection."
pub const DEFAULT_USER_AGENT: &str = concat!(
    "mailtrap-rust/",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

static USER_AGENT: RwLock<Option<String>> = RwLock::new(None);

/// Sets the `User-Agent` for every request this crate makes from now on, replacing
/// [`DEFAULT_USER_AGENT`].
///
/// Mailtrap's API documentation asks clients to send one: "Use a normal HTTP client
/// `User-Agent` (as typical browsers and `curl` do); bare requests without one may be
/// blocked by edge protection." Set your own to identify your application.
///
/// The setting is global: call it once at startup. An empty value, or one that isn't a
/// valid HTTP header value (such as one with a newline), is rejected and the current
/// value is kept.
///
/// ```rust
/// mailtrap::set_user_agent("my-app/1.2 (https://example.com)").expect("valid User-Agent");
/// assert_eq!(mailtrap::user_agent(), "my-app/1.2 (https://example.com)");
/// ```
pub fn set_user_agent(user_agent: &str) -> Result<(), Error> {
    let user_agent = user_agent.trim();
    if user_agent.is_empty() {
        return Err(anyhow!("User-Agent is empty"));
    }
    HeaderValue::from_str(user_agent).map_err(|e| anyhow!("Invalid User-Agent: {}", e))?;
    *USER_AGENT.write().unwrap_or_else(|e| e.into_inner()) = Some(user_agent.to_string());
    Ok(())
}

/// Returns the `User-Agent` in use: the one set with [`set_user_agent`], or
/// [`DEFAULT_USER_AGENT`].
pub fn user_agent() -> String {
    USER_AGENT
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| DEFAULT_USER_AGENT.to_string())
}

/// Builds the HTTP client for a request, with the current `User-Agent`.
pub(crate) fn http_client() -> Result<Client, Error> {
    Client::builder()
        .user_agent(user_agent())
        .build()
        .map_err(|e| anyhow!("Failed to build HTTP client: {}", e))
}

/// Helpers for tests that read or change the `User-Agent`. The setting is global, so
/// every such test takes `USER_AGENT_LOCK`, and its guard puts the default back when
/// it's dropped, even if the test fails. Tests that don't look at the `User-Agent`
/// don't need it.
#[cfg(test)]
pub(crate) mod test_lock {
    use super::USER_AGENT;
    use tokio::sync::{Mutex, MutexGuard};

    static USER_AGENT_LOCK: Mutex<()> = Mutex::const_new(());

    /// Holds the lock; puts the default `User-Agent` back when dropped.
    pub(crate) struct DefaultUserAgentGuard {
        _lock: MutexGuard<'static, ()>,
    }

    impl Drop for DefaultUserAgentGuard {
        fn drop(&mut self) {
            reset_user_agent();
        }
    }

    fn reset_user_agent() {
        *USER_AGENT.write().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Takes the lock from an async test. The `User-Agent` is the default while the
    /// guard lives, unless the test sets its own.
    pub(crate) async fn lock_user_agent() -> DefaultUserAgentGuard {
        let lock = USER_AGENT_LOCK.lock().await;
        reset_user_agent();
        DefaultUserAgentGuard { _lock: lock }
    }

    /// Takes the lock from a non-async test.
    pub(crate) fn lock_user_agent_blocking() -> DefaultUserAgentGuard {
        let lock = USER_AGENT_LOCK.blocking_lock();
        reset_user_agent();
        DefaultUserAgentGuard { _lock: lock }
    }
}
