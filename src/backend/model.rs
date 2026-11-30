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
}

impl BodyMode {
    pub const ALL: [BodyMode; 5] = [BodyMode::None, BodyMode::Json, BodyMode::Text, BodyMode::Xml, BodyMode::Form];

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
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BodyMode::None => "No body",
            BodyMode::Json => "JSON",
            BodyMode::Text => "Text",
            BodyMode::Xml => "XML",
            BodyMode::Form => "Form URL encoded",
        }
    }

    pub fn content_type(self) -> Option<&'static str> {
        match self {
            BodyMode::None => None,
            BodyMode::Json => Some("application/json"),
            BodyMode::Text => Some("text/plain"),
            BodyMode::Xml => Some("application/xml"),
            BodyMode::Form => Some("application/x-www-form-urlencoded"),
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
}

impl AuthMode {
    pub const ALL: [AuthMode; 3] = [AuthMode::None, AuthMode::Bearer, AuthMode::Basic];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == value)
    }

    pub fn key(self) -> &'static str {
        match self {
            AuthMode::None => "none",
            AuthMode::Bearer => "bearer",
            AuthMode::Basic => "basic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AuthMode::None => "No auth",
            AuthMode::Bearer => "Bearer token",
            AuthMode::Basic => "Basic auth",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    pub mode: BodyMode,
    pub text: String,
    pub form: Vec<KeyValue>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auth {
    pub mode: AuthMode,
    pub token: String,
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestData {
    pub method: String,
    pub url: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body: Body,
    pub auth: Auth,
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
            },
            auth: Auth {
                mode: auth.get("mode").and_then(Value::as_str).and_then(AuthMode::parse).unwrap_or_default(),
                token: text(auth.get("token")),
                username: text(auth.get("username")),
                password: text(auth.get("password")),
            },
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
    pub name: String,
    pub variables: Vec<KeyValue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub timeout_ms: u64,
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
        let request = RequestData::normalize(&json!({ "method": "post", "body": { "mode": "multipart" }, "auth": { "mode": "oauth2" } }));
        assert_eq!((request.method.as_str(), request.body.mode, request.auth.mode), ("POST", BodyMode::None, AuthMode::None));
    }

    #[test]
    fn round_trips_through_json() {
        let request = RequestData {
            method: "PATCH".into(),
            url: "{{host}}/a".into(),
            params: vec![KeyValue::new("q", "1", false)],
            headers: vec![KeyValue::on("X", "y")],
            body: Body { mode: BodyMode::Form, text: String::new(), form: vec![KeyValue::on("a", "b")] },
            auth: Auth { mode: AuthMode::Basic, token: String::new(), username: "u".into(), password: "p".into() },
        };
        assert_eq!(RequestData::normalize(&request.to_value()), request);
    }
}
