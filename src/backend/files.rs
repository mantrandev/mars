use super::model::TextFile;
use std::fs;
use std::path::Path;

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

pub fn read_collection_zip(bytes: &[u8]) -> Result<Vec<TextFile>, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let mut files = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let parts: Vec<String> = path.components().map(|component| component.as_os_str().to_string_lossy().into_owned()).collect();
        if parts.iter().any(|part| SKIPPED_DIRECTORIES.contains(&part.as_str()) || part == "__MACOSX") {
            continue;
        }
        let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or("");
        if !COLLECTION_EXTENSIONS.contains(&extension) {
            continue;
        }
        let mut content = String::new();
        if std::io::Read::read_to_string(&mut entry, &mut content).is_err() {
            continue;
        }
        files.push(TextFile { path: parts.join("/"), content });
    }
    let root = files
        .iter()
        .filter_map(|file| ["bruno.json", "opencollection.yml"].iter().find_map(|marker| file.path.strip_suffix(marker)))
        .filter(|prefix| prefix.is_empty() || prefix.ends_with('/'))
        .min_by_key(|prefix| prefix.len())
        .map(str::to_string)
        .ok_or("No bruno.json or opencollection.yml found in this archive")?;
    let mut files: Vec<TextFile> = files
        .into_iter()
        .filter_map(|file| file.path.strip_prefix(&root).map(|path| TextFile { path: path.to_string(), content: file.content.clone() }))
        .collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

pub fn read_collection_directory(root: &Path) -> Result<Vec<TextFile>, String> {
    let mut files = Vec::new();
    collect(root, root, &mut files).map_err(|error| error.to_string())?;
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_a_zipped_collection_below_its_root_folder() {
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default();
            for (path, content) in [("shop/bruno.json", "{}"), ("shop/users/list.bru", "meta {}"), ("shop/readme.txt", "skip"), ("__MACOSX/shop/x.bru", "skip")] {
                writer.start_file(path, options).unwrap();
                writer.write_all(content.as_bytes()).unwrap();
            }
            writer.finish().unwrap();
        }
        let files = read_collection_zip(buffer.get_ref()).unwrap();
        let paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["bruno.json", "users/list.bru"]);
    }

    #[test]
    fn rejects_a_zip_without_a_collection() {
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            writer.start_file("a.bru", zip::write::SimpleFileOptions::default()).unwrap();
            writer.finish().unwrap();
        }
        assert!(read_collection_zip(buffer.get_ref()).is_err());
    }

    #[test]
    fn lists_collection_files_with_forward_slash_relative_paths() {
        let root = std::env::temp_dir().join(format!("mars-files-test-{}", std::process::id()));
        fs::create_dir_all(root.join("users")).unwrap();
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::write(root.join("bruno.json"), "{}").unwrap();
        fs::write(root.join("users").join("list.bru"), "meta {}").unwrap();
        fs::write(root.join("users").join("notes.txt"), "skip").unwrap();
        fs::write(root.join("node_modules").join("x.json"), "{}").unwrap();

        let files = read_collection_directory(&root).unwrap();
        fs::remove_dir_all(&root).unwrap();

        let paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["bruno.json", "users/list.bru"]);
    }
}
