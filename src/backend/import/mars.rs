use crate::backend::model::{CollectionTree, EnvironmentInput, ImportPayload, ItemKind, KeyValue, RequestData, TreeNode, text};
use serde_json::{Value, json};

pub const MARS_FORMAT_VERSION: i64 = 1;

fn name_or(value: Option<&Value>, fallback: &str) -> String {
    let name = text(value);
    if name.is_empty() { fallback.into() } else { name }
}

fn nodes(list: Option<&Value>) -> Vec<TreeNode> {
    list.and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|node| node.is_object())
                .map(|node| {
                    if node.get("kind").and_then(Value::as_str) == Some("folder") {
                        TreeNode::folder(name_or(node.get("name"), "Folder"), nodes(node.get("items")))
                    } else {
                        TreeNode::request(name_or(node.get("name"), "Request"), RequestData::normalize(node.get("request").unwrap_or(&Value::Null)))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_mars(file: &Value) -> Result<ImportPayload, String> {
    if file.get("mars").and_then(Value::as_i64) != Some(MARS_FORMAT_VERSION) {
        return Err("Not a Mars export file".into());
    }
    let array = |value: &Value, key: &str| value.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(ImportPayload {
        collections: array(file, "collections")
            .iter()
            .map(|collection| CollectionTree {
                name: name_or(collection.get("name"), "Collection"),
                items: nodes(collection.get("items")),
                environments: array(collection, "environments").iter().map(environment_input).collect(),
            })
            .collect(),
        environments: array(file, "environments").iter().map(environment_input).collect(),
    })
}

fn environment_input(environment: &Value) -> EnvironmentInput {
    EnvironmentInput {
        name: name_or(environment.get("name"), "Environment"),
        variables: environment
            .get("variables")
            .and_then(Value::as_array)
            .map(|variables| {
                variables
                    .iter()
                    .map(|variable| KeyValue::new(text(variable.get("name")), text(variable.get("value")), variable.get("enabled") != Some(&Value::Bool(false))))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn environments_json(environments: &[EnvironmentInput]) -> Vec<Value> {
    environments.iter().map(|environment| json!({ "name": environment.name, "variables": environment.variables })).collect()
}

fn node_json(node: &TreeNode) -> Value {
    json!({
        "kind": node.kind.key(),
        "name": node.name,
        "request": match node.kind {
            ItemKind::Folder => Value::Null,
            ItemKind::Request => node.request.as_ref().map(RequestData::to_value).unwrap_or(Value::Null),
        },
        "items": node.items.iter().map(node_json).collect::<Vec<_>>(),
    })
}

pub fn stringify_mars(collections: &[CollectionTree], environments: &[EnvironmentInput]) -> String {
    let file = json!({
        "mars": MARS_FORMAT_VERSION,
        "collections": collections
            .iter()
            .map(|collection| {
                json!({
                    "name": collection.name,
                    "items": collection.items.iter().map(node_json).collect::<Vec<_>>(),
                    "environments": environments_json(&collection.environments),
                })
            })
            .collect::<Vec<_>>(),
        "environments": environments_json(environments),
    });
    serde_json::to_string_pretty(&file).unwrap_or_default()
}
