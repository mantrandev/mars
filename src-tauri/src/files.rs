use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Serialize)]
pub struct TextFile {
    path: String,
    content: String,
}

const COLLECTION_EXTENSIONS: [&str; 4] = ["bru", "yml", "yaml", "json"];
const SKIPPED_DIRECTORIES: [&str; 2] = ["node_modules", ".git"];

fn collect(root: &Path, directory: &Path, files: &mut Vec<TextFile>) -> std::io::Result<()> {
    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !SKIPPED_DIRECTORIES.contains(&name.as_str()) {
                collect(root, &path, files)?;
            }
            continue;
        }
        let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or("");
        if !COLLECTION_EXTENSIONS.contains(&extension) {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .components()
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        files.push(TextFile { path: relative, content: fs::read_to_string(&path)? });
    }
    Ok(())
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    fs::write(path, content).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn read_collection_directory(path: String) -> Result<Vec<TextFile>, String> {
    let root = Path::new(&path);
    let mut files = Vec::new();
    collect(root, root, &mut files).map_err(|error| error.to_string())?;
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_collection_files_with_forward_slash_relative_paths() {
        let root = std::env::temp_dir().join(format!("mars-files-test-{}", std::process::id()));
        fs::create_dir_all(root.join("users")).unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::write(root.join("bruno.json"), "{}").unwrap();
        fs::write(root.join("users").join("list.bru"), "meta {}").unwrap();
        fs::write(root.join("users").join("notes.txt"), "skip").unwrap();
        fs::write(root.join("node_modules").join("x.json"), "{}").unwrap();

        let files = read_collection_directory(root.to_string_lossy().into_owned()).unwrap();
        fs::remove_dir_all(&root).unwrap();

        let paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["bruno.json", "users/list.bru"]);
    }
}
