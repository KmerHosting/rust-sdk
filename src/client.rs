//! The HTTP client.

use std::time::Duration;

use bytes::Bytes;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::Method;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::operations::{self, Operation};

/// The production API.
pub const DEFAULT_BASE_URL: &str = "https://api.kmerhosting.com";

/// Characters `encodeURIComponent` leaves as they are.
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

fn encode(value: &str) -> String {
    utf8_percent_encode(value, COMPONENT).to_string()
}

/// The arguments of one call: path parameters, query members, a JSON body and the idempotency key.
#[derive(Debug, Clone, Default)]
pub struct Args {
    params: Vec<(String, String)>,
    query: Map<String, Value>,
    body: Map<String, Value>,
    idempotency_key: Option<String>,
}

impl Args {
    pub fn new() -> Self {
        Args::default()
    }

    /// A path parameter, such as `serviceId`.
    pub fn param(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.push((name.into(), value.into()));
        self
    }

    /// A query member. For a `GET`, members given with [`Args::body`] go to the query too.
    pub fn query(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.query.insert(name.into(), value.into());
        self
    }

    /// The JSON body: an object whose members are merged into the body.
    pub fn body(mut self, body: Value) -> Self {
        if let Value::Object(members) = body {
            self.body.extend(members);
        }
        self
    }

    /// One body member.
    pub fn field(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.body.insert(name.into(), value.into());
        self
    }

    /// The `Idempotency-Key` of a change. Reuse it to retry safely: the API answers a key once and
    /// replays that answer, so a purchase is never paid twice. A new UUID is used when none is given.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }
}

/// An answer as it came: status, headers that matter and the body bytes.
#[derive(Debug, Clone)]
pub struct RawResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub request_id: Option<String>,
    pub body: Bytes,
}

impl RawResponse {
    /// The body as JSON.
    pub fn json(&self) -> Result<Value> {
        if self.body.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&self.body).map_err(|e| Error::Decode(e.to_string()))
    }

    /// The `data` member of the API's envelope (or the whole body when it has none).
    pub fn data(&self) -> Result<Value> {
        let mut json = self.json()?;
        Ok(match json.get_mut("data") {
            Some(data) => data.take(),
            None => json,
        })
    }
}

/// Builds a [`Client`].
#[derive(Debug, Clone, Default)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    user_agent: Option<String>,
}

impl ClientBuilder {
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// Another API address, such as a test server.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    /// The time a call may take (30 seconds by default).
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Added before the SDK's own user agent.
    pub fn user_agent(mut self, agent: impl Into<String>) -> Self {
        self.user_agent = Some(agent.into());
        self
    }

    pub fn build(self) -> Result<Client> {
        let api_key = self.api_key.filter(|k| !k.trim().is_empty()).ok_or(Error::MissingApiKey)?;
        let base_url = self
            .base_url
            .unwrap_or_else(|| DEFAULT_BASE_URL.into())
            .trim_end_matches('/')
            .to_string();
        reqwest::Url::parse(&base_url).map_err(|_| Error::InvalidUrl(base_url.clone()))?;
        let sdk = concat!("kmerhosting-rust-sdk/", env!("CARGO_PKG_VERSION"));
        let agent = match self.user_agent {
            Some(agent) => format!("{agent} {sdk}"),
            None => sdk.to_string(),
        };
        let http = reqwest::Client::builder()
            .timeout(self.timeout.unwrap_or(Duration::from_secs(30)))
            .user_agent(agent)
            .build()?;
        Ok(Client {
            api_key: api_key.trim().to_string(),
            base_url,
            http,
        })
    }
}

/// A client of the KmerHosting API for one API key or OAuth access token.
#[derive(Debug, Clone)]
pub struct Client {
    api_key: String,
    base_url: String,
    http: reqwest::Client,
}

impl Client {
    /// A client for this key (`kh_live_...`) or OAuth token (`kh_oauth_...`).
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Client::builder().api_key(api_key).build()
    }

    /// A client from `KMERHOSTING_API_KEY` and, when set, `KMERHOSTING_BASE_URL`.
    pub fn from_env() -> Result<Self> {
        let mut builder = Client::builder().api_key(std::env::var("KMERHOSTING_API_KEY").unwrap_or_default());
        if let Ok(url) = std::env::var("KMERHOSTING_BASE_URL")
            && !url.is_empty()
        {
            builder = builder.base_url(url);
        }
        builder.build()
    }

    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Runs an operation by name (`support.tickets.create`) or `operationId`, and returns the `data`
    /// of the answer.
    ///
    /// ```no_run
    /// # async fn run() -> kmerhosting::Result<()> {
    /// use kmerhosting::{Args, Client};
    /// use serde_json::json;
    ///
    /// let client = Client::from_env()?;
    /// let account = client.call("account.read", Args::new()).await?;
    /// let ticket = client
    ///     .call("support.tickets.create", Args::new().body(json!({ "recipient": "support@kmerhosting.com", "subject": "DNS", "message": "Hello" })))
    ///     .await?;
    /// # Ok(()) }
    /// ```
    pub async fn call(&self, operation: &str, args: Args) -> Result<Value> {
        self.call_raw(operation, args).await?.data()
    }

    /// Like [`Client::call`], but returns the answer as it came: use it for files (invoice PDFs).
    pub async fn call_raw(&self, operation: &str, args: Args) -> Result<RawResponse> {
        let op = operations::find(operation).ok_or_else(|| Error::UnknownOperation(operation.to_string()))?;
        let request = build(op, args)?;
        self.send(op.public, request).await
    }

    /// A request to any path of the API. `idempotency_key` is needed for changes.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(String, String)],
        body: Option<Value>,
        idempotency_key: Option<&str>,
    ) -> Result<RawResponse> {
        self.send(
            false,
            Request {
                method,
                path: path.to_string(),
                query: query.to_vec(),
                body,
                idempotency_key: idempotency_key.map(str::to_string),
            },
        )
        .await
    }

    async fn send(&self, public: bool, request: Request) -> Result<RawResponse> {
        let mut url =
            reqwest::Url::parse(&format!("{}{}", self.base_url, request.path)).map_err(|_| Error::InvalidUrl(request.path.clone()))?;
        if !request.query.is_empty() {
            url.query_pairs_mut().extend_pairs(request.query.iter());
        }
        let mut builder = self.http.request(request.method, url).header("Accept", "application/json");
        if !public {
            builder = builder.bearer_auth(&self.api_key);
        }
        if let Some(body) = &request.body {
            builder = builder.header("Content-Type", "application/json").body(body.to_string());
        }
        if let Some(key) = &request.idempotency_key {
            builder = builder.header("Idempotency-Key", key);
        }
        let response = builder.send().await?;
        let status = response.status().as_u16();
        let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let content_type = header("content-type");
        let request_id = header("x-request-id");
        let retry_after = header("retry-after").and_then(|v| v.parse().ok());
        let body = response.bytes().await?;
        let raw = RawResponse {
            status,
            content_type,
            request_id,
            body,
        };
        if status >= 400 {
            let json = raw.json().unwrap_or(Value::Null);
            let error = json.get("error");
            let text = |name: &str| error.and_then(|e| e.get(name)).and_then(Value::as_str).map(str::to_string);
            return Err(Error::Api {
                status,
                code: text("code").unwrap_or_else(|| "request_failed".into()),
                message: text("message").unwrap_or_else(|| format!("The KmerHosting API answered with status {status}.")),
                request_id: text("request_id").or(raw.request_id),
                retry_after,
            });
        }
        Ok(raw)
    }
}

/// A request built for an operation.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Request {
    pub method: Method,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub body: Option<Value>,
    pub idempotency_key: Option<String>,
}

fn query_value(value: &Value) -> Vec<String> {
    match value {
        Value::Null => vec![],
        Value::String(s) => vec![s.clone()],
        Value::Array(items) => items.iter().flat_map(query_value).collect(),
        other => vec![other.to_string()],
    }
}

/// The request of an operation: the path with its parameters, the query of a `GET`, the body of
/// anything else, and an idempotency key for a change. Missing parameters and required fields are
/// refused before anything is sent.
pub(crate) fn build(op: &Operation, args: Args) -> Result<Request> {
    let mut path = op.path.clone();
    for param in &op.params {
        let value = args
            .params
            .iter()
            .rev()
            .find(|(name, _)| name == param)
            .map(|(_, value)| value.as_str())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error::MissingParameter {
                operation: op.name.clone(),
                parameter: param.clone(),
            })?;
        path = path.replace(&format!("{{{param}}}"), &encode(value));
    }
    let get = op.method == "GET" || op.method == "HEAD";
    let mut query_members = args.query;
    let mut body = args.body;
    if get {
        query_members.extend(std::mem::take(&mut body));
    }
    for field in op.fields.iter().chain(op.query.iter()).filter(|f| f.required) {
        let present = if get {
            query_members.contains_key(&field.name)
        } else {
            body.contains_key(&field.name)
        };
        if !present {
            return Err(Error::MissingField {
                operation: op.name.clone(),
                field: field.name.clone(),
            });
        }
    }
    let query = query_members
        .iter()
        .flat_map(|(name, value)| query_value(value).into_iter().map(move |v| (name.clone(), v)))
        .collect();
    let method = Method::from_bytes(op.method.as_bytes()).map_err(|_| Error::Decode(format!("method {}", op.method)))?;
    Ok(Request {
        method,
        path,
        query,
        body: (!get).then_some(Value::Object(body)),
        idempotency_key: op
            .write
            .then(|| args.idempotency_key.unwrap_or_else(|| uuid::Uuid::new_v4().to_string())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn op(name: &str) -> &'static Operation {
        operations::find(name).unwrap()
    }

    #[test]
    fn fills_path_parameters_and_encodes_them() {
        let request = build(
            op("lxc.ssh_keys.add"),
            Args::new().param("serviceId", "a b/c").field("publicKey", "ssh-ed25519 AAA"),
        )
        .unwrap();
        assert_eq!(request.path, "/v1/lxc/instances/a%20b%2Fc/ssh-keys");
        assert_eq!(request.method, Method::POST);
        assert_eq!(request.body, Some(json!({ "publicKey": "ssh-ed25519 AAA" })));
        assert_eq!(request.idempotency_key.map(|k| k.len()), Some(36));
    }

    #[test]
    fn sends_get_members_as_the_query() {
        let request = build(
            op("support.tickets.list"),
            Args::new().body(json!({ "status": "open", "ids": [1, 2] })),
        )
        .unwrap();
        assert_eq!(request.body, None);
        assert_eq!(request.idempotency_key, None);
        assert_eq!(
            request.query,
            vec![
                ("status".into(), "open".into()),
                ("ids".into(), "1".into()),
                ("ids".into(), "2".into())
            ]
        );
    }

    #[test]
    fn refuses_missing_parameters_and_fields_before_sending() {
        assert!(matches!(
            build(op("lxc.instances.read"), Args::new()),
            Err(Error::MissingParameter { parameter, .. }) if parameter == "serviceId"
        ));
        assert!(matches!(
            build(op("support.tickets.create"), Args::new().field("subject", "x")),
            Err(Error::MissingField { field, .. }) if field == "message"
        ));
    }

    #[test]
    fn keeps_the_given_idempotency_key() {
        let request = build(
            op("hosting.services.purchase"),
            Args::new()
                .body(json!({ "planCode": "starter", "primaryDomain": "example.cm" }))
                .idempotency_key("order-0001"),
        );
        assert_eq!(request.unwrap().idempotency_key.as_deref(), Some("order-0001"));
    }

    #[test]
    fn refuses_an_empty_key_and_a_bad_url() {
        assert!(matches!(Client::new(" "), Err(Error::MissingApiKey)));
        assert!(matches!(
            Client::builder().api_key("kh_live_x").base_url("not a url").build(),
            Err(Error::InvalidUrl(_))
        ));
        let client = Client::builder()
            .api_key("kh_live_x")
            .base_url("http://localhost:8787/")
            .build()
            .unwrap();
        assert_eq!(client.base_url(), "http://localhost:8787");
    }
}
