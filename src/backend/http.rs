use super::model::{HttpRequest, HttpResponse, Part};
use std::time::{Duration, Instant};

pub const USER_AGENT: &str = concat!("mars/", env!("CARGO_PKG_VERSION"));
pub const ACCEPT_ENCODING: &str = "gzip, br, deflate";

pub fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder().user_agent(USER_AGENT).build().expect("http client")
}

pub fn send(client: &reqwest::blocking::Client, request: HttpRequest) -> Result<HttpResponse, String> {
    let method = reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|error| error.to_string())?;
    let mut builder = client.request(method, &request.url).timeout(Duration::from_millis(request.timeout_ms));
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    if !request.parts.is_empty() {
        let mut form = reqwest::blocking::multipart::Form::new();
        for part in request.parts {
            form = match part {
                Part::Text(name, value) => form.text(name, value),
                Part::File(name, path) => form.file(name.clone(), &path).map_err(|error| format!("Cannot attach {path} as {name}: {error}"))?,
            };
        }
        builder = builder.multipart(form);
    } else if let Some(body) = request.body {
        builder = builder.body(body);
    }

    let started = Instant::now();
    let response = builder.send().map_err(describe)?;
    let status = response.status();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| (name.to_string(), String::from_utf8_lossy(value.as_bytes()).into_owned()))
        .collect();
    let bytes = response.bytes().map_err(describe)?;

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

    #[test]
    fn sends_method_headers_and_body_and_reads_the_response() {
        let (url, server) = serve_once("HTTP/1.1 201 Created\r\nX-Reply: yes\r\nContent-Length: 2\r\n\r\nok");
        let response = send(
            &client(),
            HttpRequest {
                method: "POST".into(),
                url,
                headers: vec![("X-Token".into(), "abc".into())],
                body: Some("{\"a\":1}".into()),
                timeout_ms: 5000,
                ..HttpRequest::default()
            },
        )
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

    #[test]
    fn sends_multipart_text_and_file_parts() {
        let path = std::env::temp_dir().join(format!("mars-upload-{}.txt", std::process::id()));
        std::fs::write(&path, "file body").unwrap();
        let (url, server) = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
        send(
            &client(),
            HttpRequest {
                method: "POST".into(),
                url,
                parts: vec![Part::Text("name".into(), "Ada".into()), Part::File("avatar".into(), path.display().to_string())],
                timeout_ms: 5000,
                ..HttpRequest::default()
            },
        )
        .unwrap();
        std::fs::remove_file(&path).unwrap();
        let received = server.join().unwrap();
        assert!(received.contains("multipart/form-data; boundary="));
        assert!(received.contains("name=\"name\"\r\n\r\nAda"));
        assert!(received.contains("name=\"avatar\"; filename="));
        assert!(received.contains("file body"));
    }

    #[test]
    fn reports_a_connection_failure_as_an_error() {
        let result = send(
            &client(),
            HttpRequest { method: "GET".into(), url: "http://127.0.0.1:1/".into(), timeout_ms: 2000, ..HttpRequest::default() },
        );
        assert!(result.is_err());
    }
}
