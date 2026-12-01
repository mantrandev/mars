use crate::backend::model::{Auth, AuthMode, Body, BodyMode, CollectionTree, EnvironmentInput, Grant, ImportPayload, KeyValue, RequestData, Scripts, TextFile, TreeNode, text};
use crate::backend::request::split_query;
use serde_json::{Value, json};
use std::collections::HashMap;

const HTTP_METHODS: [&str; 9] = ["get", "post", "put", "patch", "delete", "options", "head", "connect", "trace"];
const ROOT_FILES: [&str; 3] = ["bruno.json", "opencollection.yml", "collection.bru"];
const FOLDER_FILES: [&str; 2] = ["folder.bru", "folder.yml"];

fn body_mode(value: &str) -> Option<BodyMode> {
    match value {
        "json" | "graphql" => Some(BodyMode::Json),
        "text" => Some(BodyMode::Text),
        "xml" => Some(BodyMode::Xml),
        "formUrlEncoded" | "form-urlencoded" => Some(BodyMode::Form),
        "multipartForm" | "multipart-form" => Some(BodyMode::Multipart),
        _ => None,
    }
}

type Blocks = HashMap<String, Vec<String>>;

fn opening(line: &str) -> Option<(String, char)> {
    let trimmed = line.trim_end();
    let bracket = trimmed.chars().last().filter(|char| *char == '{' || *char == '[')?;
    let name = trimmed[..trimmed.len() - 1].trim_end();
    let mut chars = name.chars();
    let valid = chars.next().is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|char| char.is_ascii_alphanumeric() || matches!(char, '_' | ':' | '-'));
    valid.then(|| (name.to_string(), if bracket == '{' { '}' } else { ']' }))
}

pub fn parse_bru_blocks(content: &str) -> Blocks {
    let mut blocks = Blocks::new();
    let mut current: Option<String> = None;
    let mut closing = '}';
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    for line in normalized.split('\n') {
        if let Some(name) = &current {
            if line.len() == 1 && line.starts_with(closing) {
                current = None;
            } else {
                let stripped = line.strip_prefix("  ").unwrap_or(line);
                blocks.entry(name.clone()).or_default().push(stripped.to_string());
            }
            continue;
        }
        if let Some((name, close)) = opening(line) {
            blocks.insert(name.clone(), Vec::new());
            current = Some(name);
            closing = close;
        }
    }
    blocks
}

fn dictionary(lines: Option<&Vec<String>>) -> Vec<KeyValue> {
    lines
        .map(|lines| {
            lines
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .map(|line| {
                    let disabled = line.starts_with('~');
                    let entry = if disabled { &line[1..] } else { line };
                    match entry.find(':') {
                        Some(separator) => KeyValue::new(entry[..separator].trim(), entry[separator + 1..].trim(), !disabled),
                        None => KeyValue::new(entry, "", !disabled),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn lookup(entries: &[KeyValue], name: &str) -> String {
    entries.iter().find(|entry| entry.name == name).map(|entry| entry.value.clone()).unwrap_or_default()
}

fn number(value: &str) -> f64 {
    value.trim().parse::<f64>().ok().filter(|number| number.is_finite()).unwrap_or(0.0)
}

struct Parsed {
    name: String,
    seq: f64,
    request: Option<RequestData>,
}

fn with_params(url: &str, listed: Vec<KeyValue>) -> (String, Vec<KeyValue>) {
    let (url, params) = split_query(url);
    (url, if listed.is_empty() { params } else { listed })
}

fn method_or_get(method: &str) -> String {
    let upper = method.to_uppercase();
    if upper.is_empty() { "GET".into() } else { upper }
}

fn parse_bru_file(content: &str, fallback_name: &str) -> Parsed {
    let blocks = parse_bru_blocks(content);
    let meta = dictionary(blocks.get("meta"));
    let name = Some(lookup(&meta, "name")).filter(|name| !name.is_empty()).unwrap_or_else(|| fallback_name.into());
    let seq = number(&lookup(&meta, "seq"));
    let method_block = HTTP_METHODS
        .iter()
        .find(|method| blocks.contains_key(**method))
        .map(|method| method.to_string())
        .or_else(|| blocks.contains_key("http").then(|| "http".to_string()));
    let Some(method_block) = method_block else {
        return Parsed { name, seq, request: None };
    };

    let definition = dictionary(blocks.get(&method_block));
    let method = if method_block == "http" { lookup(&definition, "method") } else { method_block.clone() };
    let body_key = lookup(&definition, "body");
    let mode = body_mode(&body_key).unwrap_or_default();

    let mut body = Body { mode, ..Body::default() };
    let joined = |key: &str| blocks.get(key).map(|lines| lines.join("\n")).unwrap_or_default();
    if body_key == "graphql" {
        body.text = serde_json::to_string_pretty(&json!({ "query": joined("body:graphql"), "variables": joined("body:graphql:vars") })).unwrap_or_default();
    } else if mode == BodyMode::Form {
        body.form = dictionary(blocks.get("body:form-urlencoded"));
    } else if mode == BodyMode::Multipart {
        body.multipart = dictionary(blocks.get("body:multipart-form"));
    } else if mode != BodyMode::None {
        body.text = blocks
            .get(&format!("body:{}", mode.key()))
            .or_else(|| blocks.get("body"))
            .map(|lines| lines.join("\n"))
            .unwrap_or_default();
    }

    let auth = match lookup(&definition, "auth").as_str() {
        "bearer" => Auth { mode: AuthMode::Bearer, token: lookup(&dictionary(blocks.get("auth:bearer")), "token"), ..Auth::default() },
        "basic" => {
            let basic = dictionary(blocks.get("auth:basic"));
            Auth { mode: AuthMode::Basic, username: lookup(&basic, "username"), password: lookup(&basic, "password"), ..Auth::default() }
        }
        "apikey" => {
            let key = dictionary(blocks.get("auth:apikey"));
            Auth {
                mode: AuthMode::ApiKey,
                key_name: lookup(&key, "key"),
                key_value: lookup(&key, "value"),
                key_in_query: lookup(&key, "placement") == "queryparams",
                ..Auth::default()
            }
        }
        "oauth2" => {
            let oauth = dictionary(blocks.get("auth:oauth2"));
            Auth {
                mode: AuthMode::OAuth2,
                grant: if lookup(&oauth, "grant_type") == "password" { Grant::Password } else { Grant::ClientCredentials },
                token_url: lookup(&oauth, "access_token_url"),
                client_id: lookup(&oauth, "client_id"),
                client_secret: lookup(&oauth, "client_secret"),
                scope: lookup(&oauth, "scope"),
                username: lookup(&oauth, "username"),
                password: lookup(&oauth, "password"),
                ..Auth::default()
            }
        }
        _ => Auth::default(),
    };
    let scripts = Scripts { pre_request: joined("script:pre-request"), post_response: joined("script:post-response"), tests: joined("tests") };

    let listed = dictionary(blocks.get("params:query").or_else(|| blocks.get("query")));
    let (url, params) = with_params(&lookup(&definition, "url"), listed);
    Parsed {
        name,
        seq,
        request: Some(RequestData {
            method: method_or_get(&method),
            url,
            params,
            headers: dictionary(blocks.get("headers")),
            body,
            auth,
            scripts,
            assertions: dictionary(blocks.get("assert")),
            docs: joined("docs"),
        }),
    }
}

fn yaml_pairs(list: Option<&Value>) -> Vec<KeyValue> {
    list.and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|entry| entry.is_object())
                .map(|entry| {
                    let value = match entry.get("value") {
                        Some(Value::Object(typed)) => text(typed.get("data")),
                        Some(Value::Array(_) | Value::Null) => String::new(),
                        other => text(other),
                    };
                    KeyValue::new(text(entry.get("name")), value, entry.get("disabled") != Some(&Value::Bool(true)))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_yaml(content: &str) -> Result<Value, String> {
    let value: Value = serde_yaml::from_str(content).map_err(|error| error.to_string())?;
    Ok(if value.is_null() { json!({}) } else { value })
}

fn yaml_number(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
        Some(Value::String(text)) => number(text),
        _ => 0.0,
    }
}

fn parse_yaml_file(content: &str, fallback_name: &str) -> Result<Parsed, String> {
    Ok(parse_http_document(&parse_yaml(content)?, fallback_name))
}

fn parse_http_document(document: &Value, fallback_name: &str) -> Parsed {
    let name = Some(text(document.pointer("/info/name"))).filter(|name| !name.is_empty()).unwrap_or_else(|| fallback_name.into());
    let seq = yaml_number(document.pointer("/info/seq"));
    let Some(http) = document.get("http").filter(|http| http.is_object()) else {
        return Parsed { name, seq, request: None };
    };

    let mut body = Body::default();
    if let Some(source_body) = http.get("body").filter(|body| body.is_object()) {
        let mode = source_body.get("type").and_then(Value::as_str).and_then(body_mode).unwrap_or_default();
        body.mode = mode;
        if mode == BodyMode::Form {
            body.form = yaml_pairs(source_body.get("data"));
        } else if mode != BodyMode::None {
            body.text = source_body.get("data").and_then(Value::as_str).unwrap_or_default().to_string();
        }
    }

    let source_auth = http.get("auth");
    let auth = match source_auth.and_then(|auth| auth.get("type")).and_then(Value::as_str) {
        Some("bearer") => Auth { mode: AuthMode::Bearer, token: text(source_auth.and_then(|auth| auth.get("token"))), ..Auth::default() },
        Some("basic") => Auth {
            mode: AuthMode::Basic,
            username: text(source_auth.and_then(|auth| auth.get("username"))),
            password: text(source_auth.and_then(|auth| auth.get("password"))),
            ..Auth::default()
        },
        _ => Auth::default(),
    };

    let query_params = Value::Array(
        http.get("params")
            .and_then(Value::as_array)
            .map(|params| params.iter().filter(|param| param.get("type").and_then(Value::as_str) != Some("path")).cloned().collect())
            .unwrap_or_default(),
    );
    let (url, params) = with_params(&text(http.get("url")), yaml_pairs(Some(&query_params)));
    Parsed {
        name,
        seq,
        request: Some(RequestData {
            method: method_or_get(&text(http.get("method"))),
            url,
            params,
            headers: yaml_pairs(http.get("headers")),
            body,
            auth,
            ..RequestData::default()
        }),
    }
}

fn parse_environment(file: &TextFile, name: &str) -> Result<EnvironmentInput, String> {
    if file.path.ends_with(".bru") {
        return Ok(EnvironmentInput { name: name.into(), variables: dictionary(parse_bru_blocks(&file.content).get("vars")) });
    }
    let document = parse_yaml(&file.content)?;
    let document_name = text(document.get("name"));
    Ok(EnvironmentInput {
        name: if document_name.is_empty() { name.into() } else { document_name },
        variables: yaml_pairs(document.get("variables")),
    })
}

struct Folder {
    name: String,
    seq: f64,
    folders: Vec<(String, Folder)>,
    requests: Vec<Parsed>,
}

impl Folder {
    fn new(name: &str) -> Self {
        Self { name: name.into(), seq: 0.0, folders: Vec::new(), requests: Vec::new() }
    }

    fn into_nodes(self) -> Vec<TreeNode> {
        let mut entries: Vec<(f64, TreeNode)> = self
            .folders
            .into_iter()
            .map(|(_, child)| (child.seq, TreeNode::folder(child.name.clone(), child.into_nodes())))
            .chain(self.requests.into_iter().map(|parsed| (parsed.seq, TreeNode::request(parsed.name, parsed.request.unwrap_or_default()))))
            .collect();
        entries.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal));
        entries.into_iter().map(|(_, node)| node).collect()
    }
}

fn base_name(file_name: &str) -> &str {
    [".bru", ".yml", ".yaml"].iter().find_map(|extension| file_name.strip_suffix(extension)).unwrap_or(file_name)
}

pub fn is_bruno_collection(files: &[TextFile]) -> bool {
    files.iter().any(|file| file.path == "bruno.json" || file.path == "opencollection.yml")
}

pub fn parse_bruno(files: &[TextFile], directory_name: &str) -> Result<ImportPayload, String> {
    if !is_bruno_collection(files) {
        return Err("No bruno.json or opencollection.yml found in this folder".into());
    }

    let mut collection_name = directory_name.to_string();
    let mut root = Folder::new(directory_name);
    let mut environments = Vec::new();

    for file in files {
        let segments: Vec<&str> = file.path.split('/').collect();
        let file_name = segments[segments.len() - 1];

        if file.path == "bruno.json" {
            let config: Value = serde_json::from_str(&file.content).map_err(|error| error.to_string())?;
            let name = text(config.get("name"));
            if !name.is_empty() {
                collection_name = name;
            }
            continue;
        }
        if file.path == "opencollection.yml" {
            let name = text(parse_yaml(&file.content)?.pointer("/info/name"));
            if !name.is_empty() {
                collection_name = name;
            }
            continue;
        }
        if ROOT_FILES.contains(&file.path.as_str()) || file_name.ends_with(".json") {
            continue;
        }
        if segments[0] == "environments" && segments.len() == 2 {
            environments.push(parse_environment(file, base_name(file_name))?);
            continue;
        }

        let mut folder = &mut root;
        for segment in &segments[..segments.len() - 1] {
            let position = match folder.folders.iter().position(|(name, _)| name == segment) {
                Some(position) => position,
                None => {
                    folder.folders.push((segment.to_string(), Folder::new(segment)));
                    folder.folders.len() - 1
                }
            };
            folder = &mut folder.folders[position].1;
        }

        let parsed = if file_name.ends_with(".bru") {
            parse_bru_file(&file.content, base_name(file_name))
        } else {
            parse_yaml_file(&file.content, base_name(file_name))?
        };
        if FOLDER_FILES.contains(&file_name) {
            if parsed.name != "folder" {
                folder.name = parsed.name;
            }
            folder.seq = parsed.seq;
        } else if parsed.request.is_some() {
            folder.requests.push(parsed);
        }
    }

    Ok(ImportPayload { collections: vec![CollectionTree { name: collection_name, items: root.into_nodes(), environments }], environments: Vec::new() })
}

fn open_collection_nodes(items: Option<&Value>) -> Vec<TreeNode> {
    let mut entries: Vec<(f64, TreeNode)> = items
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let kind = item.pointer("/info/type").and_then(Value::as_str);
                    let seq = yaml_number(item.pointer("/info/seq"));
                    if kind == Some("folder") || (kind.is_none() && item.get("items").is_some()) {
                        let name = Some(text(item.pointer("/info/name"))).filter(|name| !name.is_empty()).unwrap_or_else(|| "Folder".into());
                        return Some((seq, TreeNode::folder(name, open_collection_nodes(item.get("items")))));
                    }
                    let parsed = parse_http_document(item, "Request");
                    parsed.request.map(|request| (parsed.seq, TreeNode::request(parsed.name, request)))
                })
                .collect()
        })
        .unwrap_or_default();
    entries.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal));
    entries.into_iter().map(|(_, node)| node).collect()
}

pub fn is_open_collection(content: &str) -> bool {
    parse_yaml(content).is_ok_and(|document| document.get("opencollection").is_some())
}

pub fn parse_open_collection(content: &str) -> Result<ImportPayload, String> {
    let document = parse_yaml(content)?;
    if document.get("opencollection").is_none() {
        return Err("Not an OpenCollection file".into());
    }
    let name = Some(text(document.pointer("/info/name"))).filter(|name| !name.is_empty()).unwrap_or_else(|| "Collection".into());
    let environments = document
        .pointer("/config/environments")
        .and_then(Value::as_array)
        .map(|environments| {
            environments
                .iter()
                .map(|environment| EnvironmentInput {
                    name: Some(text(environment.get("name"))).filter(|name| !name.is_empty()).unwrap_or_else(|| "Environment".into()),
                    variables: yaml_pairs(environment.get("variables")),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(ImportPayload { collections: vec![CollectionTree { name, items: open_collection_nodes(document.get("items")), environments }], environments: Vec::new() })
}
