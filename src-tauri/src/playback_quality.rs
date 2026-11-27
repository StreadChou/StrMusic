pub(crate) const DEFAULT_PLAYBACK_QUALITY: &str = "320k";
pub(crate) const ALLOWED_QUALITIES: [&str; 4] = ["320k", "128k", "flac", "flac24bit"];
pub(crate) const DEFAULT_QUALITY_PRIORITY: [&str; 4] = ["320k", "128k", "flac", "flac24bit"];

pub(crate) fn normalize_quality_priority(
    values: impl IntoIterator<Item = String>,
) -> Result<Vec<String>, String> {
    let mut normalized = Vec::new();
    for value in values {
        let quality = value.trim().to_ascii_lowercase();
        if !ALLOWED_QUALITIES.contains(&quality.as_str()) {
            return Err(format!("不支持的播放音质：{value}"));
        }
        if normalized.iter().any(|item| item == &quality) {
            return Err(format!("播放音质「{quality}」重复"));
        }
        normalized.push(quality);
    }

    for quality in DEFAULT_QUALITY_PRIORITY {
        if !normalized.iter().any(|item| item == quality) {
            normalized.push(quality.to_owned());
        }
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_and_preserves_quality_priority() {
        assert_eq!(
            normalize_quality_priority(["320k".to_owned(), "flac".to_owned()])
                .expect("valid priority"),
            vec!["320k", "flac", "128k", "flac24bit"]
        );
    }

    #[test]
    fn rejects_duplicate_or_unknown_quality() {
        assert!(normalize_quality_priority(["320k".to_owned(), "320k".to_owned()]).is_err());
        assert!(normalize_quality_priority(["lossless".to_owned()]).is_err());
    }

    #[test]
    fn uses_the_expected_default_priority() {
        let expected = DEFAULT_QUALITY_PRIORITY.map(str::to_owned).to_vec();
        assert_eq!(
            normalize_quality_priority(Vec::<String>::new()).expect("default priority"),
            expected
        );
    }
}
