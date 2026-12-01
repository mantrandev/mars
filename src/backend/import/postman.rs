use crate::backend::model::{Auth, AuthMode, Body, BodyMode, CollectionTree, EnvironmentInput, ImportPayload, KeyValue, RequestData, TreeNode, text};
use crate::backend::request::split_query;
use serde_json::{Value, json};

fn pairs(list: Option<&Value>) -> Vec<KeyValue> {
    list.and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|entry| entry.get("key").is_some_and(|key| !key.is_null()))
                .map(|entry| KeyValue::new(text(entry.get("key")), text(entry.get("value")), entry.get("disabled") != Some(&Value::Bool(true))))
                .collect()
        })
        .unwrap_or_default()
}

fn auth_field(list: Option<&Value>, key: &str) -> String {
    list.and_then(Value::as_array)
        .and_then(|fields| fields.iter().find(|field| field.get("key").and_then(Value::as_str) == Some(key)))
        .map(|field| text(field.get("value")))
        .unwrap_or_default()
}

fn to_request(request: Option<&Value>) -> RequestData {
    let source = match request {
        Some(Value::String(url)) => json!({ "url": url }),
        Some(value) if value.is_object() => value.clone(),
        _ => json!({}),
    };
    let url_value = source.get("url");
    let raw_url = match url_value {
        Some(Value::String(url)) => url.clone(),
        Some(value) => text(value.get("raw")),
        None => String::new(),
    };
    let (url, query_params) = split_query(&raw_url);
    let listed = match url_value {
        Some(value) if value.is_object() => pairs(value.get("query")),
        _ => Vec::new(),
    };

    let mut body = Body::default();
    if let Some(source_body) = source.get("body") {
        match source_body.get("mode").and_then(Value::as_str) {
            Some("raw") => {
                let language = source_body.pointer("/options/raw/language").and_then(Value::as_str);
                body.mode = match language {
                    Some("json") => BodyMode::Json,
                    Some("xml") => BodyMode::Xml,
                    _ => BodyMode::Text,
                };
                body.text = text(source_body.get("raw"));
            }
            Some("urlencoded") => {
                body.mode = BodyMode::Form;
                body.form = pairs(source_body.get("urlencoded"));
            }
            Some("graphql") => {
                body.mode = BodyMode::Json;
                let graphql = source_body.get("graphql");
                let field = |key: &str| {
                    let value = graphql.and_then(|graphql| graphql.get(key)).cloned().unwrap_or(Value::Null);
                    if value.is_null() || value == Value::String(String::new()) { Value::String(String::new()) } else { value }
                };
                body.text = serde_json::to_string_pretty(&json!({ "query": field("query"), "variables": field("variables") })).unwrap_or_default();
            }
            _ => {}
        }
    }

    let mut auth = Auth::default();
    let source_auth = source.get("auth");
    match source_auth.and_then(|auth| auth.get("type")).and_then(Value::as_str) {
        Some("bearer") => {
            auth.mode = AuthMode::Bearer;
            auth.token = auth_field(source_auth.and_then(|auth| auth.get("bearer")), "token");
        }
        Some("basic") => {
            let basic = source_auth.and_then(|auth| auth.get("basic"));
            auth.mode = AuthMode::Basic;
            auth.username = auth_field(basic, "username");
            auth.password = auth_field(basic, "password");
        }
        _ => {}
    }

    let method = text(source.get("method")).to_uppercase();
    RequestData {
        method: if method.is_empty() { "GET".into() } else { method },
        url,
        params: if listed.is_empty() { query_params } else { listed },
        headers: pairs(source.get("header")),
        body,
        auth,
        ..RequestData::default()
    }
}

fn name_or(value: Option<&Value>, fallback: &str) -> String {
    let name = text(value);
    if name.is_empty() { fallback.into() } else { name }
}

fn to_nodes(items: Option<&Value>) -> Vec<TreeNode> {
    items
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|item| item.is_object())
                .map(|item| match item.get("item") {
                    Some(children) if children.is_array() => TreeNode::folder(name_or(item.get("name"), "Folder"), to_nodes(Some(children))),
                    _ => TreeNode::request(name_or(item.get("name"), "Request"), to_request(item.get("request"))),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn is_postman(file: &Value) -> bool {
    file.pointer("/info/schema").and_then(Value::as_str).is_some_and(|schema| schema.contains("getpostman.com"))
}

pub fn parse_postman(file: &Value) -> Result<ImportPayload, String> {
    if !is_postman(file) {
        return Err("Not a Postman collection".into());
    }
    let name = name_or(file.pointer("/info/name"), "Postman Collection");
    let variables = pairs(file.get("variable"));
    Ok(ImportPayload {
        collections: vec![CollectionTree {
            environments: if variables.is_empty() { Vec::new() } else { vec![EnvironmentInput { name: format!("{name} variables"), variables }] },
            name,
            items: to_nodes(file.get("item")),
        }],
        environments: Vec::new(),
    })
}
