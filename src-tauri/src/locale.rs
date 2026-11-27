use sys_locale::get_locales;

pub(crate) const DEFAULT_LOCALE: &str = "en-US";
pub(crate) const SUPPORTED_LOCALES: [&str; 5] = ["zh-CN", "zh-TW", "en-US", "ko-KR", "ja-JP"];

pub(crate) fn resolve(stored_locale: Option<&str>) -> String {
    resolve_from(stored_locale, get_locales())
}

pub(crate) fn is_supported(locale: &str) -> bool {
    SUPPORTED_LOCALES.contains(&locale)
}

fn resolve_from<I, S>(stored_locale: Option<&str>, system_locales: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    if let Some(locale) = stored_locale.and_then(normalize) {
        return locale.to_owned();
    }

    system_locales
        .into_iter()
        .find_map(|locale| normalize(locale.as_ref()))
        .unwrap_or(DEFAULT_LOCALE)
        .to_owned()
}

fn normalize(locale: &str) -> Option<&'static str> {
    let locale = locale.trim();
    let mut subtags = locale.split('-');
    let language = subtags.next()?;

    if language.eq_ignore_ascii_case("zh") {
        return Some(if uses_traditional_chinese(subtags) {
            "zh-TW"
        } else {
            "zh-CN"
        });
    }
    if language.eq_ignore_ascii_case("en") {
        return Some("en-US");
    }
    if language.eq_ignore_ascii_case("ko") {
        return Some("ko-KR");
    }
    if language.eq_ignore_ascii_case("ja") {
        return Some("ja-JP");
    }

    None
}

fn uses_traditional_chinese<'a>(subtags: impl Iterator<Item = &'a str>) -> bool {
    let mut script = None;
    let mut traditional_region = false;

    for subtag in subtags {
        if subtag.eq_ignore_ascii_case("hant") {
            script = Some(true);
        } else if subtag.eq_ignore_ascii_case("hans") {
            script = Some(false);
        } else if ["tw", "hk", "mo"]
            .iter()
            .any(|region| subtag.eq_ignore_ascii_case(region))
        {
            traditional_region = true;
        }
    }

    script.unwrap_or(traditional_region)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_chinese_scripts_and_regions() {
        assert_eq!(normalize("zh-CN"), Some("zh-CN"));
        assert_eq!(normalize("zh-Hans-SG"), Some("zh-CN"));
        assert_eq!(normalize("zh"), Some("zh-CN"));
        assert_eq!(normalize("zh-TW"), Some("zh-TW"));
        assert_eq!(normalize("zh-Hant"), Some("zh-TW"));
        assert_eq!(normalize("zh-Hant-HK"), Some("zh-TW"));
        assert_eq!(normalize("zh-HK"), Some("zh-TW"));
        assert_eq!(normalize("zh-Hans-TW"), Some("zh-CN"));
    }

    #[test]
    fn normalizes_other_supported_languages() {
        assert_eq!(normalize("en-GB"), Some("en-US"));
        assert_eq!(normalize("ko"), Some("ko-KR"));
        assert_eq!(normalize("ja-JP-u-ca-japanese"), Some("ja-JP"));
        assert_eq!(normalize("fr-FR"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn resolves_stored_then_system_then_english_fallback() {
        assert_eq!(resolve_from(Some("zh-TW"), ["ja-JP", "en-US"]), "zh-TW");
        assert_eq!(
            resolve_from(None, ["fr-FR", "zh-Hant-HK", "en-US"]),
            "zh-TW"
        );
        assert_eq!(resolve_from(Some("fr-FR"), ["ko-KR"]), "ko-KR");
        assert_eq!(resolve_from(None, ["fr-FR", "de-DE"]), DEFAULT_LOCALE);
        assert_eq!(
            resolve_from(None, std::iter::empty::<&str>()),
            DEFAULT_LOCALE
        );
    }
}
