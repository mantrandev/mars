use crate::backend::http;
use crate::backend::model::{AuthMode, BodyMode, Grant, HttpRequest, HttpResponse, KeyValue, RequestData};
use crate::backend::request::{DEFAULT_TIMEOUT_MS, build_http_request, encode_component, interpolate, variable_map};
use crate::backend::script::{self, ScriptLog, TestResult, parse_assertion};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct CachedToken {
    pub token: String,
    pub expires: Option<Instant>,
}

pub type TokenCache = Arc<Mutex<HashMap<String, CachedToken>>>;

#[derive(Clone, Debug, Default)]
pub struct RunInput {
    pub environment: Vec<KeyValue>,
    pub environment_name: String,
    pub runtime: HashMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct RunOutput {
    pub sent: Option<HttpRequest>,
    pub response: Result<HttpResponse, String>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<ScriptLog>,
    pub runtime: HashMap<String, String>,
    pub environment_changes: Vec<(String, String)>,
}

fn string_map(map: &Map<String, Value>) -> HashMap<String, String> {
    map.iter().map(|(key, value)| (key.clone(), value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string()))).collect()
}

fn merged(environment: &[KeyValue], runtime: &HashMap<String, String>) -> Vec<KeyValue> {
    let mut variables: Vec<KeyValue> = environment.iter().filter(|variable| variable.is_active()).cloned().collect();
    for (name, value) in runtime {
        variables.retain(|variable| &variable.name != name);
        variables.push(KeyValue::on(name.clone(), value.clone()));
    }
    variables
}

fn token_key(data: &RequestData, resolve: &dyn Fn(&str) -> String) -> String {
    [&data.auth.token_url, &data.auth.client_id, &data.auth.scope, &data.auth.username].iter().map(|part| resolve(part)).collect::<Vec<_>>().join("|")
}

pub fn fetch_token(client: &reqwest::blocking::Client, data: &RequestData, variables: &[KeyValue]) -> Result<CachedToken, String> {
    let values = variable_map(variables);
    let resolve = |value: &str| interpolate(value, &values);
    let url = resolve(&data.auth.token_url);
    if url.trim().is_empty() {
        return Err("OAuth 2.0: the access token URL is empty".into());
    }
    let mut fields = vec![("grant_type", data.auth.grant.key().to_string()), ("client_id", resolve(&data.auth.client_id))];
    if !data.auth.client_secret.is_empty() {
        fields.push(("client_secret", resolve(&data.auth.client_secret)));
    }
    if !data.auth.scope.trim().is_empty() {
        fields.push(("scope", resolve(&data.auth.scope)));
    }
    if data.auth.grant == Grant::Password {
        fields.push(("username", resolve(&data.auth.username)));
        fields.push(("password", resolve(&data.auth.password)));
    }
    let body = fields.iter().map(|(name, value)| format!("{name}={}", encode_component(value))).collect::<Vec<_>>().join("&");
    let response = http::send(
        client,
        HttpRequest {
            method: "POST".into(),
            url: url.clone(),
            headers: vec![("Content-Type".into(), "application/x-www-form-urlencoded".into()), ("Accept".into(), "application/json".into())],
            body: Some(body),
            timeout_ms: DEFAULT_TIMEOUT_MS,
            ..HttpRequest::default()
        },
    )
    .map_err(|error| format!("OAuth 2.0 token request failed: {error}"))?;
    if !(200..300).contains(&response.status) {
        return Err(format!("OAuth 2.0 token request to {url} returned {} {}: {}", response.status, response.status_text, response.body.chars().take(300).collect::<String>()));
    }
    let parsed: Value = serde_json::from_str(&response.body).map_err(|_| format!("OAuth 2.0: the token response is not JSON: {}", response.body.chars().take(200).collect::<String>()))?;
    let token = parsed.get("access_token").and_then(Value::as_str).ok_or("OAuth 2.0: the token response has no access_token")?.to_string();
    let expires = parsed.get("expires_in").and_then(Value::as_u64).map(|seconds| Instant::now() + Duration::from_secs(seconds.saturating_sub(10)));
    Ok(CachedToken { token, expires })
}

pub fn oauth_token(client: &reqwest::blocking::Client, data: &RequestData, variables: &[KeyValue], cache: &TokenCache) -> Result<String, String> {
    let values = variable_map(variables);
    let key = token_key(data, &|value| interpolate(value, &values));
    if let Ok(cached) = cache.lock()
        && let Some(token) = cached.get(&key)
        && token.expires.is_none_or(|expires| expires > Instant::now())
    {
        return Ok(token.token.clone());
    }
    let fresh = fetch_token(client, data, variables)?;
    let token = fresh.token.clone();
    if let Ok(mut cached) = cache.lock() {
        cached.insert(key, fresh);
    }
    Ok(token)
}

fn request_json(data: &RequestData) -> Value {
    let headers: Map<String, Value> = data.headers.iter().filter(|header| header.is_active()).map(|header| (header.name.clone(), Value::String(header.value.clone()))).collect();
    json!({ "method": data.method, "url": data.url, "headers": headers, "body": data.body.text })
}

fn apply_request(data: &mut RequestData, changed: &Value) {
    if let Some(method) = changed.get("method").and_then(Value::as_str) {
        data.method = method.to_uppercase();
    }
    if let Some(url) = changed.get("url").and_then(Value::as_str) {
        data.url = url.to_string();
    }
    if let Some(headers) = changed.get("headers").and_then(Value::as_object) {
        data.headers = headers.iter().map(|(name, value)| KeyValue::on(name.clone(), value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string()))).collect();
    }
    if let Some(body) = changed.get("body").and_then(Value::as_str)
        && body != data.body.text
    {
        data.body.text = body.to_string();
        if matches!(data.body.mode, BodyMode::None | BodyMode::Form | BodyMode::Multipart) {
            data.body.mode = BodyMode::Json;
        }
    }
}

fn environment_json(environment: &[KeyValue]) -> Map<String, Value> {
    environment.iter().filter(|variable| variable.is_active()).map(|variable| (variable.name.clone(), Value::String(variable.value.clone()))).collect()
}

pub fn execute(client: &reqwest::blocking::Client, original: &RequestData, input: RunInput, cache: &TokenCache) -> RunOutput {
    let mut data = original.clone();
    let mut runtime = input.runtime.clone();
    let mut environment = input.environment.clone();
    let mut tests = Vec::new();
    let mut logs = Vec::new();
    let mut environment_changes: Vec<(String, String)> = Vec::new();
    let record_environment = |environment: &mut Vec<KeyValue>, changed: &Map<String, Value>, changes: &mut Vec<(String, String)>| {
        for (name, value) in string_map(changed) {
            let current = environment.iter().find(|variable| variable.name == name && variable.enabled).map(|variable| variable.value.clone());
            if current.as_deref() != Some(value.as_str()) {
                environment.retain(|variable| variable.name != name);
                environment.push(KeyValue::on(name.clone(), value.clone()));
                changes.retain(|(existing, _)| existing != &name);
                changes.push((name, value));
            }
        }
    };

    if !data.scripts.pre_request.trim().is_empty() {
        let output = script::run(
            &[("pre-request", &data.scripts.pre_request)],
            json!({ "request": request_json(&data), "vars": runtime, "env": environment_json(&environment), "envName": input.environment_name }),
            &[],
        );
        logs.extend(output.logs.iter().cloned());
        if let Some(error) = output.error {
            logs.push(ScriptLog { level: "error".into(), text: error.clone() });
            return RunOutput { sent: None, response: Err(format!("Pre-request script failed: {error}")), tests, logs, runtime, environment_changes };
        }
        apply_request(&mut data, &output.request);
        runtime = string_map(&output.vars);
        record_environment(&mut environment, &output.env, &mut environment_changes);
    }

    let variables = merged(&environment, &runtime);
    let mut request = build_http_request(&data, &variables, DEFAULT_TIMEOUT_MS);
    if data.auth.mode == AuthMode::OAuth2 && !request.headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("authorization")) {
        match oauth_token(client, &data, &variables, cache) {
            Ok(token) => request.headers.push(("Authorization".into(), format!("Bearer {token}"))),
            Err(error) => return RunOutput { sent: Some(request), response: Err(error), tests, logs, runtime, environment_changes },
        }
    }
    let sent = request.clone();
    let response = http::send(client, request);

    let assertions: Vec<_> = data.assertions.iter().filter(|row| row.is_active()).map(|row| parse_assertion(&row.name, &interpolate(&row.value, &variable_map(&variables)))).collect();
    let has_post = !data.scripts.post_response.trim().is_empty() || !data.scripts.tests.trim().is_empty() || !assertions.is_empty();
    if let (Ok(done), true) = (&response, has_post) {
        let headers: Map<String, Value> = done.headers.iter().map(|(name, value)| (name.clone(), Value::String(value.clone()))).collect();
        let output = script::run(
            &[("post-response", &data.scripts.post_response), ("tests", &data.scripts.tests)],
            json!({
                "request": request_json(&data),
                "response": { "status": done.status, "statusText": done.status_text, "headers": headers, "body": done.body, "responseTime": done.duration_ms },
                "vars": runtime,
                "env": environment_json(&environment),
                "envName": input.environment_name,
            }),
            &assertions,
        );
        logs.extend(output.logs.iter().cloned());
        if let Some(error) = &output.error {
            logs.push(ScriptLog { level: "error".into(), text: error.clone() });
            tests.push(TestResult { name: "script error".into(), passed: false, error: error.clone() });
        }
        tests.extend(output.tests.iter().cloned());
        runtime = string_map(&output.vars);
        record_environment(&mut environment, &output.env, &mut environment_changes);
    }
    RunOutput { sent: Some(sent), response, tests, logs, runtime, environment_changes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::model::{Auth, Scripts};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn serve(replies: Vec<&'static str>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            replies
                .into_iter()
                .map(|reply| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut buffer = [0u8; 8192];
                    let read = stream.read(&mut buffer).unwrap();
                    stream.write_all(reply.as_bytes()).unwrap();
                    String::from_utf8_lossy(&buffer[..read]).into_owned()
                })
                .collect()
        });
        (base, handle)
    }

    #[test]
    fn runs_scripts_oauth_and_tests_around_a_request() {
        let reply_with = |body: &str| -> &'static str {
            Box::leak(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_boxed_str())
        };
        let token = reply_with("{\"access_token\":\"tok-1\",\"expires_in\":3600}");
        let reply = reply_with("{\"id\":5,\"ok\":1}");
        let (base, server) = serve(vec![token, reply]);
        let data = RequestData {
            method: "GET".into(),
            url: "{{base}}/items/{{id}}".into(),
            auth: Auth { mode: AuthMode::OAuth2, token_url: "{{base}}/token".into(), client_id: "cid".into(), client_secret: "sec".into(), ..Auth::default() },
            scripts: Scripts {
                pre_request: "bru.setVar('id', 5); req.setHeader('X-Run', 'yes');".into(),
                post_response: "bru.setEnvVar('lastId', res.body.id);".into(),
                tests: "test('ok', () => expect(res.status).to.equal(200));".into(),
            },
            assertions: vec![KeyValue::on("res.body.id", "eq {{id}}")],
            ..RequestData::default()
        };
        let cache: TokenCache = Arc::default();
        let output = execute(&http::client(), &data, RunInput { environment: vec![KeyValue::on("base", base)], ..RunInput::default() }, &cache);
        let requests = server.join().unwrap();

        assert!(requests[0].starts_with("POST /token"));
        assert!(requests[0].contains("grant_type=client_credentials&client_id=cid&client_secret=sec"));
        assert!(requests[1].starts_with("GET /items/5"));
        assert!(requests[1].contains("authorization: Bearer tok-1"));
        assert!(requests[1].contains("x-run: yes"));
        assert_eq!(output.response.unwrap().status, 200);
        assert_eq!(output.tests.iter().map(|test| (test.name.as_str(), test.passed)).collect::<Vec<_>>(), vec![("ok", true), ("assert: res.body.id eq 5", true)]);
        assert_eq!(output.runtime.get("id").map(String::as_str), Some("5"));
        assert_eq!(output.environment_changes, vec![("lastId".to_string(), "5".to_string())]);
        assert_eq!(cache.lock().unwrap().len(), 1);
    }

    #[test]
    fn stops_when_the_pre_request_script_throws() {
        let data = RequestData { url: "http://127.0.0.1:1".into(), scripts: Scripts { pre_request: "throw new Error('nope')".into(), ..Scripts::default() }, ..RequestData::default() };
        let output = execute(&http::client(), &data, RunInput::default(), &TokenCache::default());
        assert_eq!(output.sent, None);
        assert!(output.response.unwrap_err().contains("nope"));
    }
}
