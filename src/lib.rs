//! Tolt affiliate API client for Laravel for Rust: programs, partners, customers, clicks,
//! links, commissions, transactions and promotion codes. The configured program id is added
//! to list (and partner create) calls unless the call sets its own.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

/// Package config, read from `TOLT_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToltConfig {
    /// `TOLT_API_KEY` (bearer token).
    pub api_key: String,
    /// Default program for scoped calls. `TOLT_PROGRAM_ID`.
    pub program_id: Option<String>,
    /// `TOLT_BASE_URL`, default `https://api.tolt.com/v1`.
    pub base_url: String,
}

impl Default for ToltConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            program_id: None,
            base_url: "https://api.tolt.com/v1".into(),
        }
    }
}

/// A failed call: a non-2xx answer or a transport failure.
#[derive(Debug)]
pub enum ToltError {
    Api { status: u16, message: String },
    Http(client::Error),
}

impl fmt::Display for ToltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { status, message } => write!(f, "Tolt API error ({status}): {message}"),
            Self::Http(error) => write!(f, "Tolt request failed: {error}"),
        }
    }
}

impl std::error::Error for ToltError {}

pub type Result<T> = std::result::Result<T, ToltError>;

/// Tolt client.
#[derive(Debug, Clone, Default)]
pub struct Tolt {
    config: ToltConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Tolt {
    #[must_use]
    pub fn new(config: ToltConfig) -> Self {
        Self { config }
    }

    fn http(&self) -> PendingRequest {
        PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .token(&self.config.api_key)
            .accept_json()
    }

    /// Add the configured `program_id` unless the payload has one.
    #[must_use]
    pub fn with_program(&self, payload: Value) -> Value {
        let mut map = payload.as_object().cloned().unwrap_or_default();
        if let Some(program) = self.config.program_id.as_deref().filter(|p| !p.is_empty()) {
            map.entry("program_id").or_insert_with(|| json!(program));
        }
        Value::Object(map)
    }

    async fn send(request: PendingRequest) -> Result<Value> {
        let response = request.send().await.map_err(ToltError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let fallback = response.text();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .or_else(|| body["error"]["message"].as_str())
                .map_or_else(|| fallback.into_owned(), str::to_owned);
            return Err(ToltError::Api {
                status: response.status().as_u16(),
                message,
            });
        }
        Ok(if body.is_null() { json!({}) } else { body })
    }

    pub async fn get(&self, uri: &str, query: Value) -> Result<Value> {
        let request = self.http().get(uri);
        Self::send(match query {
            Value::Object(map) if !map.is_empty() => request.query(map),
            _ => request,
        })
        .await
    }

    pub async fn post(&self, uri: &str, body: Value) -> Result<Value> {
        Self::send(self.http().post(uri).json(body)).await
    }

    pub async fn put(&self, uri: &str, body: Value) -> Result<Value> {
        Self::send(self.http().put(uri).json(body)).await
    }

    pub async fn delete(&self, uri: &str) -> Result<Value> {
        Self::send(self.http().delete(uri)).await
    }

    pub async fn list_programs(&self) -> Result<Value> {
        self.get("/programs", Value::Null).await
    }

    pub async fn create_click(&self, data: Value) -> Result<Value> {
        self.post("/clicks", data).await
    }

    fn resource(&self, path: &'static str, scoped_create: bool) -> Resource<'_> {
        Resource {
            client: self,
            path,
            scoped_create,
        }
    }

    /// Partners (create is scoped to the program too).
    #[must_use]
    pub fn partners(&self) -> Resource<'_> {
        self.resource("/partners", true)
    }

    #[must_use]
    pub fn customers(&self) -> Resource<'_> {
        self.resource("/customers", false)
    }

    #[must_use]
    pub fn links(&self) -> Resource<'_> {
        self.resource("/links", false)
    }

    #[must_use]
    pub fn commissions(&self) -> Resource<'_> {
        self.resource("/commissions", false)
    }

    #[must_use]
    pub fn transactions(&self) -> Resource<'_> {
        self.resource("/transactions", false)
    }

    #[must_use]
    pub fn promotion_codes(&self) -> Resource<'_> {
        self.resource("/promotion-codes", false)
    }

    pub async fn refund_transaction(&self, id: &str) -> Result<Value> {
        self.put(&format!("/transactions/{id}/refund"), json!({}))
            .await
    }
}

/// CRUD on one Tolt collection. `list` is scoped to the configured program.
pub struct Resource<'a> {
    client: &'a Tolt,
    path: &'static str,
    scoped_create: bool,
}

#[allow(clippy::missing_errors_doc)]
impl Resource<'_> {
    pub async fn list(&self, query: Value) -> Result<Value> {
        self.client
            .get(self.path, self.client.with_program(query))
            .await
    }
    pub async fn get(&self, id: &str) -> Result<Value> {
        self.client
            .get(&format!("{}/{id}", self.path), Value::Null)
            .await
    }
    pub async fn create(&self, data: Value) -> Result<Value> {
        let data = if self.scoped_create {
            self.client.with_program(data)
        } else {
            data
        };
        self.client.post(self.path, data).await
    }
    pub async fn update(&self, id: &str, data: Value) -> Result<Value> {
        self.client.put(&format!("{}/{id}", self.path), data).await
    }
    pub async fn delete(&self, id: &str) -> Result<Value> {
        self.client.delete(&format!("{}/{id}", self.path)).await
    }
}

/// Reads `TOLT_*` env vars and registers a shared [`Tolt`] client.
pub struct ToltServiceProvider;

impl ServiceProvider for ToltServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(ToltConfig {
            api_key: env.get("TOLT_API_KEY").unwrap_or_default(),
            program_id: env.get("TOLT_PROGRAM_ID"),
            base_url: env
                .get("TOLT_BASE_URL")
                .unwrap_or_else(|| ToltConfig::default().base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<ToltConfig>().clone();
        app.instance(Tolt::new(config));
    }
}
