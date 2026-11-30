mod bruno;
mod curl;
mod mars;
mod postman;

#[cfg(test)]
mod tests;

pub use bruno::{is_open_collection, parse_bruno, parse_open_collection};
pub use curl::parse_curl;
pub use mars::stringify_mars;

use crate::backend::files::read_collection_zip;
use crate::backend::model::ImportPayload;
use std::path::Path;

pub fn parse_file(path: &Path, bytes: &[u8]) -> Result<ImportPayload, String> {
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_ascii_lowercase();
    let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_else(|| "Collection".into());
    if extension == "zip" {
        return parse_bruno(&read_collection_zip(bytes)?, &stem);
    }
    let content = String::from_utf8_lossy(bytes);
    if matches!(extension.as_str(), "yml" | "yaml") || (!content.trim_start().starts_with('{') && is_open_collection(&content)) {
        return parse_open_collection(&content);
    }
    parse_json_file(&content)
}

pub fn parse_json_file(content: &str) -> Result<ImportPayload, String> {
    let file: serde_json::Value = serde_json::from_str(content).map_err(|_| "File is not valid JSON".to_string())?;
    if postman::is_postman(&file) {
        return postman::parse_postman(&file);
    }
    mars::parse_mars(&file)
}
