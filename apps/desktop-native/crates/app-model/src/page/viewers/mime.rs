//! The MIME type a name suggests by its extension (web-core's `mimeTypeOf`).

use super::last_extension;

pub fn mime_type_of(name: &str) -> Option<&'static str> {
    let extension = last_extension(name)?;
    Some(match extension.as_str() {
        ".txt" | ".text" | ".log" => "text/plain",
        ".md" | ".markdown" => "text/markdown",
        ".csv" => "text/csv",
        ".tsv" => "text/tab-separated-values",
        ".html" | ".htm" => "text/html",
        ".css" => "text/css",
        ".js" | ".mjs" => "text/javascript",
        ".xml" => "application/xml",
        ".json" => "application/json",
        ".yaml" | ".yml" => "application/yaml",
        ".pdf" => "application/pdf",
        ".zip" => "application/zip",
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".avif" => "image/avif",
        ".bmp" => "image/bmp",
        ".svg" => "image/svg+xml",
        ".ico" => "image/x-icon",
        ".mp4" | ".m4v" => "video/mp4",
        ".webm" => "video/webm",
        ".mkv" => "video/x-matroska",
        ".mov" => "video/quicktime",
        ".mp3" => "audio/mpeg",
        ".m4a" => "audio/mp4",
        ".flac" => "audio/flac",
        ".ogg" | ".opus" => "audio/ogg",
        ".wav" => "audio/wav",
        _ => return None,
    })
}
