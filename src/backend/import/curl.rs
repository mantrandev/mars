use crate::backend::model::{Auth, AuthMode, Body, BodyMode, KeyValue, RequestData, TreeNode};
use crate::backend::request::split_query;

const FLAGS_WITH_VALUE: [&str; 23] = [
    "-A", "--user-agent", "-b", "--cookie", "-c", "--cookie-jar", "-e", "--referer", "-o", "--output", "-m", "--max-time",
    "--connect-timeout", "-x", "--proxy", "--cacert", "--cert", "--key", "-w", "--write-out", "--retry", "-F", "--form",
];
const DATA_FLAGS: [&str; 6] = ["-d", "--data", "--data-raw", "--data-binary", "--data-ascii", "--data-urlencode"];

pub fn tokenize(command: &str) -> Vec<String> {
    let source = command.replace("\\\r\n", " ").replace("\\\n", " ");
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut index = 0;
    while index < chars.len() {
        let char = chars[index];
        if let Some(open) = quote {
            if char == open {
                quote = None;
            } else if char == '\\' && open == '"' && index + 1 < chars.len() {
                index += 1;
                current.push(chars[index]);
            } else {
                current.push(char);
            }
        } else if char == '"' || char == '\'' {
            quote = Some(char);
            started = true;
        } else if char == '\\' && index + 1 < chars.len() {
            index += 1;
            current.push(chars[index]);
            started = true;
        } else if char.is_whitespace() {
            if started {
                tokens.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(char);
            started = true;
        }
        index += 1;
    }
    if started {
        tokens.push(current);
    }
    tokens
}

fn strip_origin(url: &str) -> String {
    let Some(position) = url.find("://") else {
        return url.to_string();
    };
    let scheme = &url[..position];
    let valid = scheme.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && scheme.chars().all(|char| char.is_ascii_alphanumeric() || matches!(char, '+' | '.' | '-'));
    let after = &url[position + 3..];
    if !valid || after.is_empty() || after.starts_with('/') {
        return url.to_string();
    }
    match after.find('/') {
        Some(slash) => after[slash..].to_string(),
        None => String::new(),
    }
}

pub fn parse_curl(command: &str) -> Result<TreeNode, String> {
    let tokens = tokenize(command.trim());
    if tokens.first().map(String::as_str) != Some("curl") {
        return Err("Command must start with \"curl\"".into());
    }

    let mut method = String::new();
    let mut url = String::new();
    let mut force_query = false;
    let mut json_flag = false;
    let mut headers = Vec::new();
    let mut data = Vec::new();
    let mut auth = Auth::default();

    let mut index = 1;
    while index < tokens.len() {
        let token = tokens[index].as_str();
        let mut next = || {
            index += 1;
            tokens.get(index).cloned().unwrap_or_default()
        };
        if token == "-X" || token == "--request" {
            method = next().to_uppercase();
        } else if token == "-H" || token == "--header" {
            let header = next();
            if let Some(separator) = header.find(':').filter(|&separator| separator > 0) {
                headers.push(KeyValue::on(header[..separator].trim(), header[separator + 1..].trim()));
            }
        } else if DATA_FLAGS.contains(&token) {
            data.push(next());
        } else if token == "--json" {
            data.push(next());
            json_flag = true;
        } else if token == "-u" || token == "--user" {
            let credentials = next();
            let (username, password) = credentials.split_once(':').unwrap_or((credentials.as_str(), ""));
            auth = Auth { mode: AuthMode::Basic, username: username.into(), password: password.into(), ..Auth::default() };
        } else if token == "--url" {
            url = next();
        } else if token == "-G" || token == "--get" {
            force_query = true;
        } else if token == "-I" || token == "--head" {
            if method.is_empty() {
                method = "HEAD".into();
            }
        } else if FLAGS_WITH_VALUE.contains(&token) {
            next();
        } else if !token.starts_with('-') && url.is_empty() {
            url = token.to_string();
        }
        index += 1;
    }
    if url.is_empty() {
        return Err("No URL found in the curl command".into());
    }

    let (base_url, mut params) = split_query(&url);
    let mut body = Body::default();
    let payload = data.join("&");
    let content_type = headers
        .iter()
        .find(|header: &&KeyValue| header.name.eq_ignore_ascii_case("content-type"))
        .map(|header| header.value.to_lowercase())
        .unwrap_or_default();

    if !data.is_empty() && force_query {
        params.extend(split_query(&format!("?{payload}")).1);
    } else if !data.is_empty() {
        let looks_json = serde_json::from_str::<serde_json::Value>(&payload).is_ok();
        if json_flag || content_type.contains("json") || (content_type.is_empty() && looks_json) {
            body = Body { mode: BodyMode::Json, text: payload, form: vec![], multipart: vec![] };
        } else if content_type.contains("xml") {
            body = Body { mode: BodyMode::Xml, text: payload, form: vec![], multipart: vec![] };
        } else if content_type.is_empty() || content_type.contains("x-www-form-urlencoded") {
            body = Body { mode: BodyMode::Form, text: String::new(), form: split_query(&format!("?{payload}")).1, multipart: vec![] };
        } else {
            body = Body { mode: BodyMode::Text, text: payload, form: vec![], multipart: vec![] };
        }
    }

    let method = if !method.is_empty() {
        method
    } else if !data.is_empty() && !force_query {
        "POST".into()
    } else {
        "GET".into()
    };
    let path = strip_origin(&base_url);
    let path = if path.is_empty() { "/".to_string() } else { path };
    Ok(TreeNode::request(format!("{method} {path}"), RequestData { method, url: base_url, params, headers, body, auth, ..RequestData::default() }))
}
