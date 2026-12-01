use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub name: String,
    pub value: String,
    pub enabled: bool,
}

impl KeyValue {
    pub fn new(name: impl Into<String>, value: impl Into<String>, enabled: bool) -> Self {
        Self { name: name.into(), value: value.into(), enabled }
    }

    pub fn on(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(name, value, true)
    }

    pub fn is_active(&self) -> bool {
        self.enabled && !self.name.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BodyMode {
    #[default]
    None,
    Json,
    Text,
    Xml,
    Form,
    Multipart,
}

impl BodyMode {
    pub const ALL: [BodyMode; 6] = [BodyMode::None, BodyMode::Json, BodyMode::Text, BodyMode::Xml, BodyMode::Form, BodyMode::Multipart];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == value)
    }

    pub fn key(self) -> &'static str {
        match self {
            BodyMode::None => "none",
            BodyMode::Json => "json",
            BodyMode::Text => "text",
            BodyMode::Xml => "xml",
            BodyMode::Form => "form",
            BodyMode::Multipart => "multipart",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BodyMode::None => "No body",
            BodyMode::Json => "JSON",
            BodyMode::Text => "Text",
            BodyMode::Xml => "XML",
            BodyMode::Form => "Form URL encoded",
            BodyMode::Multipart => "Multipart form",
        }
    }

    pub fn content_type(self) -> Option<&'static str> {
        match self {
            BodyMode::None => None,
            BodyMode::Json => Some("application/json"),
            BodyMode::Text => Some("text/plain"),
            BodyMode::Xml => Some("application/xml"),
            BodyMode::Form => Some("application/x-www-form-urlencoded"),
            BodyMode::Multipart => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthMode {
    #[default]
    None,
    Bearer,
    Basic,
    #[serde(rename = "apikey")]
    ApiKey,
    #[serde(rename = "oauth2")]
    OAuth2,
}

impl AuthMode {
    pub const ALL: [AuthMode; 5] = [AuthMode::None, AuthMode::Bearer, AuthMode::Basic, AuthMode::ApiKey, AuthMode::OAuth2];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == value)
    }

    pub fn key(self) -> &'static str {
        match self {
            AuthMode::None => "none",
            AuthMode::Bearer => "bearer",
            AuthMode::Basic => "basic",
            AuthMode::ApiKey => "apikey",
            AuthMode::OAuth2 => "oauth2",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AuthMode::None => "No auth",
            AuthMode::Bearer => "Bearer token",
            AuthMode::Basic => "Basic auth",
            AuthMode::ApiKey => "API key",
            AuthMode::OAuth2 => "OAuth 2.0",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub mode: BodyMode,
    pub text: String,
    pub form: Vec<KeyValue>,
    #[serde(default)]
    pub multipart: Vec<KeyValue>,
}

pub const FILE_PREFIX: &str = "@file(";

pub fn file_value(path: &str) -> String {
    format!("{FILE_PREFIX}{path})")
}

pub fn file_path(value: &str) -> Option<&str> {
    value.strip_prefix(FILE_PREFIX).and_then(|rest| rest.strip_suffix(')'))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grant {
    #[default]
    ClientCredentials,
    Password,
}

impl Grant {
    pub const ALL: [Grant; 2] = [Grant::ClientCredentials, Grant::Password];

    pub fn label(self) -> &'static str {
        match self {
            Grant::ClientCredentials => "Client credentials",
            Grant::Password => "Password",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Grant::ClientCredentials => "client_credentials",
            Grant::Password => "password",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|grant| grant.key() == value)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scripts {
    #[serde(default)]
    pub pre_request: String,
    #[serde(default)]
    pub post_response: String,
    #[serde(default)]
    pub tests: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auth {
    pub mode: AuthMode,
    pub token: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub key_name: String,
    #[serde(default)]
    pub key_value: String,
    #[serde(default)]
    pub key_in_query: bool,
    #[serde(default)]
    pub grant: Grant,
    #[serde(default)]
    pub token_url: String,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    #[serde(default)]
    pub scope: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestData {
    pub method: String,
    pub url: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body: Body,
    pub auth: Auth,
    #[serde(default)]
    pub scripts: Scripts,
    #[serde(default)]
    pub assertions: Vec<KeyValue>,
    #[serde(default)]
    pub docs: String,
}

impl Default for RequestData {
    fn default() -> Self {
        Self {
            method: "GET".into(),
            url: String::new(),
            params: Vec::new(),
            headers: Vec::new(),
            body: Body::default(),
            auth: Auth::default(),
            scripts: Scripts::default(),
            assertions: Vec::new(),
            docs: String::new(),
        }
    }
}

pub fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(other) => other.to_string(),
    }
}

pub fn key_values(list: Option<&Value>) -> Vec<KeyValue> {
    list.and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|entry| entry.is_object())
                .map(|entry| {
                    KeyValue::new(
                        text(entry.get("name")),
                        text(entry.get("value")),
                        entry.get("enabled") != Some(&Value::Bool(false)),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

impl RequestData {
    pub fn normalize(input: &Value) -> Self {
        let empty = Value::Null;
        let body = input.get("body").filter(|value| value.is_object()).unwrap_or(&empty);
        let auth = input.get("auth").filter(|value| value.is_object()).unwrap_or(&empty);
        let method = text(input.get("method")).to_uppercase();
        Self {
            method: if method.is_empty() { "GET".into() } else { method },
            url: text(input.get("url")),
            params: key_values(input.get("params")),
            headers: key_values(input.get("headers")),
            body: Body {
                mode: body.get("mode").and_then(Value::as_str).and_then(BodyMode::parse).unwrap_or_default(),
                text: text(body.get("text")),
                form: key_values(body.get("form")),
                multipart: key_values(body.get("multipart")),
            },
            auth: Auth {
                mode: auth.get("mode").and_then(Value::as_str).and_then(AuthMode::parse).unwrap_or_default(),
                token: text(auth.get("token")),
                username: text(auth.get("username")),
                password: text(auth.get("password")),
                key_name: text(auth.get("key_name")),
                key_value: text(auth.get("key_value")),
                key_in_query: auth.get("key_in_query").and_then(Value::as_bool).unwrap_or(false),
                grant: auth.get("grant").and_then(Value::as_str).and_then(Grant::parse).unwrap_or_default(),
                token_url: text(auth.get("token_url")),
                client_id: text(auth.get("client_id")),
                client_secret: text(auth.get("client_secret")),
                scope: text(auth.get("scope")),
            },
            scripts: Scripts {
                pre_request: text(input.pointer("/scripts/pre_request")),
                post_response: text(input.pointer("/scripts/post_response")),
                tests: text(input.pointer("/scripts/tests")),
            },
            assertions: key_values(input.get("assertions")),
            docs: text(input.get("docs")),
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Folder,
    Request,
}

impl ItemKind {
    pub fn key(self) -> &'static str {
        match self {
            ItemKind::Folder => "folder",
            ItemKind::Request => "request",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode {
    pub kind: ItemKind,
    pub name: String,
    pub request: Option<RequestData>,
    pub items: Vec<TreeNode>,
}

impl TreeNode {
    pub fn folder(name: impl Into<String>, items: Vec<TreeNode>) -> Self {
        Self { kind: ItemKind::Folder, name: name.into(), request: None, items }
    }

    pub fn request(name: impl Into<String>, request: RequestData) -> Self {
        Self { kind: ItemKind::Request, name: name.into(), request: Some(request), items: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectionTree {
    pub name: String,
    pub items: Vec<TreeNode>,
    pub environments: Vec<EnvironmentInput>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentInput {
    pub name: String,
    pub variables: Vec<KeyValue>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPayload {
    pub collections: Vec<CollectionTree>,
    pub environments: Vec<EnvironmentInput>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: i64,
    pub collection_id: i64,
    pub parent_id: Option<i64>,
    pub kind: ItemKind,
    pub name: String,
    pub data: Option<RequestData>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    pub id: i64,
    pub collection_id: Option<i64>,
    pub name: String,
    pub variables: Vec<KeyValue>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub parts: Vec<Part>,
    pub timeout_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Text(String, String),
    File(String, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub size: usize,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextFile {
    pub path: String,
    pub content: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fills_every_field_for_an_empty_input() {
        assert_eq!(RequestData::normalize(&Value::Null), RequestData::default());
    }

    #[test]
    fn drops_unknown_body_and_auth_modes() {
        let request = RequestData::normalize(&json!({ "method": "post", "body": { "mode": "graphql" }, "auth": { "mode": "digest" } }));
        assert_eq!((request.method.as_str(), request.body.mode, request.auth.mode), ("POST", BodyMode::None, AuthMode::None));
    }

    #[test]
    fn round_trips_through_json() {
        let request = RequestData {
            method: "PATCH".into(),
            url: "{{host}}/a".into(),
            params: vec![KeyValue::new("q", "1", false)],
            headers: vec![KeyValue::on("X", "y")],
            body: Body { mode: BodyMode::Form, text: String::new(), form: vec![KeyValue::on("a", "b")], multipart: vec![] },
            auth: Auth { mode: AuthMode::Basic, token: String::new(), username: "u".into(), password: "p".into(), ..Auth::default() },
            ..RequestData::default()
        };
        assert_eq!(RequestData::normalize(&request.to_value()), request);
    }
}
