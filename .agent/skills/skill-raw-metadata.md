# Skill: Photography RAW, Metadata Privacy & Custom Async Preview Protocol

## Rules
1. **Instant RAW Gallery Previews via `unpack_thumb`**:
   - NEVER run full Bayer/X-Trans demosaicing just to render a gallery thumbnail or preview.
   - Extract the embedded JPEG/preview directly via `unpack_thumb` (`rawler` / LibRaw) for millisecond-class preview latency.
2. **Cross-Brand RAW Decoding with WB & ICC**:
   - Support `.arw`, `.cr2`, `.cr3`, `.nef`, `.raf`, `.dng`, `.orf`, `.rw2`, `.pef`, `.iiq`.
   - Apply camera/as-shot white balance multipliers and embed/convert to target ICC profile (sRGB / Display P3 / AdobeRGB), outputting `.jpg`, `.png`, `.tiff` (8/16-bit), `.webp`, `.avif`, `.jxl`, `.heic`.
3. **Exiv2 Lossless APP1 Surgery (NO GPL ExifTool)**:
   - Strictly FORBIDDEN to bundle or shell out to ExifTool (GPL/Artistic Perl dependency).
   - Use Exiv2 (`rexiv2`) + lossless JPEG APP1-segment surgery to strip GPS, serial numbers, and sensitive EXIF/IPTC/XMP tags without re-encoding image scanlines.
   - Support explicit tag whitelisting (e.g., `Copyright`, `CreateDate`, `Exif.Image.Copyright`, `Exif.Photo.DateTimeOriginal`).
4. **Custom Async URI Protocol for Local Image Preview**:
   - Register `lancea-preview://` via `register_asynchronous_uri_scheme_protocol` in Tauri v2.
   - Stream local image files (and on-the-fly `unpack_thumb` previews for RAW files) asynchronously over HTTP-like custom protocol responses with proper `Content-Type` and `Cache-Control` headers.
   - NEVER send raw image bytes over `invoke()`.
