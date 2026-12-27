use crate::http::client::{Client, endpoint, request_error};
use anyhow::{Error, Result, anyhow};
use reqwest::{Method, Url};
use serde::{Deserialize, Serialize, de::Deserializer, ser::Serializer};
use std::fmt::{self, Display};

/// Builds the access list URL on a base URL from `base_url`, after checking the account
/// ID and the filters.
///
/// # Arguments
///
/// * `base` - The base URL of the API, such as `https://mailtrap.io/`.
/// * `account_id` - The ID of the account.
/// * `domain_ids` - Optional list of domain IDs to filter by.
/// * `inbox_ids` - Optional list of inbox IDs to filter by.
/// * `project_ids` - Optional list of project IDs to filter by.
///
/// # Returns
///
/// Returns a `Result` containing a `Url` on success, or an `Error` on failure.
fn access_url_with_params(
    base: &Url,
    account_id: &str,
    domain_ids: Option<Vec<&str>>,
    inbox_ids: Option<Vec<&str>>,
    project_ids: Option<Vec<&str>>,
) -> Result<Url, Error> {
    if account_id.is_empty() {
        return Err(anyhow!("Account ID is empty"));
    }
    check_ids(&domain_ids, "Domain IDs are empty")?;
    check_ids(&inbox_ids, "Inbox IDs are empty")?;
    check_ids(&project_ids, "Project IDs are empty")?;

    let mut url = endpoint(base, &["api", "accounts", account_id, "account_access"])?;
    let mut params = Vec::<String>::new();
    if let Some(domain_ids) = domain_ids {
        params.push(format!("domain_ids=[{}]", domain_ids.join(",")));
    }
    if let Some(inbox_ids) = inbox_ids {
        params.push(format!("inbox_ids=[{}]", inbox_ids.join(",")));
    }
    if let Some(project_ids) = project_ids {
        params.push(format!("project_ids=[{}]", project_ids.join(",")));
    }
    if !params.is_empty() {
        url.set_query(Some(&params.join("&")));
    }
    Ok(url)
}

/// Builds the remove access URL on a base URL from `base_url`, after checking the IDs.
///
/// # Arguments
///
/// * `base` - The base URL of the API, such as `https://mailtrap.io/`.
/// * `account_id` - The ID of the account.
/// * `account_access_id` - The ID of the account access.
///
/// # Returns
///
/// Returns a `Result` containing a `Url` on success, or an `Error` on failure.
fn remove_access_url_with_params(
    base: &Url,
    account_id: &str,
    account_access_id: &str,
) -> Result<Url, Error> {
    if account_id.is_empty() {
        return Err(anyhow!("Account ID is empty"));
    }
    if account_access_id.is_empty() {
        return Err(anyhow!("Account access ID is empty"));
    }
    endpoint(
        base,
        &[
            "api",
            "accounts",
            account_id,
            "account_accesses",
            account_access_id,
        ],
    )
}

/// Rejects a filter that is given but empty, or that contains an empty ID.
fn check_ids(ids: &Option<Vec<&str>>, message: &str) -> Result<(), Error> {
    if ids
        .as_ref()
        .is_some_and(|ids| ids.is_empty() || ids.iter().any(|id| id.is_empty()))
    {
        return Err(anyhow!("{}", message));
    }
    Ok(())
}

/// Represents the type of entity that has access.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum AccessSpecifierType {
    /// A regular user.
    User,
    /// An invited user.
    Invite,
    /// An API token.
    ApiToken,
}

impl AccessSpecifierType {
    /// Creates a new `AccessSpecifierType` from a string slice.
    ///
    /// # Arguments
    ///
    /// * `specifier_type` - The string representation of the specifier type ("user", "invite", or "api_token").
    pub fn new(specifier_type: &str) -> Result<Self, Error> {
        match specifier_type {
            "user" => Ok(Self::User),
            "invite" => Ok(Self::Invite),
            "api_token" => Ok(Self::ApiToken),
            _ => Err(anyhow!("Invalid specifier type: {}", specifier_type)),
        }
    }

    /// Returns the string representation of the specifier type.
    pub fn to_string(&self) -> String {
        match self {
            Self::User => "user".to_string(),
            Self::Invite => "invite".to_string(),
            Self::ApiToken => "api_token".to_string(),
        }
    }

    /// Creates a new `AccessSpecifierType` from a `String`.
    pub fn from_string(specifier_type: String) -> Result<Self, Error> {
        Self::new(&specifier_type.as_str())
    }

    /// Creates a new `AccessSpecifierType` from a string slice.
    pub fn from_str(specifier_type: &str) -> Result<Self, Error> {
        Self::new(specifier_type)
    }
}

impl Display for AccessSpecifierType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Details about the entity holding the access.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessSpecifier {
    /// Unique identifier for the specifier.
    pub id: i64,
    /// Email address associated with the specifier.
    pub email: String,
    /// Name of the specifier.
    pub name: String,
    /// Whether two-factor authentication is enabled for this specifier.
    pub two_factor_authentication_enabled: bool,
}

/// Represents the type of resource being accessed.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AccessResourceType {
    /// An account resource.
    Account,
    /// A billing resource.
    Billing,
    /// A project resource.
    Project,
    /// An inbox resource.
    Inbox,
    /// A sending domain resource.
    SendingDomain,
    /// An email campaign permission scope resource.
    EmailCampaignPermissionScope,
}

impl AccessResourceType {
    /// Creates a new `AccessResourceType` from a string slice.
    ///
    /// # Arguments
    ///
    /// * `resource_type` - The string representation of the resource type.
    pub fn new(resource_type: &str) -> Result<Self, Error> {
        match resource_type {
            "account" => Ok(Self::Account),
            "billing" => Ok(Self::Billing),
            "project" => Ok(Self::Project),
            "inbox" => Ok(Self::Inbox),
            "sending_domain" => Ok(Self::SendingDomain),
            "email_campaign_permission_scope" => Ok(Self::EmailCampaignPermissionScope),
            _ => Err(anyhow!("Invalid resource type: {}", resource_type)),
        }
    }

    /// Returns the string representation of the resource type.
    pub fn to_string(&self) -> String {
        match self {
            Self::Account => "account".to_string(),
            Self::Billing => "billing".to_string(),
            Self::Project => "project".to_string(),
            Self::Inbox => "inbox".to_string(),
            Self::SendingDomain => "sending_domain".to_string(),
            Self::EmailCampaignPermissionScope => "email_campaign_permission_scope".to_string(),
        }
    }

    /// Creates a new `AccessResourceType` from a `String`.
    pub fn from_string(resource_type: String) -> Result<Self, Error> {
        Self::new(&resource_type.as_str())
    }

    /// Creates a new `AccessResourceType` from a string slice.
    pub fn from_str(resource_type: &str) -> Result<Self, Error> {
        Self::new(resource_type)
    }
}

impl Display for AccessResourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Represents the level of access granted to a resource.
#[derive(Debug, PartialEq)]
pub enum AccessResourceAccessLevel {
    /// Full ownership access (level 1000).
    Owner,
    /// Administrative access (level 100).
    Admin,
    /// Enhanced viewer access (level 50).
    ViewerPlus,
    /// Viewer access (level 10).
    Viewer,
    /// Indeterminate access level (level 1).
    Indeterminate,
}

impl AccessResourceAccessLevel {
    /// Creates a new `AccessResourceAccessLevel` from an integer value.
    ///
    /// # Arguments
    ///
    /// * `access_level` - The integer representation of the access level.
    pub fn new(access_level: i64) -> Result<Self, Error> {
        match access_level {
            1000 => Ok(Self::Owner),
            100 => Ok(Self::Admin),
            50 => Ok(Self::ViewerPlus),
            10 => Ok(Self::Viewer),
            1 => Ok(Self::Indeterminate),
            _ => Err(anyhow!("Invalid access level: {}", access_level)),
        }
    }

    /// Returns the integer representation of the access level.
    pub fn to_int(&self) -> i64 {
        match self {
            Self::Owner => 1000,
            Self::Admin => 100,
            Self::ViewerPlus => 50,
            Self::Viewer => 10,
            Self::Indeterminate => 1,
        }
    }

    /// Creates a new `AccessResourceAccessLevel` from an integer.
    pub fn from_int(access_level: i64) -> Result<Self, Error> {
        Self::new(access_level)
    }

    /// Returns the string representation of the access level.
    pub fn to_string(&self) -> String {
        match self {
            Self::Owner => "owner".to_string(),
            Self::Admin => "admin".to_string(),
            Self::ViewerPlus => "viewer_plus".to_string(),
            Self::Viewer => "viewer".to_string(),
            Self::Indeterminate => "indeterminate".to_string(),
        }
    }

    /// Creates a new `AccessResourceAccessLevel` from a string representation of the integer value.
    pub fn from_string(access_level: String) -> Result<Self, Error> {
        let access_level = access_level.parse::<i64>()?;
        Self::new(access_level)
    }

    /// Creates a new `AccessResourceAccessLevel` from a string slice representation of the integer value.
    pub fn from_str(access_level: &str) -> Result<Self, Error> {
        let access_level = access_level.parse::<i64>()?;
        Self::new(access_level)
    }
}

impl Display for AccessResourceAccessLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

impl Serialize for AccessResourceAccessLevel {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_i64(self.to_int())
    }
}

impl<'de> Deserialize<'de> for AccessResourceAccessLevel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let access_level = i64::deserialize(deserializer)?;
        Self::new(access_level).map_err(serde::de::Error::custom)
    }
}
/// Represents a specific resource and the access level granted to it.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessResource {
    /// The ID of the resource.
    pub resource_id: i64,
    /// The type of the resource.
    pub resource_type: AccessResourceType,
    /// The level of access granted to this resource.
    pub access_level: AccessResourceAccessLevel,
}

/// Defines specific permissions granted.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessPermission {
    /// Whether read access is granted.
    pub can_read: bool,
    /// Whether update access is granted.
    pub can_update: bool,
    /// Whether delete/destroy access is granted.
    pub can_destroy: bool,
    /// Whether the user can leave the resource.
    pub can_leave: bool,
}

/// Represents a complete access record returned by the API.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessRecord {
    /// Unique identifier for the access record.
    pub id: i64,
    /// The type of the specifier (user, invite, etc.).
    pub specifier_type: AccessSpecifierType,
    /// Detailed information about the specifier.
    pub specifier: AccessSpecifier,
    /// List of resources associated with this access record.
    pub resources: Vec<AccessResource>,
    /// Specific permissions granted.
    pub permissions: AccessPermission,
}

/// Represents an error response from the API with a single error message.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessErrorResponse {
    /// The error message.
    pub error: String,
}

/// Represents an error response from the API with multiple error messages.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessErrorsResponse {
    /// List of error messages.
    pub errors: Vec<String>,
}

/// Represents the response from removing an access record.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct AccessRemoveResponse {
    /// The ID of the removed access record.
    pub id: i64,
}

/// Client for interacting with the Mailtrap Access API.
#[derive(Debug, PartialEq, Clone)]
pub struct Access {}

impl Access {
    /// Creates a new `Access` client instance.
    pub fn new() -> Self {
        Self {}
    }

    /// Lists access records for a given account.
    ///
    /// # Arguments
    ///
    /// * `api_url` - Optional custom API URL. A value of `None` will use the default base URL. It must be a base URL, not an endpoint: see [`ClientBuilder::api_url`](crate::ClientBuilder::api_url).
    /// * `api_key` - Optional API token, sent in the `Api-Token` header.
    /// * `bearer_token` - Optional API token (the same token), sent as `Authorization: Bearer`.
    /// * `account_id` - The ID of the account to list access for.
    /// * `domain_ids` - Optional list of domain IDs to filter by.
    /// * `inbox_ids` - Optional list of inbox IDs to filter by.
    /// * `project_ids` - Optional list of project IDs to filter by.
    ///
    /// Exactly one of `api_key` or `bearer_token` must be provided: both is an error.
    ///
    /// Builds a [`Client`] for this call, sharing one connection pool with the other
    /// per-call functions. To set a timeout or proxy, build a `Client` once and call [`Client::list_accesses`](crate::Client::list_accesses).
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a vector of `AccessRecord`s on success, or an `Error` on failure.
    pub async fn list(
        &self,
        api_url: Option<&str>,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
        account_id: &str,
        domain_ids: Option<Vec<&str>>,
        inbox_ids: Option<Vec<&str>>,
        project_ids: Option<Vec<&str>>,
    ) -> Result<Vec<AccessRecord>, Error> {
        let client = Client::from_args(None, api_url, api_key, bearer_token)?;
        client
            .list_accesses(account_id, domain_ids, inbox_ids, project_ids)
            .await
    }

    /// Removes an access record for a given account.
    ///
    /// # Arguments
    ///
    /// * `api_url` - Optional custom API URL. A value of `None` will use the default base URL. It must be a base URL, not an endpoint: see [`ClientBuilder::api_url`](crate::ClientBuilder::api_url).
    /// * `api_key` - Optional API token, sent in the `Api-Token` header.
    /// * `bearer_token` - Optional API token (the same token), sent as `Authorization: Bearer`.
    /// * `account_id` - The ID of the account to remove access for.
    /// * `account_access_id` - The ID of the account access to remove.
    ///
    /// Exactly one of `api_key` or `bearer_token` must be provided: both is an error.
    ///
    /// Builds a [`Client`] for this call, sharing one connection pool with the other
    /// per-call functions. To set a timeout or proxy, build a `Client` once and call [`Client::remove_access`](crate::Client::remove_access).
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a `AccessRemoveResponse` on success, or an `Error` on failure.
    pub async fn remove(
        &self,
        api_url: Option<&str>,
        api_key: Option<&str>,
        bearer_token: Option<&str>,
        account_id: &str,
        account_access_id: &str,
    ) -> Result<AccessRemoveResponse, Error> {
        let client = Client::from_args(None, api_url, api_key, bearer_token)?;
        client.remove_access(account_id, account_access_id).await
    }
}

impl Client {
    /// Lists access records for an account, from the client's API URL.
    ///
    /// # Arguments
    ///
    /// * `account_id` - The ID of the account to list access for.
    /// * `domain_ids` - Optional list of domain IDs to filter by.
    /// * `inbox_ids` - Optional list of inbox IDs to filter by.
    /// * `project_ids` - Optional list of project IDs to filter by.
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a vector of `AccessRecord`s on success, or an `Error` on failure.
    pub async fn list_accesses(
        &self,
        account_id: &str,
        domain_ids: Option<Vec<&str>>,
        inbox_ids: Option<Vec<&str>>,
        project_ids: Option<Vec<&str>>,
    ) -> Result<Vec<AccessRecord>, Error> {
        let url = access_url_with_params(
            &self.api_url,
            account_id,
            domain_ids,
            inbox_ids,
            project_ids,
        )?;

        let response = self
            .request(Method::GET, url)
            .send()
            .await
            .map_err(|e| request_error("Failed to get access list", e))?;

        let status = response.status();

        if !status.is_success() {
            match status.as_u16() {
                401 => {
                    let body = match response.json::<AccessErrorResponse>().await {
                        Ok(body) => body,
                        Err(e) => return Err(anyhow!("Failed to parse response: {}", e)),
                    };
                    return Err(anyhow!("Failed to get access list: {}", body.error));
                }
                403 => {
                    let body = match response.json::<AccessErrorsResponse>().await {
                        Ok(body) => body,
                        Err(e) => return Err(anyhow!("Failed to parse response: {}", e)),
                    };
                    return Err(anyhow!(
                        "Failed to get access list: {}",
                        body.errors.join(": ")
                    ));
                }
                _ => return Err(anyhow!("Failed to get access list: {}", status)),
            }
        }

        match response.json::<Vec<AccessRecord>>().await {
            Ok(body) => Ok(body),
            Err(e) => Err(request_error("Failed to parse response", e)),
        }
    }

    /// Removes an access record from an account, through the client's API URL.
    ///
    /// # Arguments
    ///
    /// * `account_id` - The ID of the account to remove access for.
    /// * `account_access_id` - The ID of the account access to remove.
    ///
    /// # Returns
    ///
    /// Returns a `Result` containing a `AccessRemoveResponse` on success, or an `Error` on failure.
    pub async fn remove_access(
        &self,
        account_id: &str,
        account_access_id: &str,
    ) -> Result<AccessRemoveResponse, Error> {
        let url = remove_access_url_with_params(&self.api_url, account_id, account_access_id)?;

        let response = self
            .request(Method::DELETE, url)
            .send()
            .await
            .map_err(|e| request_error("Failed to remove access", e))?;

        let status = response.status();

        if !status.is_success() {
            match status.as_u16() {
                401 => {
                    let body = match response.json::<AccessErrorResponse>().await {
                        Ok(body) => body,
                        Err(e) => return Err(anyhow!("Failed to parse response: {}", e)),
                    };
                    return Err(anyhow!("Failed to remove access: {}", body.error));
                }
                403 => {
                    let body = match response.json::<AccessErrorsResponse>().await {
                        Ok(body) => body,
                        Err(e) => return Err(anyhow!("Failed to parse response: {}", e)),
                    };
                    return Err(anyhow!(
                        "Failed to remove access: {}",
                        body.errors.join(": ")
                    ));
                }
                404 => {
                    let body = match response.json::<AccessErrorResponse>().await {
                        Ok(body) => body,
                        Err(e) => return Err(anyhow!("Failed to parse response: {}", e)),
                    };
                    return Err(anyhow!("Failed to remove access: {}", body.error));
                }
                _ => return Err(anyhow!("Failed to remove access: {}", status)),
            }
        }
        match response.json::<AccessRemoveResponse>().await {
            Ok(body) => Ok(body),
            Err(e) => Err(request_error("Failed to parse response", e)),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::http::client::{DEFAULT_API_URL, base_url};

    fn default_base() -> Url {
        base_url(DEFAULT_API_URL).unwrap()
    }

    #[test]
    fn test_access_url_fails_with_empty_account_id() {
        let url = access_url_with_params(&default_base(), "", None, None, None);
        assert_eq!(url.unwrap_err().to_string(), "Account ID is empty");
    }

    #[test]
    fn test_access_url_fails_with_empty_filter() {
        let url = access_url_with_params(&default_base(), "1", Some(vec![]), None, None);
        assert_eq!(url.unwrap_err().to_string(), "Domain IDs are empty");
        let url = access_url_with_params(&default_base(), "1", None, Some(vec![""]), None);
        assert_eq!(url.unwrap_err().to_string(), "Inbox IDs are empty");
        let url = access_url_with_params(&default_base(), "1", None, None, Some(vec![]));
        assert_eq!(url.unwrap_err().to_string(), "Project IDs are empty");
    }

    #[test]
    fn test_access_url_with_params() {
        let url = access_url_with_params(
            &default_base(),
            "1234567890",
            Some(vec!["1234567890"]),
            Some(vec!["1234567890"]),
            Some(vec!["1234567890"]),
        );
        assert_eq!(
            url.unwrap().to_string(),
            "https://mailtrap.io/api/accounts/1234567890/account_access?domain_ids=[1234567890]&inbox_ids=[1234567890]&project_ids=[1234567890]"
        );
    }

    #[test]
    fn test_access_url_keeps_path_prefix() {
        let base = base_url("https://proxy.example.com/mailtrap").unwrap();
        let url = access_url_with_params(&base, "42", None, None, None);
        assert_eq!(
            url.unwrap().to_string(),
            "https://proxy.example.com/mailtrap/api/accounts/42/account_access"
        );
    }

    #[test]
    fn test_access_url_encodes_account_id() {
        // An ID can't add a query or climb out of its segment.
        let url = access_url_with_params(&default_base(), "42?x=1", None, None, None);
        assert_eq!(
            url.unwrap().to_string(),
            "https://mailtrap.io/api/accounts/42%3Fx=1/account_access"
        );
        let url = access_url_with_params(&default_base(), "../../x", None, None, None);
        assert_eq!(
            url.unwrap().to_string(),
            "https://mailtrap.io/api/accounts/..%2F..%2Fx/account_access"
        );
    }

    #[test]
    fn test_remove_access_url_fails_with_empty_account_id() {
        let url = remove_access_url_with_params(&default_base(), "", "1234567890");
        assert_eq!(url.unwrap_err().to_string(), "Account ID is empty");
    }

    #[test]
    fn test_remove_access_url_fails_with_empty_account_access_id() {
        let url = remove_access_url_with_params(&default_base(), "1234567890", "");
        assert_eq!(url.unwrap_err().to_string(), "Account access ID is empty");
    }

    #[test]
    fn test_remove_access_url_succeeds() {
        let url = remove_access_url_with_params(&default_base(), "1234567890", "1234567890");
        assert_eq!(
            url.unwrap().to_string(),
            "https://mailtrap.io/api/accounts/1234567890/account_accesses/1234567890"
        );
    }

    #[test]
    fn test_remove_access_url_encodes_ids() {
        let url = remove_access_url_with_params(&default_base(), "42", "7#frag");
        assert_eq!(
            url.unwrap().to_string(),
            "https://mailtrap.io/api/accounts/42/account_accesses/7%23frag"
        );
    }
}
