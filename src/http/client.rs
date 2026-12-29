//! The shared [`Client`] every request goes through, and the `User-Agent` it sends.
//!
//! A [`Client`] holds one connection pool, the credentials, the base URLs, and the
//! timeout and proxy settings. Build it once with [`Client::builder`] and reuse it (it's
//! cheap to clone). The older per-call functions, such as [`Email::send`](crate::Email::send),
//! build a client from their arguments around one shared connection pool.
//!
//! Mailtrap's API documentation asks clients to send a `User-Agent`:
//!
//! > Use a normal HTTP client `User-Agent` (as typical browsers and `curl` do); bare
//! > requests without one may be blocked by edge protection.
//!
//! Every request this crate makes sends [`DEFAULT_USER_AGENT`], unless you set your own
//! with [`set_user_agent`] or [`ClientBuilder::user_agent`].

use crate::error::errors::{Error, Result, config, retry_after};
use reqwest::header::{
    AUTHORIZATION, HeaderMap, HeaderName, HeaderValue, USER_AGENT as USER_AGENT_HEADER,
};
use reqwest::{Method, Proxy, RequestBuilder, Url};
use std::fmt;
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

/// The default base URL for sending: the transactional stream,
/// [`Region::Us`]'s [`send_url`](Region::send_url). For the EU region, use
/// [`ClientBuilder::region`].
pub const DEFAULT_SEND_URL: &str = "https://send.api.mailtrap.io/";

/// The default base URL for the bulk stream, used instead of the send URL after
/// [`ClientBuilder::bulk`]: [`Region::Us`]'s [`bulk_url`](Region::bulk_url).
pub const DEFAULT_BULK_URL: &str = "https://bulk.api.mailtrap.io/";

/// The default base URL for the general API (accounts and account access):
/// [`Region::Us`]'s [`api_url`](Region::api_url).
pub const DEFAULT_API_URL: &str = "https://mailtrap.io/";

/// The region a Mailtrap account is hosted in. Each region has its own hosts; use the
/// account's region, since an EU account's token gets a 401 from the default general
/// API, `https://mailtrap.io/`. Set it with [`ClientBuilder::region`].
///
/// | | [`Region::Us`] (default) | [`Region::Eu`] |
/// |---|---|---|
/// | [`send_url`](Region::send_url) | `https://send.api.mailtrap.io/` | `https://send.api.eu.mailtrap.io/` |
/// | [`bulk_url`](Region::bulk_url) | `https://bulk.api.mailtrap.io/` | `https://bulk.api.eu.mailtrap.io/` |
/// | [`api_url`](Region::api_url) | `https://mailtrap.io/` | `https://eu.mailtrap.io/` |
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Region {
    /// The default region, at `mailtrap.io`.
    #[default]
    Us,
    /// The EU region, at `eu.mailtrap.io`.
    Eu,
}

impl Region {
    /// The base URL for transactional sending in this region.
    pub const fn send_url(self) -> &'static str {
        match self {
            Region::Us => DEFAULT_SEND_URL,
            Region::Eu => "https://send.api.eu.mailtrap.io/",
        }
    }

    /// The base URL for the bulk stream in this region.
    pub const fn bulk_url(self) -> &'static str {
        match self {
            Region::Us => DEFAULT_BULK_URL,
            Region::Eu => "https://bulk.api.eu.mailtrap.io/",
        }
    }

    /// The base URL for the general API (accounts and account access) in this region.
    pub const fn api_url(self) -> &'static str {
        match self {
            Region::Us => DEFAULT_API_URL,
            Region::Eu => "https://eu.mailtrap.io/",
        }
    }
}

/// The default timeout for a whole request, from connecting until the response body is
/// read: 60 seconds. Change it with [`ClientBuilder::timeout`], or turn it off with
/// [`ClientBuilder::no_timeout`].
///
/// It's long enough for a large batch on a normal connection; raise it to upload a batch
/// near the 50 MB limit over a slow one.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

/// The default timeout for connecting: 10 seconds. Change it with
/// [`ClientBuilder::connect_timeout`].
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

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

static USER_AGENT: RwLock<HeaderValue> = RwLock::new(HeaderValue::from_static(DEFAULT_USER_AGENT));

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
pub fn set_user_agent(user_agent: &str) -> Result<()> {
    let user_agent = check_user_agent(user_agent)?;
    *USER_AGENT.write().unwrap_or_else(|e| e.into_inner()) = user_agent;
    Ok(())
}

/// Trims a `User-Agent` and turns it into a header value, rejecting an empty one or an
/// invalid one.
fn check_user_agent(user_agent: &str) -> Result<HeaderValue> {
    let user_agent = user_agent.trim();
    if user_agent.is_empty() {
        return Err(config!("User-Agent is empty"));
    }
    HeaderValue::from_str(user_agent).map_err(|e| config!("Invalid User-Agent: {}", e))
}

/// The global `User-Agent` header value.
fn global_user_agent() -> HeaderValue {
    USER_AGENT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Returns the `User-Agent` in use: the one set with [`set_user_agent`], or
/// [`DEFAULT_USER_AGENT`].
pub fn user_agent() -> String {
    // The value came from a `&str`, so its bytes are valid UTF-8.
    String::from_utf8_lossy(global_user_agent().as_bytes()).into_owned()
}

/// Parses a base URL, such as `https://send.api.mailtrap.io/` or
/// `https://proxy.example.com/mailtrap/`, and makes sure it ends in `/`, so endpoint
/// paths are joined onto it instead of replacing its last segment.
///
/// A full endpoint, such as `https://bulk.api.mailtrap.io/api/send`, is rejected: joining
/// `api/batch` onto it would call the wrong endpoint. A prefix that merely contains an
/// `api` segment, such as `https://gateway.example.com/api/mailtrap/`, is allowed.
pub(crate) fn base_url(url: &str) -> Result<Url> {
    let url = url.trim();
    if url.is_empty() {
        return Err(config!("URL is empty"));
    }
    let mut parsed = Url::parse(url).map_err(|e| config!("Invalid URL: {}", e))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(config!(
            "Invalid URL: {} must start with http:// or https://",
            url
        ));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(config!(
            "Invalid URL: {} must not have a query or fragment",
            url
        ));
    }
    if is_endpoint_path(&parsed) {
        return Err(config!(
            "Invalid URL: {} must be a base URL, such as https://send.api.mailtrap.io/, without the /api/... endpoint path",
            url
        ));
    }
    if !parsed.path().ends_with('/') {
        let path = format!("{}/", parsed.path());
        parsed.set_path(&path);
    }
    Ok(parsed)
}

/// The API paths that follow `api/`: a base URL that already contains one of them is a
/// full endpoint.
///
/// Keep this in step with the endpoints: when you add one under a new `api/<name>`
/// path, such as `api/email_logs`, add `<name>` here, so a base URL that ends in that
/// endpoint is rejected too.
const ENDPOINT_NAMES: &[&str] = &["send", "batch", "accounts"];

/// Returns `true` when the path ends in `api`, or contains `api/send`, `api/batch` or
/// `api/accounts`.
fn is_endpoint_path(url: &Url) -> bool {
    let segments: Vec<&str> = url
        .path_segments()
        .map(|segments| segments.filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    segments.last() == Some(&"api")
        || segments
            .windows(2)
            .any(|pair| pair[0] == "api" && ENDPOINT_NAMES.contains(&pair[1]))
}

/// Appends path segments, such as `["api", "accounts", account_id]`, to a base URL from
/// [`base_url`]. Each segment is percent-encoded, so an ID with `/`, `?` or `#` stays a
/// single segment instead of changing the path or adding a query.
pub(crate) fn endpoint(base: &Url, segments: &[&str]) -> Result<Url> {
    let mut url = base.clone();
    url.path_segments_mut()
        .map_err(|_| config!("Invalid URL: {} can't be a base URL", base))?
        .pop_if_empty()
        .extend(segments);
    Ok(url)
}

/// A Mailtrap API client: one connection pool, the credentials, the base URLs, and the
/// timeout and proxy settings, shared by every request made through it.
///
/// Build it once with [`Client::builder`] (or [`Client::new`] for the defaults) and
/// reuse it. Cloning is cheap: clones share the connection pool.
///
/// ```rust,no_run
/// use mailtrap::{Client, Email, Region};
/// use std::time::Duration;
///
/// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
/// let client = Client::builder()
///     .api_key("YOUR_API_TOKEN")
///     .region(Region::Eu)
///     .timeout(Duration::from_secs(30))
///     .proxy("http://proxy.example.com:3128")
///     .build()?;
///
/// let email = Email::new()
///     .from("sender@example.com")
///     .to("recipient@example.com")
///     .subject("Hello")
///     .text("Sent through a shared client.");
/// let response = client.send(&email).await?;
/// println!("{:?}", response.message_ids);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    /// `Api-Token` and/or `Authorization`, checked and marked sensitive in `build`.
    auth_headers: HeaderMap,
    user_agent: Option<HeaderValue>,
    region: Region,
    pub(crate) send_url: Url,
    bulk_url: Url,
    bulk: bool,
    pub(crate) api_url: Url,
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("credentials", &"<redacted>")
            .field("user_agent", &self.user_agent)
            .field("region", &self.region)
            .field("send_url", &self.send_url.as_str())
            .field("bulk_url", &self.bulk_url.as_str())
            .field("bulk", &self.bulk)
            .field("api_url", &self.api_url.as_str())
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Creates a client that authenticates with an API token (sent as `Api-Token`) and
    /// uses the default URLs, the default timeouts ([`DEFAULT_TIMEOUT`] and
    /// [`DEFAULT_CONNECT_TIMEOUT`]), and the proxy from the environment, if any.
    pub fn new(api_key: &str) -> Result<Self> {
        Self::builder().api_key(api_key).build()
    }

    /// Starts a [`ClientBuilder`].
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// The region set with [`ClientBuilder::region`] ([`Region::Us`] by default). The
    /// URL getters show the hosts actually in use, since an explicit URL overrides the
    /// region's.
    pub fn region(&self) -> Region {
        self.region
    }

    /// The base URL for transactional sending, such as `https://send.api.mailtrap.io/`.
    /// It isn't used after [`ClientBuilder::bulk`]: see [`bulk_url`](Client::bulk_url).
    pub fn send_url(&self) -> &str {
        self.send_url.as_str()
    }

    /// The base URL for the bulk stream, such as `https://bulk.api.mailtrap.io/`. It's
    /// used only after [`ClientBuilder::bulk`].
    pub fn bulk_url(&self) -> &str {
        self.bulk_url.as_str()
    }

    /// Whether [`send`](Client::send) and [`send_batch`](Client::send_batch) go to the
    /// bulk stream ([`bulk_url`](Client::bulk_url)) instead of the transactional one
    /// ([`send_url`](Client::send_url)).
    pub fn bulk(&self) -> bool {
        self.bulk
    }

    /// The base URL that sending uses: the bulk URL after [`ClientBuilder::bulk`], the
    /// send URL otherwise.
    pub(crate) fn sending_url(&self) -> &Url {
        if self.bulk {
            &self.bulk_url
        } else {
            &self.send_url
        }
    }

    /// The base URL for the general API, such as `https://mailtrap.io/`.
    pub fn api_url(&self) -> &str {
        self.api_url.as_str()
    }

    /// The timeout for a whole request: [`DEFAULT_TIMEOUT`] unless set, and `None` after
    /// [`ClientBuilder::no_timeout`] or with your own
    /// [`http_client`](ClientBuilder::http_client) (whose settings this client can't see).
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout
    }

    /// The timeout for connecting: [`DEFAULT_CONNECT_TIMEOUT`] unless set, and `None`
    /// with your own [`http_client`](ClientBuilder::http_client).
    pub fn connect_timeout(&self) -> Option<Duration> {
        self.connect_timeout
    }

    /// Builds a client from the arguments of the per-call functions, such as
    /// [`Email::send`](crate::Email::send). They take no timeout or proxy settings, so
    /// they all share one default `reqwest::Client`, with the default timeouts, and with
    /// it one connection pool.
    pub(crate) fn from_args(
        send_url: Option<&str>,
        api_url: Option<&str>,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
    ) -> Result<Self> {
        let mut builder = Self::builder().http_client(default_http_client()?);
        if let Some(url) = send_url {
            builder = builder.send_url(url);
        }
        if let Some(url) = api_url {
            builder = builder.api_url(url);
        }
        if let Some(key) = api_key {
            builder = builder.api_key(key);
        }
        if let Some(token) = bearer_token {
            builder = builder.bearer_token(token);
        }
        let mut client = builder.build()?;
        // `default_http_client` has the default timeouts.
        client.timeout = Some(DEFAULT_TIMEOUT);
        client.connect_timeout = Some(DEFAULT_CONNECT_TIMEOUT);
        Ok(client)
    }

    /// Starts a request with the `User-Agent` and credentials.
    pub(crate) fn request(&self, method: Method, url: Url) -> RequestBuilder {
        let user_agent = self.user_agent.clone().unwrap_or_else(global_user_agent);
        self.http
            .request(method, url)
            .headers(self.auth_headers.clone())
            .header(USER_AGENT_HEADER, user_agent)
    }
}

/// The `reqwest::Client` shared by the per-call functions, built on first use. It reads
/// the proxy from the environment then, so a later change to `HTTPS_PROXY` and the like
/// doesn't reach it; use a [`Client`] to set the proxy yourself.
fn default_http_client() -> Result<reqwest::Client> {
    static DEFAULT_HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = DEFAULT_HTTP_CLIENT.get() {
        return Ok(client.clone());
    }
    // Built outside `get_or_init` so a failure is returned instead of cached.
    let client = reqwest::Client::builder()
        .timeout(DEFAULT_TIMEOUT)
        .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
        .build()
        .map_err(|e| config!("Failed to build HTTP client: {}", e))?;
    Ok(DEFAULT_HTTP_CLIENT.get_or_init(|| client).clone())
}

/// A response read in full: the status, the `Retry-After` header and the body text.
pub(crate) struct RawResponse {
    pub(crate) status: reqwest::StatusCode,
    retry_after: Option<Duration>,
    body: String,
}

/// Reads a response in full. A failure while reading, such as a timeout, is reported as
/// `<context>: failed to read response: ...`.
pub(crate) async fn read_response(
    response: reqwest::Response,
    context: &str,
) -> Result<RawResponse> {
    let status = response.status();
    let retry_after = retry_after(response.headers());
    let body = response
        .text()
        .await
        .map_err(|e| Error::request(format!("{}: failed to read response", context), e))?;
    Ok(RawResponse {
        status,
        retry_after,
        body,
    })
}

impl RawResponse {
    /// Parses the body as JSON, or returns [`Error::Parse`] with the raw body.
    pub(crate) fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_str(&self.body).map_err(|source| Error::Parse {
            source,
            body: self.body.clone(),
        })
    }

    /// An [`Error::Api`] for this response, with the API's `errors` (empty when the body
    /// had none, so the message shows the status and the raw body instead).
    pub(crate) fn api_error(self, context: &str, errors: Vec<String>) -> Error {
        Error::Api {
            context: context.to_string(),
            status: self.status,
            errors,
            body: self.body,
            retry_after: self.retry_after,
        }
    }
}

/// Builds a header value for a credential, marked sensitive so the HTTP stack treats it
/// as a secret (for example, it's never added to HTTP/2 header compression tables).
fn sensitive_header(value: &str) -> Result<HeaderValue, reqwest::header::InvalidHeaderValue> {
    let mut value = HeaderValue::from_str(value)?;
    value.set_sensitive(true);
    Ok(value)
}

/// Builds a [`Client`]. Every setting is checked in [`build`](ClientBuilder::build),
/// which returns an error instead of panicking.
///
/// Exactly one of [`api_key`](ClientBuilder::api_key) or
/// [`bearer_token`](ClientBuilder::bearer_token) is required; everything else is
/// optional.
#[derive(Clone, Default)]
pub struct ClientBuilder {
    api_key: Option<String>,
    bearer_token: Option<String>,
    user_agent: Option<String>,
    region: Region,
    send_url: Option<String>,
    bulk_url: Option<String>,
    bulk: bool,
    api_url: Option<String>,
    timeout: Option<Duration>,
    no_timeout: bool,
    connect_timeout: Option<Duration>,
    proxy: Option<String>,
    no_proxy: bool,
    http_client: Option<reqwest::Client>,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field(
                "bearer_token",
                &self.bearer_token.as_ref().map(|_| "<redacted>"),
            )
            .field("user_agent", &self.user_agent)
            .field("region", &self.region)
            .field("send_url", &self.send_url)
            .field("bulk_url", &self.bulk_url)
            .field("bulk", &self.bulk)
            .field("api_url", &self.api_url)
            .field("timeout", &self.timeout)
            .field("no_timeout", &self.no_timeout)
            .field("connect_timeout", &self.connect_timeout)
            .field("proxy", &self.proxy.as_ref().map(|_| "<redacted>"))
            .field("no_proxy", &self.no_proxy)
            .field("http_client", &self.http_client.is_some())
            .finish()
    }
}

impl ClientBuilder {
    /// Authenticates with an API token, sent in the `Api-Token` header. It's trimmed, so
    /// a trailing newline from a file or an environment variable is fine.
    ///
    /// Set this or [`bearer_token`](ClientBuilder::bearer_token), not both: setting both
    /// fails `build`.
    pub fn api_key(mut self, api_key: &str) -> Self {
        self.api_key = Some(api_key.to_string());
        self
    }

    /// Authenticates with an API token, sent as `Authorization: Bearer <token>`. It's
    /// trimmed, like [`api_key`](ClientBuilder::api_key).
    ///
    /// It takes the same API token as `api_key`, not a separate credential: Mailtrap
    /// accepts the token in either header. Use it when something in between, such as a
    /// gateway, only forwards `Authorization`. Setting both fails `build`.
    pub fn bearer_token(mut self, bearer_token: &str) -> Self {
        self.bearer_token = Some(bearer_token.to_string());
        self
    }

    /// Sets the `User-Agent` for this client, instead of the global one from
    /// [`user_agent`]. It's trimmed, and an empty or invalid value fails `build`.
    pub fn user_agent(mut self, user_agent: &str) -> Self {
        self.user_agent = Some(user_agent.to_string());
        self
    }

    /// Sets the region the account is hosted in (default [`Region::Us`]), which picks
    /// the default [`send_url`](ClientBuilder::send_url),
    /// [`bulk_url`](ClientBuilder::bulk_url) and [`api_url`](ClientBuilder::api_url).
    /// An EU account needs [`Region::Eu`] for accounts and access too, not just for
    /// sending: its token gets a 401 from the default general API.
    ///
    /// A URL set with `send_url`, `bulk_url` or `api_url` overrides the region's, in
    /// either order, such as a proxy in front of the EU host. The last `region` call
    /// wins.
    pub fn region(mut self, region: Region) -> Self {
        self.region = region;
        self
    }

    /// Sets the base URL for transactional sending (default: the
    /// [`region`](ClientBuilder::region)'s, [`DEFAULT_SEND_URL`] for [`Region::Us`]),
    /// such as `https://proxy.example.com/mailtrap`. For the bulk stream, use
    /// [`bulk`](ClientBuilder::bulk) and [`bulk_url`](ClientBuilder::bulk_url) instead.
    ///
    /// Give the base URL, not an endpoint: `api/send` and `api/batch` are joined onto
    /// it. A path prefix, such as `https://proxy.example.com/mailtrap`, is kept, with or
    /// without a trailing `/`. A full endpoint (a path ending in `api`, or containing
    /// `api/send`, `api/batch` or `api/accounts`, such as
    /// `https://bulk.api.mailtrap.io/api/send`), a query or a fragment fails `build`. A
    /// gateway prefix such as `https://gateway.example.com/api/mailtrap/` is fine.
    pub fn send_url(mut self, url: &str) -> Self {
        self.send_url = Some(url.to_string());
        self
    }

    /// Sends [`Client::send`] and [`Client::send_batch`] through the bulk stream
    /// ([`bulk_url`](ClientBuilder::bulk_url)) when `true`, or the transactional stream
    /// ([`send_url`](ClientBuilder::send_url)) when `false`, the default. Mailtrap meant
    /// the bulk stream for marketing and other high-volume mail.
    ///
    /// It takes a `bool`, so it can come from your configuration. The URL that isn't
    /// used is still checked, so both can be set from configuration too.
    pub fn bulk(mut self, bulk: bool) -> Self {
        self.bulk = bulk;
        self
    }

    /// Sets the base URL for the bulk stream (default: the
    /// [`region`](ClientBuilder::region)'s, [`DEFAULT_BULK_URL`] for [`Region::Us`]). It's
    /// used only after
    /// [`bulk(true)`](ClientBuilder::bulk). The rules are the same as for
    /// [`send_url`](ClientBuilder::send_url).
    pub fn bulk_url(mut self, url: &str) -> Self {
        self.bulk_url = Some(url.to_string());
        self
    }

    /// Sets the base URL for the general API (default: the
    /// [`region`](ClientBuilder::region)'s, [`DEFAULT_API_URL`] for [`Region::Us`]), used for
    /// accounts and account access. The rules are the same as for
    /// [`send_url`](ClientBuilder::send_url).
    pub fn api_url(mut self, url: &str) -> Self {
        self.api_url = Some(url.to_string());
        self
    }

    /// Sets a timeout for each whole request, from connecting until the response body
    /// is read, instead of [`DEFAULT_TIMEOUT`] (60 seconds). A request that takes longer
    /// fails with `request timed out` ([`Error::Timeout`]). It
    /// must be greater than zero. Overrides an earlier
    /// [`no_timeout`](ClientBuilder::no_timeout).
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self.no_timeout = false;
        self
    }

    /// Turns off the whole-request timeout, so a request can take as long as it needs.
    /// The connect timeout still applies. Overrides an earlier
    /// [`timeout`](ClientBuilder::timeout).
    pub fn no_timeout(mut self) -> Self {
        self.timeout = None;
        self.no_timeout = true;
        self
    }

    /// Sets a timeout for connecting only, instead of [`DEFAULT_CONNECT_TIMEOUT`] (10
    /// seconds). It must be greater than zero.
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = Some(timeout);
        self
    }

    /// Sends every request, HTTP and HTTPS, through this proxy, such as
    /// `http://proxy.example.com:3128` or `http://user:password@proxy.example.com:3128`
    /// (a `socks5://` URL needs reqwest's `socks` feature). An empty or invalid URL
    /// fails `build`.
    ///
    /// Without it, the proxy from the `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and
    /// `NO_PROXY` environment variables is used, if any. Overrides an earlier
    /// [`no_proxy`](ClientBuilder::no_proxy).
    pub fn proxy(mut self, proxy: &str) -> Self {
        self.proxy = Some(proxy.to_string());
        self.no_proxy = false;
        self
    }

    /// Uses no proxy, not even one from the environment. Overrides an earlier
    /// [`proxy`](ClientBuilder::proxy).
    pub fn no_proxy(mut self) -> Self {
        self.proxy = None;
        self.no_proxy = true;
        self
    }

    /// Uses your own `reqwest::Client`, for settings this builder doesn't have (TLS,
    /// HTTP/2, pool size, and so on). The `User-Agent` and credentials are still added
    /// to every request. Set the timeouts and proxy on your client instead: the default
    /// timeouts don't apply to it, and combining it with
    /// [`timeout`](ClientBuilder::timeout), [`no_timeout`](ClientBuilder::no_timeout),
    /// [`connect_timeout`](ClientBuilder::connect_timeout),
    /// [`proxy`](ClientBuilder::proxy) or [`no_proxy`](ClientBuilder::no_proxy) fails
    /// `build`.
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http_client = Some(client);
        self
    }

    /// Checks the settings and builds the [`Client`].
    pub fn build(self) -> Result<Client> {
        let region = self.region;
        let send_url = base_url(self.send_url.as_deref().unwrap_or(region.send_url()))?;
        let bulk_url = base_url(self.bulk_url.as_deref().unwrap_or(region.bulk_url()))?;
        let api_url = base_url(self.api_url.as_deref().unwrap_or(region.api_url()))?;

        if self.api_key.is_none() && self.bearer_token.is_none() {
            return Err(config!("API key or bearer token is required"));
        }
        // Both carry the same API token, and Mailtrap doesn't say which header wins when
        // both are sent, so two different tokens would fail or pass unpredictably.
        if self.api_key.is_some() && self.bearer_token.is_some() {
            return Err(config!("Set an API key or a bearer token, not both"));
        }
        // Credentials are trimmed: one read from a file, `pass` or an environment
        // variable often ends in a newline.
        let mut auth_headers = HeaderMap::new();
        if let Some(key) = self.api_key.as_deref().map(str::trim) {
            if key.is_empty() {
                return Err(config!("API key is empty"));
            }
            let value = sensitive_header(key).map_err(|e| config!("Invalid API key: {}", e))?;
            auth_headers.insert(HeaderName::from_static("api-token"), value);
        }
        if let Some(token) = self.bearer_token.as_deref().map(str::trim) {
            if token.is_empty() {
                return Err(config!("Bearer token is empty"));
            }
            let value = sensitive_header(&format!("Bearer {}", token))
                .map_err(|e| config!("Invalid bearer token: {}", e))?;
            auth_headers.insert(AUTHORIZATION, value);
        }

        let user_agent = self
            .user_agent
            .as_deref()
            .map(check_user_agent)
            .transpose()?;

        if self.timeout.is_some_and(|t| t.is_zero()) {
            return Err(config!("Timeout must be greater than zero"));
        }
        if self.connect_timeout.is_some_and(|t| t.is_zero()) {
            return Err(config!("Connect timeout must be greater than zero"));
        }

        let (http, timeout, connect_timeout) = match self.http_client {
            Some(client) => {
                if self.timeout.is_some()
                    || self.no_timeout
                    || self.connect_timeout.is_some()
                    || self.proxy.is_some()
                    || self.no_proxy
                {
                    return Err(config!(
                        "timeout, no_timeout, connect_timeout, proxy and no_proxy can't be combined with http_client: set them on your reqwest client"
                    ));
                }
                (client, None, None)
            }
            None => {
                let timeout = if self.no_timeout {
                    None
                } else {
                    Some(self.timeout.unwrap_or(DEFAULT_TIMEOUT))
                };
                let connect_timeout = self.connect_timeout.unwrap_or(DEFAULT_CONNECT_TIMEOUT);
                let mut builder = reqwest::Client::builder().connect_timeout(connect_timeout);
                if let Some(timeout) = timeout {
                    builder = builder.timeout(timeout);
                }
                if let Some(proxy) = &self.proxy {
                    let proxy = proxy.trim();
                    if proxy.is_empty() {
                        return Err(config!("Proxy URL is empty"));
                    }
                    let proxy =
                        Proxy::all(proxy).map_err(|e| config!("Invalid proxy URL: {}", e))?;
                    builder = builder.proxy(proxy);
                }
                if self.no_proxy {
                    builder = builder.no_proxy();
                }
                let http = builder
                    .build()
                    .map_err(|e| config!("Failed to build HTTP client: {}", e))?;
                (http, timeout, Some(connect_timeout))
            }
        };

        Ok(Client {
            http,
            auth_headers,
            user_agent,
            region,
            send_url,
            bulk_url,
            bulk: self.bulk,
            api_url,
            timeout,
            connect_timeout,
        })
    }
}

/// Helpers for tests that read or change the `User-Agent`. The setting is global, so
/// every such test takes `USER_AGENT_LOCK`, and its guard puts the default back when
/// it's dropped, even if the test fails. Tests that don't look at the `User-Agent`
/// don't need it.
#[cfg(test)]
pub(crate) mod test_lock {
    use super::{DEFAULT_USER_AGENT, HeaderValue, USER_AGENT};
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
        *USER_AGENT.write().unwrap_or_else(|e| e.into_inner()) =
            HeaderValue::from_static(DEFAULT_USER_AGENT);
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
