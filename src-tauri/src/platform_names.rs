use std::collections::BTreeMap;

pub const MAX_PLATFORM_NAME_LENGTH: usize = 24;

const PLATFORMS: [(&str, &str, &str); 5] = [
    ("kw", "小莪音乐", "酷我音乐"),
    ("kg", "小枸音乐", "酷狗音乐"),
    ("tx", "ICQ音乐", "QQ音乐"),
    ("wy", "某某云音乐", "网易云音乐"),
    ("mg", "小沽音乐", "咪咕音乐"),
];

pub fn default_display_names() -> BTreeMap<String, String> {
    PLATFORMS
        .into_iter()
        .map(|(id, display_name, _)| (id.to_owned(), display_name.to_owned()))
        .collect()
}

pub fn default_display_name(platform_id: &str) -> Option<&'static str> {
    PLATFORMS
        .into_iter()
        .find_map(|(id, display_name, _)| (id == platform_id).then_some(display_name))
}

pub fn normalize_platform_name(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > MAX_PLATFORM_NAME_LENGTH
        || value.chars().any(char::is_control)
    {
        return None;
    }
    Some(value.to_owned())
}
