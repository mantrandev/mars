use super::mock::MockConfig;
use super::model::{CollectionTree, Environment, EnvironmentInput, Item, ItemKind, KeyValue, Named, RequestData, TreeNode, key_values};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use std::path::Path;

pub type DbResult<T> = Result<T, String>;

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
    collection_id INTEGER REFERENCES collections(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    variables TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE IF NOT EXISTS mock_servers (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    config TEXT NOT NULL DEFAULT '{}'
);
CREATE TABLE IF NOT EXISTS api_specs (
    id INTEGER PRIMARY KEY,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    path TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

const ITEM_COLUMNS: &str = "items.id, items.collection_id, items.parent_id, items.kind, items.name, items.data";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entity {
    Workspace,
    Collection,
    Item,
    Environment,
    MockServer,
    ApiSpec,
}

impl Entity {
    fn table(self) -> &'static str {
        match self {
            Entity::Workspace => "workspaces",
            Entity::Collection => "collections",
            Entity::Item => "items",
            Entity::Environment => "environments",
            Entity::MockServer => "mock_servers",
            Entity::ApiSpec => "api_specs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MockServerRow {
    pub id: i64,
    pub name: String,
    pub config: MockConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecRow {
    pub id: i64,
    pub name: String,
    pub path: String,
}

pub struct Db {
    conn: Connection,
}

fn parse_json(text: String) -> Value {
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn variables_json(variables: &[KeyValue]) -> String {
    serde_json::to_string(variables).unwrap_or_else(|_| "[]".into())
}

fn request_json(request: Option<&RequestData>) -> String {
    request.map(|request| request.to_value().to_string()).unwrap_or_else(|| "null".into())
}

fn item_kind(kind: &str) -> ItemKind {
    if kind == "folder" { ItemKind::Folder } else { ItemKind::Request }
}

impl Db {
    pub fn open(path: &Path) -> DbResult<Self> {
        let conn = Connection::open(path).map_err(fail)?;
        conn.pragma_update(None, "journal_mode", "WAL").map_err(fail)?;
        Self::init(conn)
    }

    pub fn memory() -> DbResult<Self> {
        Self::init(Connection::open_in_memory().map_err(fail)?)
    }

    fn init(conn: Connection) -> DbResult<Self> {
        conn.execute_batch(SCHEMA).map_err(fail)?;
        let scoped: i64 = conn.query_row("SELECT COUNT(*) FROM pragma_table_info('environments') WHERE name = 'collection_id'", [], |row| row.get(0)).map_err(fail)?;
        if scoped == 0 {
            conn.execute("ALTER TABLE environments ADD COLUMN collection_id INTEGER REFERENCES collections(id) ON DELETE CASCADE", []).map_err(fail)?;
        }
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM workspaces", [], |row| row.get(0)).map_err(fail)?;
        if count == 0 {
            conn.execute("INSERT INTO workspaces (name) VALUES ('My Workspace')", []).map_err(fail)?;
        }
        Ok(Self { conn })
    }

    fn named(&self, sql: &str, id: Option<i64>) -> DbResult<Vec<Named>> {
        let mut statement = self.conn.prepare(sql).map_err(fail)?;
        let map = |row: &rusqlite::Row| Ok(Named { id: row.get(0)?, name: row.get(1)? });
        let rows = match id {
            Some(id) => statement.query_map([id], map).map_err(fail)?.collect::<rusqlite::Result<Vec<_>>>(),
            None => statement.query_map([], map).map_err(fail)?.collect::<rusqlite::Result<Vec<_>>>(),
        };
        rows.map_err(fail)
    }

    fn items_where(&self, sql: &str, id: i64) -> DbResult<Vec<Item>> {
        let mut statement = self.conn.prepare(sql).map_err(fail)?;
        let rows = statement
            .query_map([id], |row| {
                let kind = item_kind(&row.get::<_, String>(3)?);
                let data = parse_json(row.get(5)?);
                Ok(Item {
                    id: row.get(0)?,
                    collection_id: row.get(1)?,
                    parent_id: row.get(2)?,
                    kind,
                    name: row.get(4)?,
                    data: (kind == ItemKind::Request).then(|| RequestData::normalize(&data)),
                })
            })
            .map_err(fail)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(fail)
    }

    pub fn list_workspaces(&self) -> DbResult<Vec<Named>> {
        self.named("SELECT id, name FROM workspaces ORDER BY id", None)
    }

    pub fn create_workspace(&self, name: &str) -> DbResult<Named> {
        self.conn.execute("INSERT INTO workspaces (name) VALUES (?1)", [name]).map_err(fail)?;
        Ok(Named { id: self.conn.last_insert_rowid(), name: name.into() })
    }

    pub fn list_collections(&self, workspace_id: i64) -> DbResult<Vec<Named>> {
        self.named("SELECT id, name FROM collections WHERE workspace_id = ?1 ORDER BY id", Some(workspace_id))
    }

    pub fn create_collection(&self, workspace_id: i64, name: &str) -> DbResult<Named> {
        self.conn
            .execute("INSERT INTO collections (workspace_id, name) VALUES (?1, ?2)", params![workspace_id, name])
            .map_err(fail)?;
        Ok(Named { id: self.conn.last_insert_rowid(), name: name.into() })
    }

    pub fn list_items(&self, workspace_id: i64) -> DbResult<Vec<Item>> {
        self.items_where(
            &format!(
                "SELECT {ITEM_COLUMNS} FROM items JOIN collections ON collections.id = items.collection_id \
                 WHERE collections.workspace_id = ?1 ORDER BY items.seq, items.id"
            ),
            workspace_id,
        )
    }

    pub fn create_item(
        &self,
        collection_id: i64,
        parent_id: Option<i64>,
        kind: ItemKind,
        name: &str,
        data: Option<&RequestData>,
    ) -> DbResult<Item> {
        let seq: i64 = self
            .conn
            .query_row("SELECT COALESCE(MAX(seq), -1) + 1 FROM items WHERE collection_id = ?1", [collection_id], |row| row.get(0))
            .map_err(fail)?;
        self.conn
            .execute(
                "INSERT INTO items (collection_id, parent_id, kind, name, seq, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![collection_id, parent_id, kind.key(), name, seq, request_json(data)],
            )
            .map_err(fail)?;
        Ok(Item {
            id: self.conn.last_insert_rowid(),
            collection_id,
            parent_id,
            kind,
            name: name.into(),
            data: data.cloned(),
        })
    }

    pub fn update_item(&self, id: i64, data: &RequestData) -> DbResult<()> {
        self.conn
            .execute("UPDATE items SET data = ?2 WHERE id = ?1", params![id, request_json(Some(data))])
            .map_err(fail)?;
        Ok(())
    }

    pub fn rename(&self, entity: Entity, id: i64, name: &str) -> DbResult<()> {
        self.conn
            .execute(&format!("UPDATE {} SET name = ?2 WHERE id = ?1", entity.table()), params![id, name])
            .map_err(fail)?;
        Ok(())
    }

    pub fn delete(&self, entity: Entity, id: i64) -> DbResult<()> {
        if entity == Entity::Workspace {
            let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM workspaces", [], |row| row.get(0)).map_err(fail)?;
            if count <= 1 {
                return Err("The last workspace cannot be deleted".into());
            }
        }
        self.conn.execute(&format!("DELETE FROM {} WHERE id = ?1", entity.table()), [id]).map_err(fail)?;
        Ok(())
    }

    pub fn list_environments(&self, workspace_id: i64) -> DbResult<Vec<Environment>> {
        let mut statement = self
            .conn
            .prepare("SELECT id, collection_id, name, variables FROM environments WHERE workspace_id = ?1 ORDER BY id")
            .map_err(fail)?;
        let rows = statement
            .query_map([workspace_id], |row| {
                Ok(Environment { id: row.get(0)?, collection_id: row.get(1)?, name: row.get(2)?, variables: key_values(Some(&parse_json(row.get(3)?))) })
            })
            .map_err(fail)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(fail)
    }

    pub fn save_environment(&self, id: Option<i64>, workspace_id: i64, collection_id: Option<i64>, name: &str, variables: &[KeyValue]) -> DbResult<Environment> {
        let existing = match id {
            Some(id) => self
                .conn
                .query_row("SELECT id FROM environments WHERE id = ?1", [id], |row| row.get::<_, i64>(0))
                .optional()
                .map_err(fail)?,
            None => None,
        };
        let id = match existing {
            Some(id) => {
                self.conn
                    .execute("UPDATE environments SET name = ?2, variables = ?3 WHERE id = ?1", params![id, name, variables_json(variables)])
                    .map_err(fail)?;
                id
            }
            None => {
                self.conn
                    .execute(
                        "INSERT INTO environments (workspace_id, collection_id, name, variables) VALUES (?1, ?2, ?3, ?4)",
                        params![workspace_id, collection_id, name, variables_json(variables)],
                    )
                    .map_err(fail)?;
                self.conn.last_insert_rowid()
            }
        };
        Ok(Environment { id, collection_id, name: name.into(), variables: variables.to_vec() })
    }

    pub fn import(&mut self, workspace_id: i64, collections: &[CollectionTree], environments: &[EnvironmentInput]) -> DbResult<()> {
        let tx = self.conn.transaction().map_err(fail)?;
        for collection in collections {
            tx.execute("INSERT INTO collections (workspace_id, name) VALUES (?1, ?2)", params![workspace_id, collection.name])
                .map_err(fail)?;
            let collection_id = tx.last_insert_rowid();
            insert_nodes(&tx, collection_id, None, &collection.items).map_err(fail)?;
            for environment in &collection.environments {
                tx.execute(
                    "INSERT INTO environments (workspace_id, collection_id, name, variables) VALUES (?1, ?2, ?3, ?4)",
                    params![workspace_id, collection_id, environment.name, variables_json(&environment.variables)],
                )
                .map_err(fail)?;
            }
        }
        for environment in environments {
            tx.execute(
                "INSERT INTO environments (workspace_id, name, variables) VALUES (?1, ?2, ?3)",
                params![workspace_id, environment.name, variables_json(&environment.variables)],
            )
            .map_err(fail)?;
        }
        tx.commit().map_err(fail)
    }

    pub fn export(&self, workspace_id: i64, collection_id: Option<i64>) -> DbResult<Vec<CollectionTree>> {
        let environments = self.list_environments(workspace_id)?;
        self.list_collections(workspace_id)?
            .into_iter()
            .filter(|collection| collection_id.is_none_or(|id| id == collection.id))
            .map(|collection| {
                let items = self.items_where(&format!("SELECT {ITEM_COLUMNS} FROM items WHERE collection_id = ?1 ORDER BY seq, id"), collection.id)?;
                let scoped = environments
                    .iter()
                    .filter(|environment| environment.collection_id == Some(collection.id))
                    .map(|environment| EnvironmentInput { name: environment.name.clone(), variables: environment.variables.clone() })
                    .collect();
                Ok(CollectionTree { name: collection.name, items: build_nodes(None, &items), environments: scoped })
            })
            .collect()
    }

    pub fn list_mock_servers(&self, workspace_id: i64) -> DbResult<Vec<MockServerRow>> {
        let mut statement = self.conn.prepare("SELECT id, name, config FROM mock_servers WHERE workspace_id = ?1 ORDER BY id").map_err(fail)?;
        let rows = statement
            .query_map([workspace_id], |row| {
                let config: String = row.get(2)?;
                Ok(MockServerRow { id: row.get(0)?, name: row.get(1)?, config: serde_json::from_str(&config).unwrap_or_default() })
            })
            .map_err(fail)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(fail)
    }

    pub fn create_mock_server(&self, workspace_id: i64, name: &str, config: &MockConfig) -> DbResult<MockServerRow> {
        let json = serde_json::to_string(config).map_err(fail)?;
        self.conn
            .execute("INSERT INTO mock_servers (workspace_id, name, config) VALUES (?1, ?2, ?3)", params![workspace_id, name, json])
            .map_err(fail)?;
        Ok(MockServerRow { id: self.conn.last_insert_rowid(), name: name.into(), config: config.clone() })
    }

    pub fn save_mock_config(&self, id: i64, config: &MockConfig) -> DbResult<()> {
        let json = serde_json::to_string(config).map_err(fail)?;
        self.conn.execute("UPDATE mock_servers SET config = ?2 WHERE id = ?1", params![id, json]).map_err(fail)?;
        Ok(())
    }

    pub fn list_specs(&self, workspace_id: i64) -> DbResult<Vec<SpecRow>> {
        let mut statement = self.conn.prepare("SELECT id, name, path FROM api_specs WHERE workspace_id = ?1 ORDER BY id").map_err(fail)?;
        let rows = statement.query_map([workspace_id], |row| Ok(SpecRow { id: row.get(0)?, name: row.get(1)?, path: row.get(2)? })).map_err(fail)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(fail)
    }

    pub fn add_spec(&self, workspace_id: i64, name: &str, path: &str) -> DbResult<SpecRow> {
        self.conn.execute("INSERT INTO api_specs (workspace_id, name, path) VALUES (?1, ?2, ?3)", params![workspace_id, name, path]).map_err(fail)?;
        Ok(SpecRow { id: self.conn.last_insert_rowid(), name: name.into(), path: path.into() })
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> DbResult<()> {
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(fail)?;
        Ok(())
    }
}

fn insert_nodes(conn: &Connection, collection_id: i64, parent_id: Option<i64>, nodes: &[TreeNode]) -> rusqlite::Result<()> {
    for (seq, node) in nodes.iter().enumerate() {
        conn.execute(
            "INSERT INTO items (collection_id, parent_id, kind, name, seq, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![collection_id, parent_id, node.kind.key(), node.name, seq as i64, request_json(node.request.as_ref())],
        )?;
        if node.kind == ItemKind::Folder {
            insert_nodes(conn, collection_id, Some(conn.last_insert_rowid()), &node.items)?;
        }
    }
    Ok(())
}

fn build_nodes(parent_id: Option<i64>, items: &[Item]) -> Vec<TreeNode> {
    items
        .iter()
        .filter(|item| item.parent_id == parent_id)
        .map(|item| match item.kind {
            ItemKind::Folder => TreeNode::folder(item.name.clone(), build_nodes(Some(item.id), items)),
            ItemKind::Request => TreeNode::request(item.name.clone(), item.data.clone().unwrap_or_default()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, url: &str) -> RequestData {
        RequestData { method: method.into(), url: url.into(), ..RequestData::default() }
    }

    fn sample() -> Vec<CollectionTree> {
        vec![CollectionTree {
            name: "Users API".into(),
            items: vec![
                TreeNode::request("List", request("GET", "{{host}}/users")),
                TreeNode::folder("Admin", vec![TreeNode::request("Delete", request("DELETE", "{{host}}/users/1"))]),
            ],
            environments: vec![EnvironmentInput { name: "Staging".into(), variables: vec![KeyValue::on("host", "https://staging.test")] }],
        }]
    }

    #[test]
    fn creates_a_default_workspace_once() {
        let db = Db::memory().unwrap();
        db.conn.execute_batch(SCHEMA).unwrap();
        assert_eq!(db.list_workspaces().unwrap().len(), 1);
    }

    #[test]
    fn import_then_export_round_trips_the_tree() {
        let mut db = Db::memory().unwrap();
        let environments = vec![EnvironmentInput { name: "Local".into(), variables: vec![KeyValue::on("host", "http://localhost")] }];
        db.import(1, &sample(), &environments).unwrap();

        assert_eq!(db.export(1, None).unwrap(), sample());
        let stored = db.list_environments(1).unwrap();
        let global: Vec<_> = stored.iter().filter(|environment| environment.collection_id.is_none()).collect();
        assert_eq!(global.len(), 1);
        assert_eq!(global[0].variables, environments[0].variables);
        assert_eq!(stored.iter().filter(|environment| environment.collection_id == Some(1)).count(), 1);
    }

    #[test]
    fn deleting_a_collection_deletes_its_environments() {
        let mut db = Db::memory().unwrap();
        db.import(1, &sample(), &[]).unwrap();
        db.delete(Entity::Collection, 1).unwrap();

        assert!(db.list_environments(1).unwrap().is_empty());
    }

    #[test]
    fn adds_the_collection_column_to_an_old_database() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE environments (id INTEGER PRIMARY KEY, workspace_id INTEGER NOT NULL, name TEXT NOT NULL, variables TEXT NOT NULL DEFAULT '[]');").unwrap();
        conn.execute("INSERT INTO environments (workspace_id, name) VALUES (1, 'Old')", []).unwrap();
        let db = Db::init(conn).unwrap();

        assert_eq!(db.list_environments(1).unwrap()[0].collection_id, None);
    }

    #[test]
    fn export_can_target_one_collection() {
        let mut db = Db::memory().unwrap();
        db.import(1, &sample(), &[]).unwrap();
        db.import(1, &sample(), &[]).unwrap();

        assert_eq!(db.export(1, None).unwrap().len(), 2);
        assert_eq!(db.export(1, Some(2)).unwrap().len(), 1);
    }

    #[test]
    fn deleting_a_workspace_removes_everything_under_it() {
        let mut db = Db::memory().unwrap();
        db.create_workspace("Second").unwrap();
        db.import(1, &sample(), &[]).unwrap();
        db.delete(Entity::Workspace, 1).unwrap();

        let items: i64 = db.conn.query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0)).unwrap();
        assert_eq!(items, 0);
    }

    #[test]
    fn refuses_to_delete_the_last_workspace() {
        let db = Db::memory().unwrap();
        assert!(db.delete(Entity::Workspace, 1).is_err());
    }

    #[test]
    fn stores_mock_servers_per_workspace() {
        let db = Db::memory().unwrap();
        let mut config = MockConfig::default();
        config.add_route("GET", "/ping");
        let created = db.create_mock_server(1, "Local mock", &config).unwrap();
        config.port = 5000;
        db.save_mock_config(created.id, &config).unwrap();
        db.rename(Entity::MockServer, created.id, "Renamed").unwrap();

        let rows = db.list_mock_servers(1).unwrap();
        assert_eq!((rows[0].name.as_str(), rows[0].config.port, rows[0].config.routes.len()), ("Renamed", 5000, 1));
        db.delete(Entity::MockServer, created.id).unwrap();
        assert!(db.list_mock_servers(1).unwrap().is_empty());
    }

    #[test]
    fn stores_api_spec_paths() {
        let db = Db::memory().unwrap();
        let spec = db.add_spec(1, "pets.yaml", "/tmp/pets.yaml").unwrap();
        assert_eq!(db.list_specs(1).unwrap(), vec![spec.clone()]);
        db.delete(Entity::ApiSpec, spec.id).unwrap();
        assert!(db.list_specs(1).unwrap().is_empty());
    }

    #[test]
    fn stores_settings() {
        let db = Db::memory().unwrap();
        assert_eq!(db.setting("workspace"), None);
        db.set_setting("workspace", "3").unwrap();
        db.set_setting("workspace", "4").unwrap();
        assert_eq!(db.setting("workspace").as_deref(), Some("4"));
    }
}
