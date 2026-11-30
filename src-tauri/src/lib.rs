mod db;
mod files;
mod http;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let directory = app.path().app_data_dir()?;
            std::fs::create_dir_all(&directory)?;
            app.manage(db::Db(Mutex::new(db::open(&directory.join("mars.db"))?)));
            app.manage(reqwest::Client::builder().user_agent("mars/0.1").build()?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            db::list_workspaces,
            db::create_workspace,
            db::list_collections,
            db::create_collection,
            db::list_items,
            db::create_item,
            db::update_item,
            db::rename_entity,
            db::delete_entity,
            db::list_environments,
            db::save_environment,
            db::import_data,
            db::export_collections,
            http::send_request,
            files::read_text_file,
            files::write_text_file,
            files::read_collection_directory
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
