use super::{
    error::StorageError,
    models::{AppSettings, UpdateAppSettingsRequest},
};
use crate::locale;
use rusqlite::{Connection, OptionalExtension, params};

const LOCALE_KEY: &str = "general.locale";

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
    })
}

pub(super) fn update(
    connection: &Connection,
    request: UpdateAppSettingsRequest,
) -> Result<AppSettings, StorageError> {
    if let Some(locale) = request.locale {
        let locale = locale.trim();
        if !locale::is_supported(locale) {
            return Err(StorageError::InvalidInput(format!(
                "不支持的语言设置「{locale}」"
            )));
        }
        let value_json = serde_json::to_string(locale)
            .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
        let transaction = connection.unchecked_transaction()?;
        transaction.execute(
            "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![LOCALE_KEY, value_json],
        )?;
        transaction.commit()?;
    }

    load(connection)
}
