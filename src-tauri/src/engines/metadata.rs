use crate::core::job::JobError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataTagEntry {
    pub key: String,
    pub value: String,
    pub category: String,
    pub sensitive: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataSummary {
    pub path: String,
    pub has_gps: bool,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub create_date: Option<String>,
    pub copyright: Option<String>,
    pub exif_count: usize,
    pub iptc_count: usize,
    pub xmp_count: usize,
    pub tags: Vec<MetadataTagEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataTagOverride {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyStripRequest {
    pub input_path: String,
    pub output_path: String,
    /// When true, removes only GPS coordinates while keeping other EXIF/IPTC/XMP tags.
    #[serde(default)]
    pub strip_gps_only: bool,
    /// Whitelisted tag names/keys to preserve (e.g. "Copyright", "CreateDate", "-Copyright").
    #[serde(default)]
    pub whitelist_tags: Vec<String>,
    /// Optional explicit tag edits applied via Exiv2 after stripping.
    #[serde(default)]
    pub overrides: Vec<MetadataTagOverride>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyStripResult {
    pub input_path: String,
    pub output_path: String,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub removed_tags: usize,
    pub kept_tags: Vec<String>,
    pub lossless_app1_surgery: bool,
}

/// Maps friendly CLI/UI whitelist names (e.g. `-Copyright`, `CreateDate`) to canonical Exiv2 keys.
pub fn expand_whitelist_keys(whitelist: &[String]) -> HashSet<String> {
    let mut keys = HashSet::new();
    for raw in whitelist {
        let trimmed = raw.trim().trim_start_matches('-');
        if trimmed.is_empty() {
            continue;
        }
        match trimmed.to_ascii_lowercase().as_str() {
            "copyright" => {
                keys.insert("Exif.Image.Copyright".to_string());
                keys.insert("Iptc.Application2.Copyright".to_string());
                keys.insert("Xmp.dc.rights".to_string());
            }
            "createdate" | "datetimeoriginal" => {
                keys.insert("Exif.Photo.DateTimeOriginal".to_string());
                keys.insert("Exif.Photo.DateTimeDigitized".to_string());
                keys.insert("Exif.Image.DateTime".to_string());
                keys.insert("Xmp.xmp.CreateDate".to_string());
            }
            "artist" | "author" | "creator" => {
                keys.insert("Exif.Image.Artist".to_string());
                keys.insert("Xmp.dc.creator".to_string());
            }
            "orientation" => {
                keys.insert("Exif.Image.Orientation".to_string());
            }
            _ => {
                keys.insert(trimmed.to_string());
            }
        }
    }
    keys
}

pub fn is_sensitive_tag(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("gps")
        || lower.contains("serial")
        || lower.contains("owner")
        || lower.contains("location")
        || lower.contains("sublocation")
        || lower.contains("city")
        || lower.contains("country")
        || lower.contains("software")
        || lower.contains("hostcomputer")
}

/// Bit-perfect lossless JPEG APP1/APP13/COM segment surgery without re-encoding image scanlines.
/// Preserves SOI, APP0 (JFIF), APP2 (ICC profile), DQT, DHT, SOF, DRI, and SOS entropy data verbatim.
pub fn jpeg_app1_surgery_lossless(input: &[u8]) -> Result<Vec<u8>, JobError> {
    if input.len() < 4 || input[0] != 0xFF || input[1] != 0xD8 {
        return Err(JobError::CorruptOrUnreadable {
            path: "<memory>".into(),
            detail: "Invalid JPEG header (missing SOI 0xFFD8)".into(),
        });
    }

    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut i = 2;

    while i + 1 < input.len() {
        if input[i] != 0xFF {
            out.extend_from_slice(&input[i..]);
            return Ok(out);
        }
        while i < input.len() && input[i] == 0xFF {
            i += 1;
        }
        if i >= input.len() {
            break;
        }
        let marker = input[i];
        i += 1;

        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        if i + 1 >= input.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([input[i], input[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > input.len() {
            return Err(JobError::CorruptOrUnreadable {
                path: "<memory>".into(),
                detail: "Truncated JPEG segment during APP1 surgery".into(),
            });
        }

        // Start of Scan: copy remaining entropy-coded image payload bit-for-bit.
        if marker == 0xDA {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&input[i..]);
            return Ok(out);
        }

        // Strip APP1 (EXIF/XMP: 0xE1), APP13 (IPTC/Photoshop: 0xED), and COM (0xFE).
        // Keep APP0 (JFIF: 0xE0) and APP2 (ICC Profile: 0xE2) for accurate color rendering.
        let strip = matches!(marker, 0xE1 | 0xED | 0xFE);
        if !strip {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&input[i..i + seg_len]);
        }

        i += seg_len;
    }

    Ok(out)
}

/// Reads EXIF, GPS, IPTC, and XMP metadata via Exiv2 (`rexiv2`).
pub fn inspect_metadata_sync(input_path: &str) -> Result<MetadataSummary, JobError> {
    let path = Path::new(input_path);
    if !path.is_file() {
        return Err(JobError::InputNotFound {
            path: input_path.to_string(),
        });
    }

    let meta = rexiv2::Metadata::new_from_path(path).map_err(|err| {
        JobError::CorruptOrUnreadable {
            path: input_path.to_string(),
            detail: format!("Exiv2 failed to read metadata: {err}"),
        }
    })?;

    let mut tags = Vec::new();
    let exif_keys = meta.get_exif_tags().unwrap_or_default();
    let iptc_keys = meta.get_iptc_tags().unwrap_or_default();
    let xmp_keys = meta.get_xmp_tags().unwrap_or_default();

    for (category, keys) in [
        ("EXIF", &exif_keys),
        ("IPTC", &iptc_keys),
        ("XMP", &xmp_keys),
    ] {
        for key in keys {
            if let Ok(value) = meta.get_tag_string(key) {
                tags.push(MetadataTagEntry {
                    sensitive: is_sensitive_tag(key),
                    key: key.clone(),
                    value,
                    category: category.to_string(),
                });
            }
        }
    }

    let has_gps = meta.get_gps_info().is_some()
        || exif_keys
            .iter()
            .any(|k| k.to_ascii_lowercase().starts_with("exif.gpsinfo"));

    Ok(MetadataSummary {
        path: input_path.to_string(),
        has_gps,
        camera_make: meta.get_tag_string("Exif.Image.Make").ok(),
        camera_model: meta.get_tag_string("Exif.Image.Model").ok(),
        create_date: meta
            .get_tag_string("Exif.Photo.DateTimeOriginal")
            .or_else(|_| meta.get_tag_string("Exif.Image.DateTime"))
            .ok(),
        copyright: meta.get_tag_string("Exif.Image.Copyright").ok(),
        exif_count: exif_keys.len(),
        iptc_count: iptc_keys.len(),
        xmp_count: xmp_keys.len(),
        tags,
    })
}

/// Strips GPS & sensitive metadata losslessly.
/// - For JPEG with full privacy strip and empty whitelist/overrides: performs pure lossless
///   APP1/APP13/COM segment surgery directly on disk bytes (zero re-encode).
/// - For whitelisted tags, overrides, GPS-only mode, or non-JPEG containers: uses Exiv2
///   container-level metadata update without re-encoding image pixels.
pub fn strip_metadata_sync(request: &PrivacyStripRequest) -> Result<PrivacyStripResult, JobError> {
    let input_path = Path::new(&request.input_path);
    let output_path = Path::new(&request.output_path);

    if !input_path.is_file() {
        return Err(JobError::InputNotFound {
            path: request.input_path.clone(),
        });
    }
    if request.input_path == request.output_path {
        return Err(JobError::InvalidConfiguration {
            detail: "outputPath cannot overwrite inputPath in-place".into(),
        });
    }

    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|err| JobError::from_io(err, parent.display().to_string()))?;
        }
    }

    let input_ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let raw_bytes = std::fs::read(input_path)
        .map_err(|err| JobError::from_io(err, request.input_path.clone()))?;
    let input_bytes = raw_bytes.len() as u64;

    let whitelist = expand_whitelist_keys(&request.whitelist_tags);
    let is_jpeg = matches!(input_ext.as_str(), "jpg" | "jpeg");

    // Fast-path: pure lossless JPEG APP1 surgery when stripping all EXIF/GPS/IPTC/XMP.
    if is_jpeg && !request.strip_gps_only && whitelist.is_empty() && request.overrides.is_empty() {
        let before_count = inspect_metadata_sync(&request.input_path)
            .map(|s| s.tags.len())
            .unwrap_or(0);
        let stripped = jpeg_app1_surgery_lossless(&raw_bytes)?;
        let tmp = format!("{}.lancea.part", request.output_path);
        std::fs::write(&tmp, &stripped).map_err(|err| JobError::from_io(err, tmp.clone()))?;
        std::fs::rename(&tmp, output_path)
            .map_err(|err| JobError::from_io(err, request.output_path.clone()))?;

        return Ok(PrivacyStripResult {
            input_path: request.input_path.clone(),
            output_path: request.output_path.clone(),
            input_bytes,
            output_bytes: stripped.len() as u64,
            removed_tags: before_count,
            kept_tags: Vec::new(),
            lossless_app1_surgery: true,
        });
    }

    // Copy original container bit-for-bit to temp path, then apply Exiv2 metadata surgery.
    let tmp = format!("{}.lancea.part", request.output_path);
    std::fs::write(&tmp, &raw_bytes).map_err(|err| JobError::from_io(err, tmp.clone()))?;

    let meta = rexiv2::Metadata::new_from_path(&tmp).map_err(|err| {
        let _ = std::fs::remove_file(&tmp);
        JobError::CorruptOrUnreadable {
            path: request.input_path.clone(),
            detail: format!("Exiv2 failed to open file: {err}"),
        }
    })?;

    let initial_tag_count = meta.get_exif_tags().unwrap_or_default().len()
        + meta.get_iptc_tags().unwrap_or_default().len()
        + meta.get_xmp_tags().unwrap_or_default().len();

    let mut kept_tags = Vec::new();

    if request.strip_gps_only {
        meta.delete_gps_info();
        for key in meta.get_exif_tags().unwrap_or_default() {
            if key.to_ascii_lowercase().starts_with("exif.gpsinfo") {
                let _ = meta.clear_tag(&key);
            }
        }
    } else {
        // Preserve whitelisted tag values before clearing all metadata blocks.
        let mut preserved: HashMap<String, String> = HashMap::new();
        for key in &whitelist {
            if let Ok(val) = meta.get_tag_string(key) {
                preserved.insert(key.clone(), val);
            }
        }

        meta.delete_gps_info();
        meta.clear_exif();
        meta.clear_iptc();
        meta.clear_xmp();

        for (key, val) in preserved {
            if meta.set_tag_string(&key, &val).is_ok() {
                kept_tags.push(key);
            }
        }
    }

    for ov in &request.overrides {
        let canonical_keys = expand_whitelist_keys(&[ov.key.clone()]);
        let target_key = canonical_keys
            .into_iter()
            .next()
            .unwrap_or_else(|| ov.key.clone());
        if meta.set_tag_string(&target_key, &ov.value).is_ok() && !kept_tags.contains(&target_key) {
            kept_tags.push(target_key);
        }
    }

    if let Err(err) = meta.save_to_file(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(JobError::EngineFailure {
            detail: format!("Exiv2 failed to save metadata: {err}"),
        });
    }

    if let Err(err) = std::fs::rename(&tmp, output_path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(JobError::from_io(err, request.output_path.clone()));
    }

    let output_bytes = std::fs::metadata(output_path)
        .map(|m| m.len())
        .unwrap_or(input_bytes);
    let final_tag_count = inspect_metadata_sync(&request.output_path)
        .map(|s| s.tags.len())
        .unwrap_or(kept_tags.len());

    Ok(PrivacyStripResult {
        input_path: request.input_path.clone(),
        output_path: request.output_path.clone(),
        input_bytes,
        output_bytes,
        removed_tags: initial_tag_count.saturating_sub(final_tag_count),
        kept_tags,
        lossless_app1_surgery: is_jpeg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app1_surgery_strips_exif_iptc_com_and_keeps_icc_and_scanlines() {
        let jpeg = vec![
            0xFF, 0xD8, // SOI
            0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46, // APP0 (JFIF) — keep
            0xFF, 0xE1, 0x00, 0x06, b'E', b'x', b'i', b'f', // APP1 (EXIF) — strip
            0xFF, 0xE2, 0x00, 0x05, b'I', b'C', b'C', // APP2 (ICC) — keep
            0xFF, 0xED, 0x00, 0x04, 0x01, 0x02, // APP13 (IPTC) — strip
            0xFF, 0xFE, 0x00, 0x04, b'H', b'i', // COM — strip
            0xFF, 0xDA, 0x00, 0x03, 0x00, // SOS
            0x11, 0x22, 0x33, 0x44, // DCT scan data — untouched
            0xFF, 0xD9, // EOI
        ];

        let out = jpeg_app1_surgery_lossless(&jpeg).expect("APP1 surgery should succeed");
        assert_eq!(
            out,
            vec![
                0xFF, 0xD8,
                0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46,
                0xFF, 0xE2, 0x00, 0x05, b'I', b'C', b'C',
                0xFF, 0xDA, 0x00, 0x03, 0x00,
                0x11, 0x22, 0x33, 0x44,
                0xFF, 0xD9,
            ]
        );
    }

    #[test]
    fn expands_friendly_whitelist_flags_to_exiv2_keys() {
        let keys = expand_whitelist_keys(&["-Copyright".into(), "-CreateDate".into()]);
        assert!(keys.contains("Exif.Image.Copyright"));
        assert!(keys.contains("Exif.Photo.DateTimeOriginal"));
        assert!(keys.contains("Exif.Image.DateTime"));
    }
}
