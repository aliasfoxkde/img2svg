/// JPEG XL codestream (`FF 0A`) or ISOBMFF container signature.
pub fn looks_like_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0x0A]) || (bytes.len() >= 12 && &bytes[4..8] == b"JXL ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_jxl_signatures() {
        assert!(looks_like_jxl(&[0xFF, 0x0A, 0x00]));
        let mut container = vec![0u8; 16];
        container[4..8].copy_from_slice(b"JXL ");
        assert!(looks_like_jxl(&container));
        assert!(!looks_like_jxl(b"\x89PNG"));
    }
}
