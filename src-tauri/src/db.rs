use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;
use tauri::State;

pub struct Db(pub Mutex<Connection>);

type CommandResult<T> = Result<T, String>;

fn fail<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

const SCHEMA: &str = "
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS workspaces (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS collections (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS items (
    id INTEGER PRIMARY KEY,
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    parent_id INTEGER REFERENCES items(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('folder', 'request')),
    name TEXT NOT NULL,
    seq INTEGER NOT NULL DEFAULT 0,
    data TEXT NOT NULL DEFAULT 'null'
);
CREATE INDEX IF NOT EXISTS items_by_collection ON items(collection_id);
CREATE TABLE IF NOT EXISTS environments (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    variables TEXT NOT NULL DEFAULT '[]'
);
";

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    init(&conn)?;
    Ok(conn)
}

fn init(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(SCHEMA)?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM workspaces", [], |row| row.get(0))?;
    if count == 0 {
        conn.execute("INSERT INTO workspaces (name) VALUES ('My Workspace')", [])?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Named {
    id: i64,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    id: i64,
    collection_id: i64,
    parent_id: Option<i64>,
    kind: String,
    name: String,
    data: Value,
}

#[derive(Serialize)]
pub struct Environment {
    id: i64,
    name: String,
    variables: Value,
}

#[derive(Serialize, Deserialize)]
pub struct Node {
    kind: String,
    name: String,
    #[serde(default)]
    request: Value,
    #[serde(default)]
    items: Vec<Node>,
}

#[derive(Serialize, Deserialize)]
pub struct CollectionTree {
    name: String,
    #[serde(default)]
    items: Vec<Node>,
}

#[derive(Deserialize)]
pub struct EnvironmentInput {
    name: String,
    variables: Value,
}

fn parse_json(text: String) -> Value {
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn named_rows(conn: &Connection, sql: &str, id: Option<i64>) -> rusqlite::Result<Vec<Named>> {
    let mut statement = conn.prepare(sql)?;
    let map = |row: &rusqlite::Row| Ok(Named { id: row.get(0)?, name: row.get(1)? });
    match id {
        Some(id) => statement.query_map([id], map)?.collect(),
        None => statement.query_map([], map)?.collect(),
    }
}

fn items_in(conn: &Connection, sql: &str, id: i64) -> rusqlite::Result<Vec<Item>> {
    let mut statement = conn.prepare(sql)?;
    statement
        .query_map([id], |row| {
            Ok(Item {
                id: row.get(0)?,
                collection_id: row.get(1)?,
                parent_id: row.get(2)?,
                kind: row.get(3)?,
                name: row.get(4)?,
                data: parse_json(row.get(5)?),
            })
        })?
        .collect()
}

const ITEM_COLUMNS: &str = "items.id, items.collection_id, items.parent_id, items.kind, items.name, items.data";

fn insert_nodes(conn: &Connection, collection_id: i64, parent_id: Option<i64>, nodes: &[Node]) -> rusqlite::Result<()> {
    for (seq, node) in nodes.iter().enumerate() {
        let kind = if node.kind == "folder" { "folder" } else { "request" };
        conn.execute(
            "INSERT INTO items (collection_id, parent_id, kind, name, seq, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![collection_id, parent_id, kind, node.name, seq as i64, node.request.to_string()],
        )?;
        if kind == "folder" {
            insert_nodes(conn, collection_id, Some(conn.last_insert_rowid()), &node.items)?;
        }
    }
    Ok(())
}

fn import_into(
    conn: &mut Connection,
    workspace_id: i64,
    collections: &[CollectionTree],
    environments: &[EnvironmentInput],
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    for collection in collections {
        tx.execute(
            "INSERT INTO collections (workspace_id, name) VALUES (?1, ?2)",
            params![workspace_id, collection.name],
        )?;
        insert_nodes(&tx, tx.last_insert_rowid(), None, &collection.items)?;
    }
    for environment in environments {
        tx.execute(
            "INSERT INTO environments (workspace_id, name, variables) VALUES (?1, ?2, ?3)",
            params![workspace_id, environment.name, environment.variables.to_string()],
        )?;
    }
    tx.commit()
}

fn build_nodes(parent_id: Option<i64>, items: &[Item]) -> Vec<Node> {
    items
        .iter()
        .filter(|item| item.parent_id == parent_id)
        .map(|item| Node {
            kind: item.kind.clone(),
            name: item.name.clone(),
            request: item.data.clone(),
            items: build_nodes(Some(item.id), items),
        })
        .collect()
}

fn export_from(conn: &Connection, workspace_id: i64, collection_id: Option<i64>) -> rusqlite::Result<Vec<CollectionTree>> {
    let collections = named_rows(
        conn,
        "SELECT id, name FROM collections WHERE workspace_id = ?1 ORDER BY id",
        Some(workspace_id),
    )?;
    collections
        .into_iter()
        .filter(|collection| collection_id.is_none_or(|id| id == collection.id))
        .map(|collection| {
            let items = items_in(
                conn,
                &format!("SELECT {ITEM_COLUMNS} FROM items WHERE collection_id = ?1 ORDER BY seq, id"),
                collection.id,
            )?;
            Ok(CollectionTree { name: collection.name, items: build_nodes(None, &items) })
        })
        .collect()
}

fn table_for(entity: &str) -> CommandResult<&'static str> {
    match entity {
        "workspace" => Ok("workspaces"),
        "collection" => Ok("collections"),
        "item" => Ok("items"),
        "environment" => Ok("environments"),
        _ => Err(format!("Unknown entity: {entity}")),
    }
}

#[tauri::command]
pub fn list_workspaces(db: State<Db>) -> CommandResult<Vec<Named>> {
    let conn = db.0.lock().map_err(fail)?;
    named_rows(&conn, "SELECT id, name FROM workspaces ORDER BY id", None).map_err(fail)
}

#[tauri::command]
pub fn create_workspace(db: State<Db>, name: String) -> CommandResult<Named> {
    let conn = db.0.lock().map_err(fail)?;
    conn.execute("INSERT INTO workspaces (name) VALUES (?1)", [&name]).map_err(fail)?;
    Ok(Named { id: conn.last_insert_rowid(), name })
}

#[tauri::command]
pub fn list_collections(db: State<Db>, workspace_id: i64) -> CommandResult<Vec<Named>> {
    let conn = db.0.lock().map_err(fail)?;
    named_rows(&conn, "SELECT id, name FROM collections WHERE workspace_id = ?1 ORDER BY id", Some(workspace_id))
        .map_err(fail)
}

#[tauri::command]
pub fn create_collection(db: State<Db>, workspace_id: i64, name: String) -> CommandResult<Named> {
    let conn = db.0.lock().map_err(fail)?;
    conn.execute("INSERT INTO collections (workspace_id, name) VALUES (?1, ?2)", params![workspace_id, name])
        .map_err(fail)?;
    Ok(Named { id: conn.last_insert_rowid(), name })
}

#[tauri::command]
pub fn list_items(db: State<Db>, workspace_id: i64) -> CommandResult<Vec<Item>> {
    let conn = db.0.lock().map_err(fail)?;
    items_in(
        &conn,
        &format!(
            "SELECT {ITEM_COLUMNS} FROM items JOIN collections ON collections.id = items.collection_id \
             WHERE collections.workspace_id = ?1 ORDER BY items.seq, items.id"
        ),
        workspace_id,
    )
    .map_err(fail)
}

#[tauri::command]
pub fn create_item(
    db: State<Db>,
    collection_id: i64,
    parent_id: Option<i64>,
    kind: String,
    name: String,
    data: Value,
) -> CommandResult<Item> {
    let conn = db.0.lock().map_err(fail)?;
    let seq: i64 = conn
        .query_row("SELECT COALESCE(MAX(seq), -1) + 1 FROM items WHERE collection_id = ?1", [collection_id], |row| {
            row.get(0)
        })
        .map_err(fail)?;
    conn.execute(
        "INSERT INTO items (collection_id, parent_id, kind, name, seq, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![collection_id, parent_id, kind, name, seq, data.to_string()],
    )
    .map_err(fail)?;
    Ok(Item { id: conn.last_insert_rowid(), collection_id, parent_id, kind, name, data })
}

#[tauri::command]
pub fn update_item(db: State<Db>, id: i64, data: Value) -> CommandResult<()> {
    let conn = db.0.lock().map_err(fail)?;
    conn.execute("UPDATE items SET data = ?2 WHERE id = ?1", params![id, data.to_string()]).map_err(fail)?;
    Ok(())
}

#[tauri::command]
pub fn rename_entity(db: State<Db>, entity: String, id: i64, name: String) -> CommandResult<()> {
    let table = table_for(&entity)?;
    let conn = db.0.lock().map_err(fail)?;
    conn.execute(&format!("UPDATE {table} SET name = ?2 WHERE id = ?1"), params![id, name]).map_err(fail)?;
    Ok(())
}

#[tauri::command]
pub fn delete_entity(db: State<Db>, entity: String, id: i64) -> CommandResult<()> {
    let table = table_for(&entity)?;
    let conn = db.0.lock().map_err(fail)?;
    if table == "workspaces" {
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM workspaces", [], |row| row.get(0)).map_err(fail)?;
        if count <= 1 {
            return Err("The last workspace cannot be deleted".into());
        }
    }
    conn.execute(&format!("DELETE FROM {table} WHERE id = ?1"), [id]).map_err(fail)?;
    Ok(())
}

#[tauri::command]
pub fn list_environments(db: State<Db>, workspace_id: i64) -> CommandResult<Vec<Environment>> {
    let conn = db.0.lock().map_err(fail)?;
    let mut statement = conn
        .prepare("SELECT id, name, variables FROM environments WHERE workspace_id = ?1 ORDER BY id")
        .map_err(fail)?;
    let rows = statement
        .query_map([workspace_id], |row| {
            Ok(Environment { id: row.get(0)?, name: row.get(1)?, variables: parse_json(row.get(2)?) })
        })
        .map_err(fail)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(fail)
}

#[tauri::command]
pub fn save_environment(
    db: State<Db>,
    id: Option<i64>,
    workspace_id: i64,
    name: String,
    variables: Value,
) -> CommandResult<Environment> {
    let conn = db.0.lock().map_err(fail)?;
    let existing = match id {
        Some(id) => conn
            .query_row("SELECT id FROM environments WHERE id = ?1", [id], |row| row.get::<_, i64>(0))
            .optional()
            .map_err(fail)?,
        None => None,
    };
    let id = match existing {
        Some(id) => {
            conn.execute(
                "UPDATE environments SET name = ?2, variables = ?3 WHERE id = ?1",
                params![id, name, variables.to_string()],
            )
            .map_err(fail)?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO environments (workspace_id, name, variables) VALUES (?1, ?2, ?3)",
                params![workspace_id, name, variables.to_string()],
            )
            .map_err(fail)?;
            conn.last_insert_rowid()
        }
    };
    Ok(Environment { id, name, variables })
}

#[tauri::command]
pub fn import_data(
    db: State<Db>,
    workspace_id: i64,
    collections: Vec<CollectionTree>,
    environments: Vec<EnvironmentInput>,
) -> CommandResult<()> {
    let mut conn = db.0.lock().map_err(fail)?;
    import_into(&mut conn, workspace_id, &collections, &environments).map_err(fail)
}

#[tauri::command]
pub fn export_collections(
    db: State<Db>,
    workspace_id: i64,
    collection_id: Option<i64>,
) -> CommandResult<Vec<CollectionTree>> {
    let conn = db.0.lock().map_err(fail)?;
    export_from(&conn, workspace_id, collection_id).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn memory() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init(&conn).unwrap();
        conn
    }

    fn sample() -> Vec<CollectionTree> {
        serde_json::from_value(json!([{
            "name": "Users API",
            "items": [
                { "kind": "request", "name": "List", "request": { "method": "GET", "url": "{{host}}/users" }, "items": [] },
                { "kind": "folder", "name": "Admin", "request": null, "items": [
                    { "kind": "request", "name": "Delete", "request": { "method": "DELETE", "url": "{{host}}/users/1" }, "items": [] }
                ] }
            ]
        }]))
        .unwrap()
    }

    #[test]
    fn creates_a_default_workspace_once() {
        let conn = memory();
        init(&conn).unwrap();
        assert_eq!(named_rows(&conn, "SELECT id, name FROM workspaces", None).unwrap().len(), 1);
    }

    #[test]
    fn import_then_export_round_trips_the_tree() {
        let mut conn = memory();
        let environments = vec![EnvironmentInput { name: "Local".into(), variables: json!([{ "name": "host", "value": "http://localhost" }]) }];
        import_into(&mut conn, 1, &sample(), &environments).unwrap();

        let exported = export_from(&conn, 1, None).unwrap();
        assert_eq!(serde_json::to_value(&exported).unwrap(), serde_json::to_value(sample()).unwrap());

        let stored: String = conn.query_row("SELECT variables FROM environments", [], |row| row.get(0)).unwrap();
        assert_eq!(parse_json(stored), environments[0].variables);
    }

    #[test]
    fn export_can_target_one_collection() {
        let mut conn = memory();
        import_into(&mut conn, 1, &sample(), &[]).unwrap();
        import_into(&mut conn, 1, &sample(), &[]).unwrap();

        assert_eq!(export_from(&conn, 1, None).unwrap().len(), 2);
        assert_eq!(export_from(&conn, 1, Some(2)).unwrap().len(), 1);
    }

    #[test]
    fn deleting_a_workspace_removes_everything_under_it() {
        let mut conn = memory();
        import_into(&mut conn, 1, &sample(), &[]).unwrap();
        conn.execute("DELETE FROM workspaces WHERE id = 1", []).unwrap();

        let items: i64 = conn.query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0)).unwrap();
        assert_eq!(items, 0);
    }
}
