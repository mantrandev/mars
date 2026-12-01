use crate::backend::model::{Body, BodyMode, CollectionTree, EnvironmentInput, ImportPayload, KeyValue, RequestData, TreeNode, text};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecParam {
    pub name: String,
    pub location: String,
    pub required: bool,
    pub kind: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecResponse {
    pub status: String,
    pub description: String,
    pub example: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub method: String,
    pub path: String,
    pub summary: String,
    pub description: String,
    pub tag: String,
    pub params: Vec<SpecParam>,
    pub body_example: Option<String>,
    pub responses: Vec<SpecResponse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiSpec {
    pub title: String,
    pub version: String,
    pub description: String,
    pub servers: Vec<String>,
    pub endpoints: Vec<Endpoint>,
}

const METHODS: [&str; 8] = ["get", "post", "put", "patch", "delete", "head", "options", "trace"];

fn resolve<'a>(root: &'a Value, value: &'a Value, depth: usize) -> &'a Value {
    if depth > 16 {
        return value;
    }
    match value.get("$ref").and_then(Value::as_str) {
        Some(reference) => {
            let pointer = reference.trim_start_matches('#');
            root.pointer(pointer).map(|found| resolve(root, found, depth + 1)).unwrap_or(value)
        }
        None => value,
    }
}

fn example_for(root: &Value, schema: &Value, depth: usize) -> Value {
    let schema = resolve(root, schema, 0);
    if let Some(example) = schema.get("example") {
        return example.clone();
    }
    if depth > 6 {
        return Value::Null;
    }
    if let Some(first) = schema.get("allOf").and_then(Value::as_array) {
        let mut merged = serde_json::Map::new();
        for part in first {
            if let Value::Object(object) = example_for(root, part, depth + 1) {
                merged.extend(object);
            }
        }
        return Value::Object(merged);
    }
    if let Some(choice) = schema.get("oneOf").or_else(|| schema.get("anyOf")).and_then(Value::as_array).and_then(|options| options.first()) {
        return example_for(root, choice, depth + 1);
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array).and_then(|values| values.first()) {
        return values.clone();
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") | None if schema.get("properties").is_some() => {
            let mut object = serde_json::Map::new();
            if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
                for (name, property) in properties {
                    object.insert(name.clone(), example_for(root, property, depth + 1));
                }
            }
            Value::Object(object)
        }
        Some("array") => json!([example_for(root, schema.get("items").unwrap_or(&Value::Null), depth + 1)]),
        Some("integer") | Some("number") => json!(0),
        Some("boolean") => json!(false),
        Some("string") => match schema.get("format").and_then(Value::as_str) {
            Some("date-time") => json!("2026-01-01T00:00:00Z"),
            Some("date") => json!("2026-01-01"),
            Some("uuid") => json!("00000000-0000-0000-0000-000000000000"),
            Some("email") => json!("user@example.com"),
            _ => json!("string"),
        },
        Some("object") => json!({}),
        _ => Value::Null,
    }
}

fn json_example(root: &Value, content: Option<&Value>) -> Option<String> {
    let content = content?.as_object()?;
    let (_, media) = content.iter().find(|(kind, _)| kind.contains("json")).or_else(|| content.iter().next())?;
    let value = media
        .get("example")
        .cloned()
        .or_else(|| media.get("examples").and_then(Value::as_object).and_then(|examples| examples.values().next()).and_then(|example| resolve(root, example, 0).get("value").cloned()))
        .or_else(|| media.get("schema").map(|schema| example_for(root, schema, 0)))?;
    serde_json::to_string_pretty(&value).ok()
}

fn schema_kind(root: &Value, schema: Option<&Value>) -> String {
    let Some(schema) = schema else {
        return String::new();
    };
    let schema = resolve(root, schema, 0);
    match schema.get("type").and_then(Value::as_str) {
        Some("array") => format!("{}[]", schema_kind(root, schema.get("items"))),
        Some(kind) => kind.to_string(),
        None => schema.get("$ref").and_then(Value::as_str).and_then(|reference| reference.rsplit('/').next()).unwrap_or("object").to_string(),
    }
}

pub fn parse_spec(content: &str) -> Result<ApiSpec, String> {
    let root: Value = if content.trim_start().starts_with('{') {
        serde_json::from_str(content).map_err(|error| error.to_string())?
    } else {
        serde_yaml::from_str(content).map_err(|error| error.to_string())?
    };
    let version = root.get("openapi").or_else(|| root.get("swagger")).map(|value| text(Some(value))).unwrap_or_default();
    if version.is_empty() {
        return Err("Not an OpenAPI file: no \"openapi\" field".into());
    }
    let mut servers: Vec<String> = root
        .get("servers")
        .and_then(Value::as_array)
        .map(|servers| servers.iter().filter_map(|server| server.get("url").and_then(Value::as_str).map(str::to_string)).collect())
        .unwrap_or_default();
    if servers.is_empty()
        && let Some(host) = root.get("host").and_then(Value::as_str)
    {
        let scheme = root.pointer("/schemes/0").and_then(Value::as_str).unwrap_or("https");
        servers.push(format!("{scheme}://{host}{}", root.get("basePath").and_then(Value::as_str).unwrap_or("")));
    }
    let mut endpoints = Vec::new();
    if let Some(paths) = root.get("paths").and_then(Value::as_object) {
        for (path, item) in paths {
            let item = resolve(&root, item, 0);
            let shared: Vec<Value> = item.get("parameters").and_then(Value::as_array).cloned().unwrap_or_default();
            for method in METHODS {
                let Some(operation) = item.get(method) else {
                    continue;
                };
                let mut params: Vec<SpecParam> = Vec::new();
                for raw in shared.iter().chain(operation.get("parameters").and_then(Value::as_array).into_iter().flatten()) {
                    let parameter = resolve(&root, raw, 0);
                    let name = text(parameter.get("name"));
                    let location = text(parameter.get("in"));
                    if location == "body" {
                        continue;
                    }
                    params.retain(|existing| !(existing.name == name && existing.location == location));
                    params.push(SpecParam {
                        name,
                        required: parameter.get("required").and_then(Value::as_bool).unwrap_or(location == "path"),
                        kind: schema_kind(&root, parameter.get("schema").or(Some(parameter))),
                        description: text(parameter.get("description")),
                        location,
                    });
                }
                let body_example = operation
                    .get("requestBody")
                    .map(|body| resolve(&root, body, 0))
                    .and_then(|body| json_example(&root, body.get("content")))
                    .or_else(|| {
                        operation
                            .get("parameters")
                            .and_then(Value::as_array)
                            .and_then(|list| list.iter().map(|raw| resolve(&root, raw, 0)).find(|parameter| parameter.get("in").and_then(Value::as_str) == Some("body")))
                            .and_then(|parameter| parameter.get("schema"))
                            .and_then(|schema| serde_json::to_string_pretty(&example_for(&root, schema, 0)).ok())
                    });
                let mut responses: Vec<SpecResponse> = operation
                    .get("responses")
                    .and_then(Value::as_object)
                    .map(|responses| {
                        responses
                            .iter()
                            .map(|(status, response)| {
                                let response = resolve(&root, response, 0);
                                SpecResponse { status: status.clone(), description: text(response.get("description")), example: json_example(&root, response.get("content")) }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                responses.sort_by(|left, right| left.status.cmp(&right.status));
                endpoints.push(Endpoint {
                    method: method.to_uppercase(),
                    path: path.clone(),
                    summary: text(operation.get("summary")),
                    description: text(operation.get("description")),
                    tag: operation.pointer("/tags/0").and_then(Value::as_str).unwrap_or("default").to_string(),
                    params,
                    body_example,
                    responses,
                });
            }
        }
    }
    Ok(ApiSpec {
        title: text(root.pointer("/info/title")),
        version: text(root.pointer("/info/version")),
        description: text(root.pointer("/info/description")),
        servers,
        endpoints,
    })
}

impl ApiSpec {
    pub fn tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = Vec::new();
        for endpoint in &self.endpoints {
            if !tags.contains(&endpoint.tag) {
                tags.push(endpoint.tag.clone());
            }
        }
        tags
    }

    pub fn to_payload(&self) -> ImportPayload {
        let items = self
            .tags()
            .into_iter()
            .map(|tag| {
                let requests = self
                    .endpoints
                    .iter()
                    .filter(|endpoint| endpoint.tag == tag)
                    .map(|endpoint| TreeNode::request(endpoint.display_name(), endpoint.to_request()))
                    .collect();
                TreeNode::folder(tag, requests)
            })
            .collect();
        let name = if self.title.is_empty() { "API".to_string() } else { self.title.clone() };
        let environments = match self.servers.first() {
            Some(server) => vec![EnvironmentInput { name: format!("{name} server"), variables: vec![KeyValue::on("baseUrl", server.trim_end_matches('/'))] }],
            None => Vec::new(),
        };
        ImportPayload { collections: vec![CollectionTree { name, items, environments }], environments: Vec::new() }
    }
}

impl Endpoint {
    pub fn display_name(&self) -> String {
        if self.summary.is_empty() { format!("{} {}", self.method, self.path) } else { self.summary.clone() }
    }

    pub fn to_request(&self) -> RequestData {
        let mut path = String::new();
        let mut rest = self.path.as_str();
        while let Some(start) = rest.find('{') {
            path.push_str(&rest[..start]);
            match rest[start..].find('}') {
                Some(end) => {
                    path.push_str(&format!("{{{{{}}}}}", &rest[start + 1..start + end]));
                    rest = &rest[start + end + 1..];
                }
                None => {
                    path.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        path.push_str(rest);
        let body = match &self.body_example {
            Some(example) => Body { mode: BodyMode::Json, text: example.clone(), form: vec![], multipart: vec![] },
            None => Body::default(),
        };
        RequestData {
            method: self.method.clone(),
            url: format!("{{{{baseUrl}}}}{path}"),
            params: self.params.iter().filter(|param| param.location == "query").map(|param| KeyValue::new(param.name.clone(), "", param.required)).collect(),
            headers: self.params.iter().filter(|param| param.location == "header").map(|param| KeyValue::new(param.name.clone(), "", param.required)).collect(),
            body,
            ..RequestData::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = r##"
openapi: 3.0.3
info:
  title: Pet Store
  version: 1.2.0
servers:
  - url: https://pets.test/v1/
paths:
  /pets/{petId}:
    parameters:
      - name: petId
        in: path
        schema: { type: integer }
    get:
      summary: Get a pet
      tags: [pets]
      parameters:
        - name: fields
          in: query
          schema: { type: string }
      responses:
        "200":
          description: A pet
          content:
            application/json:
              schema: { $ref: "#/components/schemas/Pet" }
        "404":
          description: Not found
  /pets:
    post:
      tags: [pets]
      requestBody:
        content:
          application/json:
            schema: { $ref: "#/components/schemas/Pet" }
      responses:
        "201": { description: Created }
  /health:
    get:
      responses:
        "200": { description: OK }
components:
  schemas:
    Pet:
      type: object
      properties:
        id: { type: integer }
        name: { type: string, example: Rex }
        tags: { type: array, items: { type: string } }
"##;

    #[test]
    fn reads_endpoints_params_and_examples() {
        let spec = parse_spec(SPEC).unwrap();
        assert_eq!((spec.title.as_str(), spec.version.as_str(), spec.servers[0].as_str()), ("Pet Store", "1.2.0", "https://pets.test/v1/"));
        assert_eq!(spec.endpoints.len(), 3);
        assert_eq!(spec.tags(), ["pets", "default"]);
        let get = spec.endpoints.iter().find(|endpoint| endpoint.method == "GET" && endpoint.path == "/pets/{petId}").unwrap();
        assert_eq!(get.params.iter().map(|param| (param.name.as_str(), param.location.as_str(), param.required)).collect::<Vec<_>>(), [("petId", "path", true), ("fields", "query", false)]);
        assert_eq!(get.responses.iter().map(|response| response.status.as_str()).collect::<Vec<_>>(), ["200", "404"]);
        let example: Value = serde_json::from_str(get.responses[0].example.as_ref().unwrap()).unwrap();
        assert_eq!(example, json!({ "id": 0, "name": "Rex", "tags": ["string"] }));
    }

    #[test]
    fn builds_a_collection_grouped_by_tag() {
        let payload = parse_spec(SPEC).unwrap().to_payload();
        let collection = &payload.collections[0];
        assert_eq!(collection.name, "Pet Store");
        assert_eq!(collection.items.iter().map(|folder| folder.name.as_str()).collect::<Vec<_>>(), ["pets", "default"]);
        let get = collection.items[0].items[0].request.as_ref().unwrap();
        assert_eq!((get.method.as_str(), get.url.as_str()), ("GET", "{{baseUrl}}/pets/{{petId}}"));
        assert_eq!(get.params, vec![KeyValue::new("fields", "", false)]);
        let post = collection.items[0].items[1].request.as_ref().unwrap();
        assert_eq!(post.body.mode, BodyMode::Json);
        assert_eq!(payload.collections[0].environments[0].variables, vec![KeyValue::on("baseUrl", "https://pets.test/v1")]);
    }

    #[test]
    fn rejects_files_that_are_not_openapi() {
        assert!(parse_spec("name: hello").is_err());
    }
}
