use super::error::StorageError;
use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;

const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct FileStore {
    root: PathBuf,
}

impl FileStore {
    pub fn new(root: PathBuf) -> Result<Self, StorageError> {
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub fn write_bytes(
        &self,
        namespace: &str,
        key: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, StorageError> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err(StorageError::InvalidInput(
                "文件大小不能超过 64 MB".to_owned(),
            ));
        }
        let path = self.path(namespace, key)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, &path)?;
        Ok(path)
    }

    pub fn read_bytes(&self, namespace: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let path = self.path(namespace, key)?;
        if let Ok(metadata) = std::fs::metadata(&path)
            && metadata.len() > MAX_FILE_BYTES as u64
        {
            return Err(StorageError::InvalidInput(
                "文件大小不能超过 64 MB".to_owned(),
            ));
        }
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    #[allow(dead_code)]
    pub fn write_json<T: Serialize>(
        &self,
        namespace: &str,
        key: &str,
        value: &T,
    ) -> Result<PathBuf, StorageError> {
        let bytes = serde_json::to_vec_pretty(value)
            .map_err(|error| StorageError::InvalidInput(error.to_string()))?;
        self.write_bytes(namespace, key, &bytes)
    }

    #[allow(dead_code)]
    pub fn read_json<T: DeserializeOwned>(
        &self,
        namespace: &str,
        key: &str,
    ) -> Result<Option<T>, StorageError> {
        let Some(bytes) = self.read_bytes(namespace, key)? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| StorageError::InvalidInput(error.to_string()))
    }

    pub fn delete(&self, namespace: &str, key: &str) -> Result<bool, StorageError> {
        let path = self.path(namespace, key)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn path(&self, namespace: &str, key: &str) -> Result<PathBuf, StorageError> {
        validate_segment(namespace)?;
        validate_segment(key)?;
        Ok(self.root.join(namespace).join(key))
    }
}

fn validate_segment(value: &str) -> Result<(), StorageError> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(StorageError::InvalidInput(
            "文件名包含非法路径片段".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "strmusic-file-store-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        ))
    }

    #[test]
    fn writes_and_reads_json_without_path_escape() {
        let root = temporary_root();
        let store = FileStore::new(root.clone()).expect("store");
        let value = serde_json::json!({ "name": "demo" });
        store
            .write_json("settings", "demo.json", &value)
            .expect("write");
        assert_eq!(
            store
                .read_json::<serde_json::Value>("settings", "demo.json")
                .expect("read"),
            Some(value)
        );
        assert!(store.write_bytes("../outside", "x", b"blocked").is_err());
        std::fs::remove_dir_all(root).expect("cleanup");
    }
}
