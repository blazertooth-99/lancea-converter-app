use crate::engines::raw::{is_raw_extension, unpack_thumb_bytes};
use std::path::Path;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::UriSchemeResponder;

/// Custom URI scheme name registered in Tauri v2 (`lancea-preview://localhost/file?path=...`).
pub const PREVIEW_PROTOCOL_SCHEME: &str = "lancea-preview";

/// Handles asynchronous local image preview requests without passing raw bytes through `invoke()`.
/// RAW camera files are served instantaneously via `unpack_thumb` without full demosaicing.
pub fn handle_preview_request(request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let uri = request.uri().to_string();

    tauri::async_runtime::spawn(async move {
        let response = match resolve_preview_bytes(&uri).await {
            Ok((bytes, mime)) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .header(header::CACHE_CONTROL, "private, max-age=300")
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(bytes)
                .unwrap_or_else(|_| error_response(StatusCode::INTERNAL_SERVER_ERROR, "Response build failed")),
            Err((status, message)) => error_response(status, &message),
        };

        responder.respond(response);
    });
}

async fn resolve_preview_bytes(uri: &str) -> Result<(Vec<u8>, &'static str), (StatusCode, String)> {
    let raw_path = extract_query_param(uri, "path")
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing 'path' query parameter".into()))?;
    let decoded_path = percent_decode(&raw_path)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Malformed UTF-8 in 'path' parameter".into()))?;

    let path = Path::new(&decoded_path);
    let meta = tokio::fs::metadata(path).await.map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => (StatusCode::NOT_FOUND, format!("File not found: {decoded_path}")),
        std::io::ErrorKind::PermissionDenied => {
            (StatusCode::FORBIDDEN, format!("Permission denied: {decoded_path}"))
        }
        _ => (StatusCode::INTERNAL_SERVER_ERROR, format!("I/O error: {err}")),
    })?;

    if !meta.is_file() {
        return Err((StatusCode::BAD_REQUEST, "Preview target must be a regular file".into()));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Instant RAW preview via embedded thumbnail extraction (unpack_thumb) — zero full demosaicing.
    if is_raw_extension(&ext) {
        let path_owned = decoded_path.clone();
        let thumb = tokio::task::spawn_blocking(move || unpack_thumb_bytes(Path::new(&path_owned)))
            .await
            .map_err(|err| (StatusCode::INTERNAL_SERVER_ERROR, format!("RAW thumb worker panicked: {err}")))?
            .map_err(|err| (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()))?;
        return Ok(thumb);
    }

    let bytes = tokio::fs::read(path)
        .await
        .map_err(|err| (StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to read file: {err}")))?;
    let mime = mime_for_extension(&ext);
    Ok((bytes, mime))
}

fn error_response(status: StatusCode, message: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(message.as_bytes().to_vec())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

pub fn extract_query_param(uri: &str, key: &str) -> Option<String> {
    let query = uri.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

pub fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

pub fn mime_for_extension(ext: &str) -> &'static str {
    match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "jxl" => "image/jxl",
        "heic" | "heif" => "image/heic",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tiff" | "tif" => "image/tiff",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_decodes_windows_path_from_preview_uri() {
        let uri = "lancea-preview://localhost/file?path=D%3A%5CPhotos%5CDSC%20001.ARW&mode=thumb";
        let raw = extract_query_param(uri, "path").expect("path param should exist");
        let decoded = percent_decode(&raw).expect("valid utf8");
        assert_eq!(decoded, r"D:\Photos\DSC 001.ARW");
    }

    #[test]
    fn maps_image_mime_types() {
        assert_eq!(mime_for_extension("webp"), "image/webp");
        assert_eq!(mime_for_extension("avif"), "image/avif");
        assert_eq!(mime_for_extension("jxl"), "image/jxl");
        assert_eq!(mime_for_extension("svg"), "image/svg+xml");
    }
}
