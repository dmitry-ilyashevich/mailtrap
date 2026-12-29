use crate::error::errors::{Error, Result, invalid};
use crate::http::client::{Client, endpoint, read_response};
use reqwest::{Method, Url};
use serde::{Deserialize, Serialize, de::Deserializer, ser::Serializer};
use std::fmt::{self, Display};

/// Builds the accounts URL on a base URL from `base_url`.
fn accounts_url(base: &Url) -> Result<Url, Error> {
    endpoint(base, &["api", "accounts"])
}

/// Represents the level of access granted to an account.
#[derive(Debug, PartialEq)]
pub enum AccountAccessLevel {
    /// Full ownership access (level 1000).
    AccountOwner,
    /// Administrative access (level 100).
    Admin,
    /// Viewer access (level 10).
    Viewer,
}

impl AccountAccessLevel {
    /// Creates a new `AccountAccessLevel` from an integer value.
    ///
    /// # Arguments
    ///
    /// * `access_level` - The integer representation of the access level.
    pub fn new(access_level: i64) -> Result<Self, Error> {
        match access_level {
            1000 => Ok(Self::AccountOwner),
            100 => Ok(Self::Admin),
            10 => Ok(Self::Viewer),
            _ => Err(invalid!("Invalid access level: {}", access_level)),
        }
    }

    /// Returns the integer representation of the access level.
    pub fn to_int(&self) -> i64 {
        match self {
            Self::AccountOwner => 1000,
            Self::Admin => 100,
            Self::Viewer => 10,
        }
    }

    /// Creates a new `AccountAccessLevel` from an integer.
    pub fn from_int(access_level: i64) -> Result<Self, Error> {
        Self::new(access_level)
    }

    /// Returns the string representation of the access level.
    pub fn to_string(&self) -> String {
        match self {
            Self::AccountOwner => "account_owner".to_string(),
            Self::Admin => "admin".to_string(),
            Self::Viewer => "viewer".to_string(),
        }
    }

    /// Creates a new `AccountAccessLevel` from a string representation of the integer value.
    pub fn from_string(access_level: String) -> Result<Self, Error> {
        let access_level = access_level
            .trim()
            .parse::<i64>()
            .map_err(|_| invalid!("Invalid access level: {}", access_level))?;
        Self::new(access_level)
    }

    /// Creates a new `AccountAccessLevel` from a string slice representation of the integer value.
    pub fn from_str(access_level: &str) -> Result<Self, Error> {
        let access_level = access_level
            .trim()
            .parse::<i64>()
            .map_err(|_| invalid!("Invalid access level: {}", access_level))?;
        Self::new(access_level)
    }
}

impl Display for AccountAccessLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

impl Serialize for AccountAccessLevel {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_i64(self.to_int())
    }
}

impl<'de> Deserialize<'de> for AccountAccessLevel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let access_level = i64::deserialize(deserializer)?;
        Self::new(access_level).map_err(serde::de::Error::custom)
    }
}

/// Represents an error response from the account API.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccountErrorResponse {
    /// The error message.
    pub error: String,
}

/// Represents a Mailtrap account.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Account {
    /// The account ID.
    pub id: i64,
    /// The account name.
    pub name: String,
    /// The access levels granted to the account.
    pub access_levels: Vec<AccountAccessLevel>,
}

impl Account {
    /// Creates a new `Account` from an integer value.
    ///
    /// # Arguments
    ///
    /// * `id` - The integer representation of the account ID.
    /// * `name` - The string representation of the account name.
    /// * `access_levels` - The vector of `AccountAccessLevel` values.
    pub fn new(id: i64, name: String, access_levels: Vec<AccountAccessLevel>) -> Self {
        Self {
            id,
            name,
            access_levels,
        }
    }
}

/// Client for the Accounts API.
///
/// This struct provides methods to interact with the Accounts API endpoints.
pub struct Accounts {}

impl Accounts {
    /// Creates a new `Accounts` client instance.
    pub fn new() -> Self {
        Self {}
    }

    /// Lists accounts.
    ///
    /// # Arguments
    ///
    /// * `api_url` - Optional custom API URL. If not provided, [`DEFAULT_API_URL`](crate::DEFAULT_API_URL) will be used; for an account in the EU region, pass [`Region::Eu.api_url()`](crate::Region::api_url). It must be a base URL, not an endpoint: see [`ClientBuilder::api_url`](crate::ClientBuilder::api_url).
    /// * `api_key` - Optional API token, sent in the `Api-Token` header.
    /// * `bearer_token` - Optional API token (the same token), sent as `Authorization: Bearer`.
    ///
    /// Exactly one of `api_key` or `bearer_token` must be provided: both is an error.
    ///
    /// Builds a [`Client`] for this call, sharing one connection pool with the other
    /// per-call functions, with the default timeouts. To change them or set a proxy, build a `Client` once and call [`Client::list_accounts`](crate::Client::list_accounts).
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a vector of `Account`s on success, or an `Error` on failure.
    pub async fn list(
        &self,
        api_url: Option<&str>,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
    ) -> Result<Vec<Account>, Error> {
        let client = Client::from_args(None, api_url, api_key, bearer_token)?;
        client.list_accounts().await
    }
}

impl Client {
    /// Lists the accounts the token has access to, from `api/accounts` on the client's
    /// API URL.
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a vector of `Account`s on success, or an `Error` on failure.
    pub async fn list_accounts(&self) -> Result<Vec<Account>, Error> {
        let url = accounts_url(&self.api_url)?;
        let response = self
            .request(Method::GET, url)
            .send()
            .await
            .map_err(|e| Error::request("Failed to list accounts", e))?;

        const CONTEXT: &str = "Failed to list accounts";
        let raw = read_response(response, CONTEXT).await?;

        if !raw.status.is_success() {
            let errors = match raw.status.as_u16() {
                401 => raw
                    .json::<AccountErrorResponse>()
                    .map(|body| vec![body.error])
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            return Err(raw.api_error(CONTEXT, errors));
        }

        raw.json()
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::http::client::{DEFAULT_API_URL, base_url};

    #[test]
    fn test_default_accounts_url() {
        let url = accounts_url(&base_url(DEFAULT_API_URL).unwrap());
        assert_eq!(url.unwrap().to_string(), "https://mailtrap.io/api/accounts");
    }

    #[test]
    fn test_accounts_url() {
        let url = accounts_url(&base_url("https://example.com/").unwrap());
        assert_eq!(url.unwrap().to_string(), "https://example.com/api/accounts");
    }
}
