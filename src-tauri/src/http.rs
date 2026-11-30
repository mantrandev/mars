use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::State;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRequest {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResponse {
    status: u16,
    status_text: String,
    headers: Vec<(String, String)>,
    body: String,
    size: usize,
    duration_ms: u64,
}

pub async fn send(client: &reqwest::Client, request: HttpRequest) -> Result<HttpResponse, String> {
    let method = reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|error| error.to_string())?;
    let mut builder = client.request(method, &request.url).timeout(Duration::from_millis(request.timeout_ms));
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    if let Some(body) = request.body {
        builder = builder.body(body);
    }

    let started = Instant::now();
    let response = builder.send().await.map_err(describe)?;
    let status = response.status();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| (name.to_string(), String::from_utf8_lossy(value.as_bytes()).into_owned()))
        .collect();
    let bytes = response.bytes().await.map_err(describe)?;

    Ok(HttpResponse {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_string(),
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
        size: bytes.len(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn describe(error: reqwest::Error) -> String {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        message = format!("{message}: {cause}");
        source = cause.source();
    }
    message
}

#[tauri::command]
pub async fn send_request(client: State<'_, reqwest::Client>, request: HttpRequest) -> Result<HttpResponse, String> {
    send(&client, request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn serve_once(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/echo", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).unwrap();
            stream.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&buffer[..read]).into_owned()
        });
        (url, handle)
    }

    #[tokio::test]
    async fn sends_method_headers_and_body_and_reads_the_response() {
        let (url, server) = serve_once("HTTP/1.1 201 Created\r\nX-Reply: yes\r\nContent-Length: 2\r\n\r\nok");
        let response = send(
            &reqwest::Client::new(),
            HttpRequest {
                method: "POST".into(),
                url,
                headers: vec![("X-Token".into(), "abc".into())],
                body: Some("{\"a\":1}".into()),
                timeout_ms: 5000,
            },
        )
        .await
        .unwrap();

        let received = server.join().unwrap();
        assert!(received.starts_with("POST /echo HTTP/1.1"));
        assert!(received.contains("x-token: abc"));
        assert!(received.ends_with("{\"a\":1}"));
        assert_eq!(response.status, 201);
        assert_eq!(response.body, "ok");
        assert_eq!(response.size, 2);
        assert!(response.headers.contains(&("x-reply".into(), "yes".into())));
    }

    #[tokio::test]
    async fn reports_a_connection_failure_as_an_error() {
        let result = send(
            &reqwest::Client::new(),
            HttpRequest { method: "GET".into(), url: "http://127.0.0.1:1/".into(), headers: vec![], body: None, timeout_ms: 2000 },
        )
        .await;

        assert!(result.is_err());
    }
}
