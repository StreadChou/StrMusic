use super::{
    error::StorageError,
    models::{AppSettings, LyricSettings, UpdateAppSettingsRequest, WindowControlStyle},
};
use crate::locale;
use crate::platform_names::{default_display_names, normalize_platform_name};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeMap;

const LOCALE_KEY: &str = "general.locale";
const PLATFORM_NAMES_KEY: &str = "platforms.display_names";
const WINDOW_CONTROL_STYLE_KEY: &str = "general.window_control_style";
const LYRICS_KEY: &str = "lyrics.settings";

pub(super) fn load(connection: &Connection) -> Result<AppSettings, StorageError> {
    let stored_locale = connection
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            [LOCALE_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()?;

    let stored_locale = stored_locale.and_then(|raw| match serde_json::from_str::<String>(&raw) {
        Ok(locale) if locale::is_supported(&locale) => Some(locale),
        Ok(_) => {
            eprintln!("ignoring unsupported app locale in settings");
            None
        }
        Err(error) => {
            eprintln!("ignoring invalid app locale in settings: {error}");
            None
        }
    });

    Ok(AppSettings {
        locale: locale::resolve(stored_locale.as_deref()),
        platform_names: load_platform_names(connection)?,
        window_control_style: load_window_control_style(connection)?,
        lyrics: load_lyrics(connection)?,
    })
}

fn load_lyrics(connection: &Connection) -> Result<LyricSettings, StorageError> {
    let stored = connection
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            [LYRICS_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(raw) = stored else {
        return Ok(LyricSettings::default());
    };
    match serde_json::from_str::<LyricSettings>(&raw) {
        Ok(settings) => Ok(settings),
        Err(error) => {
            eprintln!("ignoring invalid lyric settings: {error}");
            Ok(LyricSettings::default())
        }
    }
}

fn load_window_control_style(
    connection: &Connection,
) -> Result<Option<WindowControlStyle>, StorageError> {
    let stored_style = connection
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            [WINDOW_CONTROL_STYLE_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(raw_style) = stored_style else {
        return Ok(None);
    };
    match serde_json::from_str::<Option<WindowControlStyle>>(&raw_style) {
        Ok(style) => Ok(style),
        Err(error) => {
            eprintln!("ignoring invalid window control style in settings: {error}");
            Ok(None)
        }
    }
}

fn load_platform_names(connection: &Connection) -> Result<BTreeMap<String, String>, StorageError> {
    let mut names = default_display_names();
    let stored_names = connection
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            [PLATFORM_NAMES_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()?;

    let Some(stored_names) = stored_names else {
        return Ok(names);
    };
    let stored_names = match serde_json::from_str::<BTreeMap<String, String>>(&stored_names) {
        Ok(stored_names) => stored_names,
        Err(error) => {
            eprintln!("ignoring invalid platform display names in settings: {error}");
            return Ok(names);
        }
    };

    for (platform_id, value) in stored_names {
        let Some(current_name) = names.get_mut(&platform_id) else {
            eprintln!("ignoring unknown platform in display name settings");
            continue;
        };
        match normalize_platform_name(&value) {
            Some(name) => *current_name = name,
            None => eprintln!("ignoring invalid display name for platform {platform_id}"),
        }
    }
    Ok(names)
}

pub(super) fn update(
    connection: &Connection,
    request: UpdateAppSettingsRequest,
) -> Result<AppSettings, StorageError> {
    let locale = if let Some(locale) = request.locale {
        let locale = locale.trim();
        if !locale::is_supported(locale) {
            return Err(StorageError::InvalidInput(format!(
                "不支持的语言设置「{locale}」"
            )));
        }
        Some(locale.to_owned())
    } else {
        None
    };
    let platform_names = request
        .platform_names
        .map(|requested| update_platform_names(connection, requested))
        .transpose()?;
    let window_control_style = request.window_control_style;
    let lyrics = request.lyrics;

    if locale.is_some()
        || platform_names.is_some()
        || window_control_style.is_some()
        || lyrics.is_some()
    {
        let transaction = connection.unchecked_transaction()?;
        if let Some(locale) = locale {
            let value_json = serde_json::to_string(&locale)
                .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
            transaction.execute(
                "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![LOCALE_KEY, value_json],
            )?;
        }
        if let Some(platform_names) = platform_names {
            let value_json = serde_json::to_string(&platform_names)
                .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
            transaction.execute(
                "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![PLATFORM_NAMES_KEY, value_json],
            )?;
        }
        if let Some(window_control_style) = window_control_style {
            let value_json = serde_json::to_string(&window_control_style)
                .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
            transaction.execute(
                "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![WINDOW_CONTROL_STYLE_KEY, value_json],
            )?;
        }
        if let Some(lyrics) = lyrics {
            let value_json = serde_json::to_string(&lyrics)
                .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
            transaction.execute(
                "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![LYRICS_KEY, value_json],
            )?;
        }
        transaction.commit()?;
    }

    load(connection)
}

fn update_platform_names(
    connection: &Connection,
    requested: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, StorageError> {
    let mut names = load_platform_names(connection)?;
    for (platform_id, value) in requested {
        let Some(current_name) = names.get_mut(&platform_id) else {
            return Err(StorageError::InvalidInput(format!(
                "未知的音乐平台「{platform_id}」"
            )));
        };
        let Some(name) = normalize_platform_name(&value) else {
            return Err(StorageError::InvalidInput(format!(
                "平台「{platform_id}」的显示名称不能为空、不能包含控制字符，且最多 24 个字符"
            )));
        };
        *current_name = name;
    }
    Ok(names)
}
