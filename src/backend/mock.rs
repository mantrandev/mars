use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleTarget {
    #[default]
    Query,
    Header,
    Body,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchRule {
    pub target: RuleTarget,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockResponse {
    pub name: String,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    #[serde(default)]
    pub delay_ms: u64,
    #[serde(default)]
    pub rules: Vec<MatchRule>,
}

impl Default for MockResponse {
    fn default() -> Self {
        Self {
            name: "OK".into(),
            status: 200,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: "{\n  \"ok\": true\n}".into(),
            delay_ms: 0,
            rules: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockRoute {
    pub id: u64,
    pub method: String,
    pub path: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    pub responses: Vec<MockResponse>,
    #[serde(default)]
    pub default_response: usize,
}

fn enabled() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MockConfig {
    pub port: u16,
    #[serde(default)]
    pub routes: Vec<MockRoute>,
    #[serde(default)]
    pub next_route: u64,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self { port: 4010, routes: Vec::new(), next_route: 1 }
    }
}

impl MockConfig {
    pub fn add_route(&mut self, method: &str, path: &str) -> u64 {
        let id = self.next_route.max(1);
        self.next_route = id + 1;
        self.routes.push(MockRoute {
            id,
            method: method.to_uppercase(),
            path: normalize_path(path),
            enabled: true,
            responses: vec![MockResponse::default()],
            default_response: 0,
        });
        id
    }

    pub fn route_mut(&mut self, id: u64) -> Option<&mut MockRoute> {
        self.routes.iter_mut().find(|route| route.id == id)
    }
}

pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim();
    let path = trimmed.split('?').next().unwrap_or("");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    if path.len() > 1 { path.trim_end_matches('/').to_string() } else { path }
}

pub fn match_path(pattern: &str, path: &str) -> Option<HashMap<String, String>> {
    let pattern = normalize_path(pattern);
    let path = normalize_path(path);
    let left: Vec<&str> = pattern.split('/').filter(|part| !part.is_empty()).collect();
    let right: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let mut params = HashMap::new();
    for (index, part) in left.iter().enumerate() {
        if *part == "*" {
            return Some(params);
        }
        let candidate = right.get(index)?;
        if let Some(name) = part.strip_prefix(':') {
            params.insert(name.to_string(), candidate.to_string());
        } else if let Some(name) = part.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
            params.insert(name.to_string(), candidate.to_string());
        } else if part != candidate {
            return None;
        }
    }
    (left.len() == right.len()).then_some(params)
}

pub struct IncomingRequest {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

fn rules_match(rules: &[MatchRule], request: &IncomingRequest) -> bool {
    rules.iter().all(|rule| match rule.target {
        RuleTarget::Query => request.query.iter().any(|(key, value)| key == &rule.key && value == &rule.value),
        RuleTarget::Header => request.headers.iter().any(|(key, value)| key.eq_ignore_ascii_case(&rule.key) && value == &rule.value),
        RuleTarget::Body => request.body.contains(&rule.value),
    })
}

pub struct Resolved {
    pub route: Option<u64>,
    pub response: MockResponse,
}

pub fn resolve(config: &MockConfig, request: &IncomingRequest) -> Resolved {
    for route in config.routes.iter().filter(|route| route.enabled) {
        if route.method != "ANY" && !route.method.eq_ignore_ascii_case(&request.method) {
            continue;
        }
        let Some(params) = match_path(&route.path, &request.path) else {
            continue;
        };
        let chosen = route
            .responses
            .iter()
            .find(|response| !response.rules.is_empty() && rules_match(&response.rules, request))
            .or_else(|| route.responses.get(route.default_response))
            .or_else(|| route.responses.first())
            .cloned()
            .unwrap_or_default();
        let mut response = chosen;
        for (name, value) in params {
            response.body = response.body.replace(&format!("{{{{params.{name}}}}}"), &value);
        }
        return Resolved { route: Some(route.id), response };
    }
    Resolved {
        route: None,
        response: MockResponse {
            name: "No route".into(),
            status: 404,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: format!("{{\n  \"error\": \"No mock route for {} {}\"\n}}", request.method, request.path),
            delay_ms: 0,
            rules: Vec::new(),
        },
    }
}

#[derive(Clone, Debug)]
pub struct MockHit {
    pub server: i64,
    pub at: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub matched: bool,
    pub ms: u64,
}

pub struct RunningMock {
    pub port: u16,
    stop: Arc<AtomicBool>,
    pub config: Arc<RwLock<MockConfig>>,
    handle: Option<JoinHandle<()>>,
}

impl RunningMock {
    pub fn url(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    pub fn update(&self, config: MockConfig) {
        if let Ok(mut current) = self.config.write() {
            *current = config;
        }
    }
}

impl Drop for RunningMock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn split_query(url: &str) -> (String, Vec<(String, String)>) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let pairs = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (crate::backend::request::decode_component(key), crate::backend::request::decode_component(value))
        })
        .collect();
    (path.to_string(), pairs)
}

pub fn start(server: i64, config: MockConfig, hits: Sender<MockHit>) -> Result<RunningMock, String> {
    let port = config.port;
    let listener = tiny_http::Server::http(("127.0.0.1", port)).map_err(|error| format!("Cannot listen on port {port}: {error}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let shared = Arc::new(RwLock::new(config));
    let (thread_stop, thread_config) = (stop.clone(), shared.clone());
    let handle = std::thread::spawn(move || {
        while !thread_stop.load(Ordering::SeqCst) {
            let Ok(Some(mut incoming)) = listener.recv_timeout(Duration::from_millis(200)) else {
                continue;
            };
            let started = Instant::now();
            let mut body = String::new();
            let _ = incoming.as_reader().read_to_string(&mut body);
            let (path, query) = split_query(incoming.url());
            let request = IncomingRequest {
                method: incoming.method().as_str().to_uppercase(),
                path,
                query,
                headers: incoming.headers().iter().map(|header| (header.field.as_str().to_string(), header.value.as_str().to_string())).collect(),
                body,
            };
            let resolved = match thread_config.read() {
                Ok(config) => resolve(&config, &request),
                Err(_) => continue,
            };
            if resolved.response.delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(resolved.response.delay_ms.min(30_000)));
            }
            let mut response = tiny_http::Response::from_string(resolved.response.body.clone()).with_status_code(resolved.response.status);
            for (name, value) in &resolved.response.headers {
                if let Ok(header) = tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes()) {
                    response.add_header(header);
                }
            }
            if let Ok(header) = tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]) {
                response.add_header(header);
            }
            let _ = incoming.respond(response);
            let _ = hits.send(MockHit {
                server,
                at: chrono::Local::now().format("%H:%M:%S").to_string(),
                method: request.method,
                path: request.path,
                status: resolved.response.status,
                matched: resolved.route.is_some(),
                ms: started.elapsed().as_millis() as u64,
            });
        }
    });
    Ok(RunningMock { port, stop, config: shared, handle: Some(handle) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, path: &str) -> IncomingRequest {
        IncomingRequest { method: method.into(), path: path.into(), query: vec![], headers: vec![], body: String::new() }
    }

    #[test]
    fn matches_params_and_wildcards() {
        assert_eq!(match_path("/users/:id", "/users/42").unwrap().get("id").map(String::as_str), Some("42"));
        assert_eq!(match_path("/users/{id}/posts", "/users/7/posts/").unwrap().get("id").map(String::as_str), Some("7"));
        assert!(match_path("/files/*", "/files/a/b/c").is_some());
        assert!(match_path("/users/:id", "/users").is_none());
        assert!(match_path("/users", "/teams").is_none());
    }

    #[test]
    fn picks_the_response_whose_rules_match_and_fills_params() {
        let mut config = MockConfig::default();
        let id = config.add_route("get", "users/:id");
        let route = config.route_mut(id).unwrap();
        route.responses[0].body = "{\"id\":\"{{params.id}}\"}".into();
        route.responses.push(MockResponse {
            name: "Missing".into(),
            status: 404,
            rules: vec![MatchRule { target: RuleTarget::Query, key: "missing".into(), value: "1".into() }],
            ..MockResponse::default()
        });

        let found = resolve(&config, &request("GET", "/users/9"));
        assert_eq!((found.route, found.response.status, found.response.body.as_str()), (Some(id), 200, "{\"id\":\"9\"}"));

        let mut missing = request("GET", "/users/9");
        missing.query = vec![("missing".into(), "1".into())];
        assert_eq!(resolve(&config, &missing).response.status, 404);

        let unknown = resolve(&config, &request("POST", "/users/9"));
        assert_eq!((unknown.route, unknown.response.status), (None, 404));
    }

    #[test]
    fn serves_routes_over_http() {
        let mut config = MockConfig { port: 0, ..MockConfig::default() };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        config.port = listener.local_addr().unwrap().port();
        drop(listener);
        config.add_route("GET", "/ping");
        let (sender, receiver) = std::sync::mpsc::channel();
        let running = start(1, config, sender).unwrap();

        let response = reqwest::blocking::get(format!("{}/ping", running.url())).unwrap();
        assert_eq!(response.status().as_u16(), 200);
        assert_eq!(response.text().unwrap(), "{\n  \"ok\": true\n}");
        let hit = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((hit.method.as_str(), hit.path.as_str(), hit.status, hit.matched), ("GET", "/ping", 200, true));

        let missing = reqwest::blocking::get(format!("{}/nope", running.url())).unwrap();
        assert_eq!(missing.status().as_u16(), 404);
    }
}
