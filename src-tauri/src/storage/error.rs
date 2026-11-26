use std::{fmt, io};

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    Sqlite(rusqlite::Error),
    Network(String),
    InvalidInput(String),
    LockPoisoned,
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "文件存储失败: {error}"),
            Self::Sqlite(error) => write!(formatter, "SQLite 操作失败: {error}"),
            Self::Network(message) => write!(formatter, "网络请求失败: {message}"),
            Self::InvalidInput(message) => write!(formatter, "存储参数无效: {message}"),
            Self::LockPoisoned => formatter.write_str("存储连接状态异常"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}
