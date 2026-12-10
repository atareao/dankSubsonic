//! Shared MIME type detection and extension mapping for image formats.

/// Detects the MIME type of an image buffer by inspecting its magic bytes.
///
/// The detection order and signatures are:
/// - JPEG: prefix `FF D8 FF` → `"image/jpeg"`
/// - PNG: prefix `89 50 4E 47 0D 0A 1A 0A` → `"image/png"`
/// - WebP: bytes 0..4 == `RIFF` and bytes 8..12 == `WEBP` → `"image/webp"`
/// - GIF: prefix `GIF87a` or `GIF89a` → `"image/gif"`
/// - AVIF: bytes 4..8 == `ftyp` and bytes 8..12 == `avif` or `avis` → `"image/avif"`
/// - Any other case (including empty or truncated buffer) → `"application/octet-stream"`
pub fn sniff_image_mime(bytes: &[u8]) -> &'static str {
    // JPEG: FF D8 FF
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return "image/jpeg";
    }

    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if bytes.len() >= 8
        && bytes[0] == 0x89
        && bytes[1] == 0x50
        && bytes[2] == 0x4E
        && bytes[3] == 0x47
        && bytes[4] == 0x0D
        && bytes[5] == 0x0A
        && bytes[6] == 0x1A
        && bytes[7] == 0x0A
    {
        return "image/png";
    }

    // WebP: RIFF at 0..4 and WEBP at 8..12
    if bytes.len() >= 12
        && bytes[0] == b'R'
        && bytes[1] == b'I'
        && bytes[2] == b'F'
        && bytes[3] == b'F'
        && bytes[8] == b'W'
        && bytes[9] == b'E'
        && bytes[10] == b'B'
        && bytes[11] == b'P'
    {
        return "image/webp";
    }

    // GIF: GIF87a or GIF89a
    if bytes.len() >= 6
        && bytes[0] == b'G'
        && bytes[1] == b'I'
        && bytes[2] == b'F'
        && ((bytes[3] == b'8' && bytes[4] == b'7' && bytes[5] == b'a')
            || (bytes[3] == b'8' && bytes[4] == b'9' && bytes[5] == b'a'))
    {
        return "image/gif";
    }

    // AVIF: ftyp at 4..8 and avif/avis at 8..12
    if bytes.len() >= 12
        && bytes[4] == b'f'
        && bytes[5] == b't'
        && bytes[6] == b'y'
        && bytes[7] == b'p'
        && ((bytes[8] == b'a' && bytes[9] == b'v' && bytes[10] == b'i' && bytes[11] == b'f')
            || (bytes[8] == b'a' && bytes[9] == b'v' && bytes[10] == b'i' && bytes[11] == b's'))
    {
        return "image/avif";
    }

    "application/octet-stream"
}

/// Maps a MIME type to a file extension.
///
/// Returns the extension without the leading dot.
/// - `image/jpeg` → `"jpg"`
/// - `image/png` → `"png"`
/// - `image/webp` → `"webp"`
/// - `image/gif` → `"gif"`
/// - `image/avif` → `"avif"`
/// - Any other MIME type → `"bin"`
pub fn mime_to_extension(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/avif" => "avif",
        _ => "bin",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_image_mime_detects_known_formats() {
        // JPEG: FF D8 FF
        let jpeg = &[0xFF, 0xD8, 0xFF];
        assert_eq!(sniff_image_mime(jpeg), "image/jpeg");

        // PNG: 89 50 4E 47 0D 0A 1A 0A
        let png = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        assert_eq!(sniff_image_mime(png), "image/png");

        // WebP: RIFF....WEBP (bytes 0..4 = RIFF, bytes 8..12 = WEBP)
        let webp = b"RIFF\x00\x00\x00\x00WEBP";
        assert_eq!(sniff_image_mime(webp), "image/webp");

        // GIF: GIF87a or GIF89a
        let gif87a = b"GIF87a";
        assert_eq!(sniff_image_mime(gif87a), "image/gif");
        let gif89a = b"GIF89a";
        assert_eq!(sniff_image_mime(gif89a), "image/gif");

        // AVIF: ftyp at 4..8, avif/avis at 8..12
        let avif = &[
            0x00, 0x00, 0x00, 0x00, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f',
        ];
        assert_eq!(sniff_image_mime(avif), "image/avif");
        let avis = &[
            0x00, 0x00, 0x00, 0x00, b'f', b't', b'y', b'p', b'a', b'v', b'i', b's',
        ];
        assert_eq!(sniff_image_mime(avis), "image/avif");
    }

    #[test]
    fn sniff_image_mime_unknown_returns_octet_stream() {
        // Empty buffer
        assert_eq!(sniff_image_mime(&[]), "application/octet-stream");

        // Arbitrary bytes
        let arbitrary = b"hello world";
        assert_eq!(sniff_image_mime(arbitrary), "application/octet-stream");

        // Truncated RIFF without WEBP
        let riff_only = b"RIFF\x00\x00\x00\x00";
        assert_eq!(sniff_image_mime(riff_only), "application/octet-stream");

        // Truncated JPEG (only 2 bytes)
        let truncated_jpeg = &[0xFF, 0xD8];
        assert_eq!(sniff_image_mime(truncated_jpeg), "application/octet-stream");

        // Truncated PNG (only 4 bytes)
        let truncated_png = &[0x89, 0x50, 0x4E, 0x47];
        assert_eq!(sniff_image_mime(truncated_png), "application/octet-stream");
    }

    #[test]
    fn mime_to_extension_maps_known_formats() {
        assert_eq!(mime_to_extension("image/jpeg"), "jpg");
        assert_eq!(mime_to_extension("image/png"), "png");
        assert_eq!(mime_to_extension("image/webp"), "webp");
        assert_eq!(mime_to_extension("image/gif"), "gif");
        assert_eq!(mime_to_extension("image/avif"), "avif");
    }

    #[test]
    fn mime_to_extension_unknown_returns_bin() {
        assert_eq!(mime_to_extension("application/octet-stream"), "bin");
        assert_eq!(mime_to_extension("image/unknown"), "bin");
        assert_eq!(mime_to_extension(""), "bin");
        assert_eq!(mime_to_extension("text/html"), "bin");
    }

    #[test]
    fn mime_to_extension_case_sensitive() {
        // Should be exact match, case sensitive
        assert_eq!(mime_to_extension("IMAGE/JPEG"), "bin");
        assert_eq!(mime_to_extension("Image/Jpeg"), "bin");
    }
}
