use super::curl::tokenize;
use super::*;
use crate::backend::model::{Auth, AuthMode, Body, BodyMode, EnvironmentInput, ItemKind, KeyValue, RequestData, TextFile};
use serde_json::json;

fn kv(name: &str, value: &str) -> KeyValue {
    KeyValue::on(name, value)
}

fn off(name: &str, value: &str) -> KeyValue {
    KeyValue::new(name, value, false)
}

fn file(path: &str, content: &str) -> TextFile {
    TextFile { path: path.into(), content: content.into() }
}

#[test]
fn mars_round_trips_an_export() {
    let payload = parse_json_file(
        &json!({
            "mars": 1,
            "collections": [{ "name": "A", "items": [{ "kind": "folder", "name": "F", "items": [{ "kind": "request", "name": "R", "request": { "method": "put", "url": "x" } }] }], "environments": [{ "name": "Staging", "variables": [{ "name": "host", "value": "s" }] }] }],
            "environments": [{ "name": "Local", "variables": [{ "name": "host", "value": "h" }] }]
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(parse_json_file(&stringify_mars(&payload.collections, &payload.environments)).unwrap(), payload);
    assert_eq!(payload.collections[0].items[0].items[0].request.as_ref().unwrap().method, "PUT");
    assert_eq!(payload.environments[0].variables, vec![kv("host", "h")]);
    assert_eq!(payload.collections[0].environments, vec![EnvironmentInput { name: "Staging".into(), variables: vec![kv("host", "s")] }]);
}

#[test]
fn mars_rejects_unknown_json() {
    assert_eq!(parse_json_file("{\"hello\":1}").unwrap_err(), "Not a Mars export file");
    assert_eq!(parse_json_file("nope").unwrap_err(), "File is not valid JSON");
}

#[test]
fn postman_maps_folders_requests_auth_bodies_and_variables() {
    let collection = json!({
        "info": { "name": "Shop", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
        "variable": [{ "key": "host", "value": "https://shop.test" }],
        "item": [
            {
                "name": "Orders",
                "item": [{
                    "name": "Create order",
                    "request": {
                        "method": "POST",
                        "header": [{ "key": "X-A", "value": "1" }, { "key": "X-B", "value": "2", "disabled": true }],
                        "url": { "raw": "{{host}}/orders?dry=true", "query": [{ "key": "dry", "value": "true" }] },
                        "body": { "mode": "raw", "raw": "{\"id\":1}", "options": { "raw": { "language": "json" } } },
                        "auth": { "type": "bearer", "bearer": [{ "key": "token", "value": "tok" }] }
                    }
                }]
            },
            { "name": "Ping", "request": "https://shop.test/ping?x=1" },
            {
                "name": "Login",
                "request": {
                    "method": "POST",
                    "url": "https://shop.test/login",
                    "body": { "mode": "urlencoded", "urlencoded": [{ "key": "user", "value": "a" }] },
                    "auth": { "type": "basic", "basic": [{ "key": "username", "value": "u" }, { "key": "password", "value": "p" }] }
                }
            }
        ]
    });
    let payload = parse_json_file(&collection.to_string()).unwrap();
    let items = &payload.collections[0].items;
    let create = items[0].items[0].request.as_ref().unwrap();
    let ping = items[1].request.as_ref().unwrap();
    let login = items[2].request.as_ref().unwrap();

    assert_eq!(payload.collections[0].name, "Shop");
    assert_eq!(payload.collections[0].environments, vec![EnvironmentInput { name: "Shop variables".into(), variables: vec![kv("host", "https://shop.test")] }]);
    assert_eq!(create.url, "{{host}}/orders");
    assert_eq!(create.params, vec![kv("dry", "true")]);
    assert_eq!(create.headers, vec![kv("X-A", "1"), off("X-B", "2")]);
    assert_eq!(create.body, Body { mode: BodyMode::Json, text: "{\"id\":1}".into(), form: vec![], multipart: vec![] });
    assert_eq!((create.auth.mode, create.auth.token.as_str()), (AuthMode::Bearer, "tok"));
    assert_eq!((ping.method.as_str(), ping.url.as_str(), ping.params.clone()), ("GET", "https://shop.test/ping", vec![kv("x", "1")]));
    assert_eq!(login.body, Body { mode: BodyMode::Form, text: String::new(), form: vec![kv("user", "a")], multipart: vec![] });
    assert_eq!((login.auth.mode, login.auth.username.as_str(), login.auth.password.as_str()), (AuthMode::Basic, "u", "p"));
}

#[test]
fn curl_tokenizes_quotes_and_line_continuations() {
    assert_eq!(tokenize("curl -H 'A: b c' \\\n  \"x \\\"y\\\"\" plain\\ text ''"), ["curl", "-H", "A: b c", "x \"y\"", "plain text", ""]);
}

#[test]
fn curl_parses_a_json_post() {
    let node = parse_curl(
        "curl -X POST 'https://a.test/users?debug=1' \\\n -H 'Content-Type: application/json' -H \"X-Id: 7\" --data-raw '{\"name\":\"a\"}' --compressed -u me:se:cret",
    )
    .unwrap();
    assert_eq!(node.name, "POST /users");
    assert_eq!(
        node.request.unwrap(),
        RequestData {
            method: "POST".into(),
            url: "https://a.test/users".into(),
            params: vec![kv("debug", "1")],
            headers: vec![kv("Content-Type", "application/json"), kv("X-Id", "7")],
            body: Body { mode: BodyMode::Json, text: "{\"name\":\"a\"}".into(), form: vec![], multipart: vec![] },
            auth: Auth { mode: AuthMode::Basic, token: String::new(), username: "me".into(), password: "se:cret".into(), ..Auth::default() },
            ..RequestData::default()
        }
    );
}

#[test]
fn curl_defaults_to_post_with_a_form_body_when_data_has_no_content_type() {
    let request = parse_curl("curl https://a.test/login -d user=a -d pass=b%20c").unwrap().request.unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.body, Body { mode: BodyMode::Form, text: String::new(), form: vec![kv("user", "a"), kv("pass", "b c")], multipart: vec![] });
}

#[test]
fn curl_moves_data_into_the_query_with_get_and_skips_flags_that_take_a_value() {
    let request = parse_curl("curl -G -o out.txt https://a.test/search -d q=mars").unwrap().request.unwrap();
    assert_eq!((request.method.as_str(), request.url.as_str()), ("GET", "https://a.test/search"));
    assert_eq!(request.params, vec![kv("q", "mars")]);
    assert_eq!(request.body.mode, BodyMode::None);
}

#[test]
fn curl_rejects_text_that_is_not_a_curl_command() {
    assert_eq!(parse_curl("wget https://a.test").unwrap_err(), "Command must start with \"curl\"");
    assert_eq!(parse_curl("curl -X GET").unwrap_err(), "No URL found in the curl command");
}

#[test]
fn bruno_builds_the_tree_from_bru_files() {
    let bru_request = [
        "meta {", "  name: echo json", "  type: http", "  seq: 2", "}", "", "post {", "  url: {{host}}/api/echo/json?trace=1", "  body: json",
        "  auth: bearer", "}", "", "params:query {", "  trace: 1", "  ~debug: true", "}", "", "headers {", "  foo: bar", "  ~x-off: a:b", "}", "",
        "auth:bearer {", "  token: {{token}}", "}", "", "body:json {", "  {", "    \"hello\": {", "      \"to\": \"bruno\"", "    }", "  }", "}", "",
        "tests {", "  test(\"x\", function() {", "  });", "}", "",
    ]
    .join("\r\n");
    let files = vec![
        file("bruno.json", "{\"version\":\"1\",\"name\":\"testbench\",\"type\":\"collection\"}"),
        file("collection.bru", "headers {\n  a: b\n}\n"),
        file("echo/echo json.bru", &bru_request),
        file("echo/folder.bru", "meta {\n  name: Echo Folder\n  seq: 1\n}\n"),
        file("echo/first.bru", "meta {\n  name: first\n  seq: 1\n}\n\nget {\n  url: https://a.test/first\n  body: none\n  auth: none\n}\n"),
        file(
            "echo/form.bru",
            "meta {\n  name: form\n  seq: 3\n}\n\npost {\n  url: https://a.test/form\n  body: formUrlEncoded\n  auth: basic\n}\n\nauth:basic {\n  username: u\n  password: p\n}\n\nbody:form-urlencoded {\n  k: v\n}\n",
        ),
        file("echo/script.bru", "meta {\n  name: script only\n}\n"),
        file("environments/Local.bru", "vars {\n  host: http://localhost:8081\n  ~off: 1\n}\nvars:secret [\n  apiKey\n]\n"),
        file("package.json", "{}"),
    ];
    let payload = parse_bruno(&files, "collection-dir").unwrap();
    let collection = &payload.collections[0];
    let folder = &collection.items[0];

    assert_eq!(collection.name, "testbench");
    assert_eq!(collection.items.len(), 1);
    assert_eq!((folder.kind, folder.name.as_str()), (ItemKind::Folder, "Echo Folder"));
    assert_eq!(folder.items.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["first", "echo json", "form"]);
    assert_eq!(
        folder.items[1].request.clone().unwrap(),
        RequestData {
            method: "POST".into(),
            url: "{{host}}/api/echo/json".into(),
            params: vec![kv("trace", "1"), off("debug", "true")],
            headers: vec![kv("foo", "bar"), off("x-off", "a:b")],
            body: Body { mode: BodyMode::Json, text: "{\n  \"hello\": {\n    \"to\": \"bruno\"\n  }\n}".into(), form: vec![], multipart: vec![] },
            auth: Auth { mode: AuthMode::Bearer, token: "{{token}}".into(), username: String::new(), password: String::new(), ..Auth::default() },
            scripts: crate::backend::model::Scripts { tests: "test(\"x\", function() {\n});".into(), ..Default::default() },
            ..RequestData::default()
        }
    );
    let form = folder.items[2].request.as_ref().unwrap();
    assert_eq!(form.body.form, vec![kv("k", "v")]);
    assert_eq!((form.auth.mode, form.auth.username.as_str(), form.auth.password.as_str()), (AuthMode::Basic, "u", "p"));
    assert_eq!(
        payload.collections[0].environments,
        vec![EnvironmentInput { name: "Local".into(), variables: vec![kv("host", "http://localhost:8081"), off("off", "1")] }]
    );
}

#[test]
fn bruno_builds_the_tree_from_opencollection_yml_files() {
    let body_yml = [
        "info:", "  name: body", "  type: http", "  seq: 5", "", "http:", "  method: POST", "  url: \"{{base}}/api?x=1\"", "  headers:",
        "    - name: Content-Type", "      value: application/json", "    - name: X-Off", "      value: off", "      disabled: true", "  body:",
        "    type: json", "    data: |-", "      {\"hello\":\"world\"}", "  auth:", "    type: basic", "    username: bruno", "    password: della", "",
    ]
    .join("\n");
    let files = vec![
        file("opencollection.yml", "opencollection: '1.0.0'\n\ninfo:\n  name: yml-bench\n"),
        file("admin/folder.yml", "info:\n  name: Admin\n  type: folder\n  seq: 1\n"),
        file("admin/body.yml", &body_yml),
        file("inherit.yml", "info:\n  name: inherit\n  type: http\n\nhttp:\n  method: GET\n  url: localhost:4000/posts\n  auth: inherit\n"),
        file("environments/Local.yml", "name: Local\n\nvariables:\n  - name: localhost\n    value: http://localhost:8081\n"),
    ];
    let payload = parse_bruno(&files, "dir").unwrap();
    let inherit = payload.collections[0].items[0].request.as_ref().unwrap();
    let admin = &payload.collections[0].items[1];

    assert_eq!(payload.collections[0].name, "yml-bench");
    assert_eq!((inherit.method.as_str(), inherit.url.as_str(), inherit.auth.mode), ("GET", "localhost:4000/posts", AuthMode::None));
    assert_eq!(admin.name, "Admin");
    assert_eq!(
        admin.items[0].request.clone().unwrap(),
        RequestData {
            method: "POST".into(),
            url: "{{base}}/api".into(),
            params: vec![kv("x", "1")],
            headers: vec![kv("Content-Type", "application/json"), off("X-Off", "off")],
            body: Body { mode: BodyMode::Json, text: "{\"hello\":\"world\"}".into(), form: vec![], multipart: vec![] },
            auth: Auth { mode: AuthMode::Basic, token: String::new(), username: "bruno".into(), password: "della".into(), ..Auth::default() },
            ..RequestData::default()
        }
    );
    assert_eq!(payload.collections[0].environments, vec![EnvironmentInput { name: "Local".into(), variables: vec![kv("localhost", "http://localhost:8081")] }]);
}

#[test]
fn bruno_rejects_a_folder_that_is_not_a_bruno_collection() {
    assert_eq!(parse_bruno(&[file("a.bru", "")], "dir").unwrap_err(), "No bruno.json or opencollection.yml found in this folder");
}

#[test]
fn bruno_single_file_export_keeps_folders_order_and_environments() {
    let yaml = [
        "opencollection: 1.0.0",
        "info:",
        "  name: Shop",
        "config:",
        "  environments:",
        "    - name: Local",
        "      variables:",
        "        - name: host",
        "          value: http://localhost:3000",
        "        - name: token",
        "          secret: true",
        "items:",
        "  - info:",
        "      name: Orders",
        "      type: folder",
        "      seq: 2",
        "    items:",
        "      - info:",
        "          name: Create order",
        "          type: http",
        "          seq: 1",
        "        http:",
        "          method: POST",
        "          url: \"{{host}}/orders\"",
        "          body:",
        "            type: json",
        "            data: '{\"id\":1}'",
        "          auth:",
        "            type: bearer",
        "            token: \"{{token}}\"",
        "  - info:",
        "      name: Ping",
        "      type: http",
        "      seq: 1",
        "    http:",
        "      method: GET",
        "      url: \"{{host}}/ping?x=1\"",
        "  - info:",
        "      name: Socket",
        "      type: websocket",
        "    websocket:",
        "      url: ws://x",
    ]
    .join("\n");
    let payload = super::parse_file(std::path::Path::new("Shop.yml"), yaml.as_bytes()).unwrap();
    let items = &payload.collections[0].items;

    assert_eq!(payload.collections[0].name, "Shop");
    assert_eq!(items.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["Ping", "Orders"]);
    assert_eq!(items[0].request.as_ref().unwrap().params, vec![kv("x", "1")]);
    let create = items[1].items[0].request.as_ref().unwrap();
    assert_eq!((create.method.as_str(), create.body.mode, create.auth.mode), ("POST", BodyMode::Json, AuthMode::Bearer));
    assert_eq!(
        payload.collections[0].environments,
        vec![EnvironmentInput { name: "Local".into(), variables: vec![kv("host", "http://localhost:3000"), kv("token", "")] }]
    );
}
