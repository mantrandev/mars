use super::model::{AuthMode, BodyMode, HttpRequest, KeyValue, Part, RequestData, file_path};
use base64::Engine;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use std::collections::HashMap;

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

pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;

pub fn encode_component(value: &str) -> String {
    utf8_percent_encode(value, COMPONENT).to_string()
}

pub fn decode_component(value: &str) -> String {
    let spaced = value.replace('+', " ");
    match percent_decode_str(&spaced).decode_utf8() {
        Ok(decoded) => decoded.into_owned(),
        Err(_) => spaced,
    }
}

pub fn split_query(url: &str) -> (String, Vec<KeyValue>) {
    let Some(query_start) = url.find('?') else {
        return (url.to_string(), Vec::new());
    };
    let hash_start = url[query_start..].find('#').map(|offset| query_start + offset);
    let query = &url[query_start + 1..hash_start.unwrap_or(url.len())];
    let params = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.find('=') {
            Some(separator) => KeyValue::on(decode_component(&pair[..separator]), decode_component(&pair[separator + 1..])),
            None => KeyValue::on(decode_component(pair), ""),
        })
        .collect();
    let rest = hash_start.map(|start| &url[start..]).unwrap_or("");
    (format!("{}{}", &url[..query_start], rest), params)
}

pub fn interpolate(template: &str, variables: &HashMap<String, String>) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let replaced = after.find("}}").and_then(|end| {
            let inner = &after[..end];
            if inner.contains('{') || inner.contains('}') {
                return None;
            }
            let name = inner.trim();
            if name.is_empty() {
                return None;
            }
            variables.get(name).cloned().or_else(|| dynamic_variable(name)).map(|value| (value, end + 2))
        });
        match replaced {
            Some((value, consumed)) => {
                output.push_str(&value);
                rest = &after[consumed..];
            }
            None => {
                output.push('{');
                rest = &rest[start + 1..];
            }
        }
    }
    output.push_str(rest);
    output
}

fn iso_timestamp(seconds: u64, millis: u32) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn dynamic_variable(name: &str) -> Option<String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    match name {
        "$timestamp" => Some(now.as_secs().to_string()),
        "$isoTimestamp" => Some(iso_timestamp(now.as_secs(), now.subsec_millis())),
        "$randomUUID" | "$guid" => Some(uuid::Uuid::new_v4().to_string()),
        "$randomInt" => Some((uuid::Uuid::new_v4().as_u128() % 1001).to_string()),
        _ => None,
    }
}

pub fn variable_map(environment: &[KeyValue]) -> HashMap<String, String> {
    environment
        .iter()
        .filter(|variable| variable.is_active())
        .map(|variable| (variable.name.clone(), variable.value.clone()))
        .collect()
}

fn has_scheme(url: &str) -> bool {
    let Some(position) = url.find("://") else {
        return false;
    };
    let scheme = &url[..position];
    let mut chars = scheme.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
        && chars.all(|char| char.is_ascii_alphanumeric() || matches!(char, '+' | '.' | '-'))
}

pub fn build_http_request(data: &RequestData, environment: &[KeyValue], timeout_ms: u64) -> HttpRequest {
    let variables = variable_map(environment);
    let resolve = |value: &str| interpolate(value, &variables);
    let encode_pairs = |list: &[KeyValue]| {
        list.iter()
            .filter(|entry| entry.is_active())
            .map(|entry| format!("{}={}", encode_component(&resolve(&entry.name)), encode_component(&resolve(&entry.value))))
            .collect::<Vec<_>>()
            .join("&")
    };

    let mut url = resolve(&data.url).trim().to_string();
    if !url.is_empty() && !has_scheme(&url) {
        url = format!("http://{url}");
    }
    let query = encode_pairs(&data.params);
    if !query.is_empty() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&query);
    }

    let mut headers: Vec<(String, String)> = data
        .headers
        .iter()
        .filter(|header| header.is_active())
        .map(|header| (resolve(&header.name), resolve(&header.value)))
        .collect();
    let has_header = |headers: &[(String, String)], name: &str| headers.iter().any(|(existing, _)| existing.eq_ignore_ascii_case(name));

    if !has_header(&headers, "authorization") {
        match data.auth.mode {
            AuthMode::Bearer => headers.push(("Authorization".into(), format!("Bearer {}", resolve(&data.auth.token)))),
            AuthMode::Basic => {
                let credentials = format!("{}:{}", resolve(&data.auth.username), resolve(&data.auth.password));
                let encoded = base64::engine::general_purpose::STANDARD.encode(credentials.as_bytes());
                headers.push(("Authorization".into(), format!("Basic {encoded}")));
            }
            AuthMode::ApiKey if !data.auth.key_in_query && !data.auth.key_name.trim().is_empty() => {
                headers.push((resolve(&data.auth.key_name), resolve(&data.auth.key_value)));
            }
            AuthMode::ApiKey | AuthMode::OAuth2 | AuthMode::None => {}
        }
    }
    if data.auth.mode == AuthMode::ApiKey && data.auth.key_in_query && !data.auth.key_name.trim().is_empty() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&format!("{}={}", encode_component(&resolve(&data.auth.key_name)), encode_component(&resolve(&data.auth.key_value))));
    }

    let parts: Vec<Part> = if data.body.mode == BodyMode::Multipart {
        data.body
            .multipart
            .iter()
            .filter(|field| field.is_active())
            .map(|field| {
                let name = resolve(&field.name);
                match file_path(&field.value) {
                    Some(path) => Part::File(name, resolve(path)),
                    None => Part::Text(name, resolve(&field.value)),
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let body = match data.body.mode {
        BodyMode::None | BodyMode::Multipart => None,
        BodyMode::Form => Some(encode_pairs(&data.body.form)),
        _ => Some(resolve(&data.body.text)),
    };
    if body.is_some()
        && !has_header(&headers, "content-type")
        && let Some(content_type) = data.body.mode.content_type()
    {
        headers.push(("Content-Type".into(), content_type.into()));
    }

    HttpRequest { method: data.method.clone(), url, headers, body, parts, timeout_ms }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeHeader {
    pub name: String,
    pub value: String,
    pub source: &'static str,
}

pub fn runtime_headers(data: &RequestData, environment: &[KeyValue]) -> Vec<RuntimeHeader> {
    let typed: Vec<String> = data.headers.iter().filter(|header| header.is_active()).map(|header| header.name.to_ascii_lowercase()).collect();
    let built = build_http_request(data, environment, DEFAULT_TIMEOUT_MS);
    let mut headers: Vec<RuntimeHeader> = built
        .headers
        .iter()
        .filter(|(name, _)| !typed.contains(&name.to_ascii_lowercase()))
        .map(|(name, value)| RuntimeHeader {
            name: name.clone(),
            value: value.clone(),
            source: if name.eq_ignore_ascii_case("authorization") { "from Auth" } else { "from Body" },
        })
        .collect();
    let defaults = [
        ("User-Agent", crate::backend::http::USER_AGENT.to_string()),
        ("Accept", "*/*".to_string()),
        ("Accept-Encoding", crate::backend::http::ACCEPT_ENCODING.to_string()),
        ("Host", "<derived from request URL>".to_string()),
    ];
    for (name, value) in defaults {
        if !typed.contains(&name.to_ascii_lowercase()) {
            headers.push(RuntimeHeader { name: name.into(), value, source: "added by Mars" });
        }
    }
    headers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::model::{Auth, Body};

    fn variables() -> Vec<KeyValue> {
        vec![KeyValue::on("host", "https://api.test"), KeyValue::on("token", "abc"), KeyValue::new("off", "x", false)]
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
    }

    #[test]
    fn fills_dynamic_variables_unless_the_environment_defines_them() {
        let empty = HashMap::new();
        let uuid = interpolate("{{$randomUUID}}", &empty);
        assert_eq!((uuid.len(), uuid.matches('-').count()), (36, 4));
        assert!(interpolate("{{$timestamp}}", &empty).parse::<u64>().unwrap() > 1_700_000_000);
        assert_eq!(interpolate("{{$unknown}}", &empty), "{{$unknown}}");
        let defined = HashMap::from([("$timestamp".to_string(), "fixed".to_string())]);
        assert_eq!(interpolate("{{$timestamp}}", &defined), "fixed");
    }

    #[test]
    fn formats_iso_timestamps_in_utc() {
        assert_eq!(iso_timestamp(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_timestamp(1_709_210_096, 7), "2024-02-29T12:34:56.007Z");
    }

    #[test]
    fn adds_api_keys_to_the_header_or_the_query() {
        let mut data = RequestData {
            url: "a.test/x".into(),
            auth: Auth { mode: AuthMode::ApiKey, key_name: "X-Key".into(), key_value: "{{token}}".into(), ..Auth::default() },
            ..RequestData::default()
        };
        assert_eq!(build_http_request(&data, &variables(), DEFAULT_TIMEOUT_MS).headers, pairs(&[("X-Key", "abc")]));
        data.auth.key_in_query = true;
        let request = build_http_request(&data, &variables(), DEFAULT_TIMEOUT_MS);
        assert_eq!((request.url.as_str(), request.headers.len()), ("http://a.test/x?X-Key=abc", 0));
    }

    #[test]
    fn turns_multipart_rows_into_text_and_file_parts() {
        let data = RequestData {
            url: "a.test".into(),
            body: Body {
                mode: BodyMode::Multipart,
                multipart: vec![KeyValue::on("name", "{{token}}"), KeyValue::on("avatar", "@file(/tmp/a.png)"), KeyValue::new("skip", "x", false)],
                ..Body::default()
            },
            ..RequestData::default()
        };
        let request = build_http_request(&data, &variables(), DEFAULT_TIMEOUT_MS);
        assert_eq!(request.parts, vec![Part::Text("name".into(), "abc".into()), Part::File("avatar".into(), "/tmp/a.png".into())]);
        assert_eq!((request.body, request.headers.len()), (None, 0));
    }

    #[test]
    fn lists_headers_mars_adds_on_top_of_the_typed_ones() {
        let data = RequestData {
            url: "a.test".into(),
            headers: vec![KeyValue::on("accept", "application/json")],
            body: Body { mode: BodyMode::Json, text: "{}".into(), form: vec![], multipart: vec![] },
            auth: Auth { mode: AuthMode::Bearer, token: "t".into(), ..Auth::default() },
            ..RequestData::default()
        };
        let names: Vec<(String, &str)> = runtime_headers(&data, &[]).into_iter().map(|header| (header.name, header.source)).collect();
        assert_eq!(
            names,
            vec![
                ("Authorization".to_string(), "from Auth"),
                ("Content-Type".to_string(), "from Body"),
                ("User-Agent".to_string(), "added by Mars"),
                ("Accept-Encoding".to_string(), "added by Mars"),
                ("Host".to_string(), "added by Mars"),
            ]
        );
    }

    #[test]
    fn moves_the_query_string_into_params() {
        assert_eq!(
            split_query("https://a.test/x?q=hello%20world&flag&n=1+2#top"),
            (
                "https://a.test/x#top".to_string(),
                vec![KeyValue::on("q", "hello world"), KeyValue::on("flag", ""), KeyValue::on("n", "1 2")]
            )
        );
    }

    #[test]
    fn interpolates_variables_and_appends_enabled_params() {
        let data = RequestData {
            url: "{{host}}/users?page=1".into(),
            params: vec![KeyValue::on("q", "a b"), KeyValue::new("skip", "x", false)],
            headers: vec![KeyValue::on("X-Token", "{{token}}"), KeyValue::on("X-Unknown", "{{missing}}{{off}}")],
            ..RequestData::default()
        };
        let request = build_http_request(&data, &variables(), DEFAULT_TIMEOUT_MS);
        assert_eq!(request.url, "https://api.test/users?page=1&q=a%20b");
        assert_eq!(request.headers, pairs(&[("X-Token", "abc"), ("X-Unknown", "{{missing}}{{off}}")]));
        assert_eq!(request.body, None);
    }

    #[test]
    fn adds_a_scheme_when_the_url_has_none() {
        let data = RequestData { url: "localhost:3000/a".into(), ..RequestData::default() };
        assert_eq!(build_http_request(&data, &[], DEFAULT_TIMEOUT_MS).url, "http://localhost:3000/a");
    }

    #[test]
    fn sends_a_json_body_with_a_default_content_type() {
        let data = RequestData {
            method: "POST".into(),
            url: "a.test".into(),
            body: Body { mode: BodyMode::Json, text: "{\"t\":\"{{token}}\"}".into(), form: vec![], multipart: vec![] },
            ..RequestData::default()
        };
        let request = build_http_request(&data, &variables(), DEFAULT_TIMEOUT_MS);
        assert_eq!(request.body.as_deref(), Some("{\"t\":\"abc\"}"));
        assert_eq!(request.headers, pairs(&[("Content-Type", "application/json")]));
    }

    #[test]
    fn keeps_a_content_type_the_user_set() {
        let data = RequestData {
            url: "a.test".into(),
            headers: vec![KeyValue::on("content-type", "application/vnd.api+json")],
            body: Body { mode: BodyMode::Json, text: "{}".into(), form: vec![], multipart: vec![] },
            ..RequestData::default()
        };
        assert_eq!(build_http_request(&data, &[], DEFAULT_TIMEOUT_MS).headers, pairs(&[("content-type", "application/vnd.api+json")]));
    }

    #[test]
    fn encodes_a_form_body() {
        let data = RequestData {
            url: "a.test".into(),
            body: Body {
                mode: BodyMode::Form,
                text: String::new(),
                form: vec![KeyValue::on("a", "1 2"), KeyValue::on("b", "x&y"), KeyValue::new("c", "z", false)],
                multipart: vec![],
            },
            ..RequestData::default()
        };
        let request = build_http_request(&data, &[], DEFAULT_TIMEOUT_MS);
        assert_eq!(request.body.as_deref(), Some("a=1%202&b=x%26y"));
        assert_eq!(request.headers, pairs(&[("Content-Type", "application/x-www-form-urlencoded")]));
    }

    #[test]
    fn builds_bearer_and_basic_authorization_headers() {
        let bearer = RequestData {
            url: "a.test".into(),
            auth: Auth { mode: AuthMode::Bearer, token: "{{token}}".into(), ..Auth::default() },
            ..RequestData::default()
        };
        let basic = RequestData {
            url: "a.test".into(),
            auth: Auth { mode: AuthMode::Basic, username: "user".into(), password: "pässword".into(), ..Auth::default() },
            ..RequestData::default()
        };
        assert_eq!(build_http_request(&bearer, &variables(), DEFAULT_TIMEOUT_MS).headers, pairs(&[("Authorization", "Bearer abc")]));
        assert_eq!(build_http_request(&basic, &[], DEFAULT_TIMEOUT_MS).headers, pairs(&[("Authorization", "Basic dXNlcjpww6Rzc3dvcmQ=")]));
    }
}
