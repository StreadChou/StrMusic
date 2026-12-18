use super::{Credentials, Result, SourceConfig};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    path::Path,
};

// v1 used a user-entered passphrase. Its ciphertext must never be treated as a device key.
const VERSION: u8 = 2;
const KEY_ERROR: &str = "无法访问本机同步密钥，请检查应用数据目录权限";
const RENEW: &str = "请更新同步源授权";

fn key(path: &Path, create: bool) -> Result<LessSafeKey> {
    let mut bytes = [0; 32];
    if create && !path.try_exists().map_err(|_| KEY_ERROR)? {
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| KEY_ERROR)?;
        // Publish a complete key once, including when two app processes start together.
        let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or(KEY_ERROR)?)
            .map_err(|_| KEY_ERROR)?;
        temp.write_all(&bytes)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|_| KEY_ERROR)?;
        if let Err(error) = temp.persist_noclobber(path)
            && error.error.kind() != ErrorKind::AlreadyExists
        {
            return Err(KEY_ERROR.into());
        }
    }
    let mut file = File::open(path).map_err(|_| KEY_ERROR)?;
    if file.metadata().map_err(|_| KEY_ERROR)?.len() != 32 {
        return Err(KEY_ERROR.into());
    }
    file.read_exact(&mut bytes).map_err(|_| KEY_ERROR)?;
    let key = UnboundKey::new(&AES_256_GCM, &bytes).map_err(|_| KEY_ERROR)?;
    Ok(LessSafeKey::new(key))
}

fn context(id: &str, config: &SourceConfig) -> Result<Aad<Vec<u8>>> {
    Ok(Aad::from(
        serde_json::to_vec(&(id, config)).map_err(|_| RENEW)?,
    ))
}

pub fn seal(
    path: &Path,
    id: &str,
    config: &SourceConfig,
    credentials: &Credentials,
) -> Result<Vec<u8>> {
    let mut data = serde_json::to_vec(credentials).map_err(|_| KEY_ERROR)?;
    let mut nonce = [0; 12];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| KEY_ERROR)?;
    key(path, true)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            context(id, config)?,
            &mut data,
        )
        .map_err(|_| KEY_ERROR)?;
    Ok([&[VERSION][..], &nonce, &data].concat())
}

pub fn open(
    path: &Path,
    id: &str,
    config: &SourceConfig,
    mut data: Vec<u8>,
) -> Result<Credentials> {
    if data.len() < 13 + AES_256_GCM.tag_len() || data[0] != VERSION {
        return Err(RENEW.into());
    }
    let (header, cipher) = data.split_at_mut(13);
    let nonce = Nonce::try_assume_unique_for_key(&header[1..]).map_err(|_| RENEW)?;
    let clear = key(path, false)?
        .open_in_place(nonce, context(id, config)?, cipher)
        .map_err(|_| RENEW)?;
    serde_json::from_slice(clear).map_err(|_| RENEW.into())
}
