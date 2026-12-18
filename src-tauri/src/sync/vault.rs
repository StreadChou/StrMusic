use super::{Credentials, Result, SourceConfig};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use std::num::NonZeroU32;

const ERROR: &str = "无法解锁，请检查本机口令或更新授权";

fn key(password: &str, salt: &[u8]) -> Result<LessSafeKey> {
    if !(8..=512).contains(&password.chars().count()) {
        return Err("口令需为 8 至 512 个字符".into());
    }
    let mut bytes = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(600_000).ok_or(ERROR)?,
        salt,
        password.as_bytes(),
        &mut bytes,
    );
    let key = UnboundKey::new(&AES_256_GCM, &bytes).map_err(|_| ERROR)?;
    Ok(LessSafeKey::new(key))
}

fn context(id: &str, config: &SourceConfig) -> Result<Aad<Vec<u8>>> {
    Ok(Aad::from(
        serde_json::to_vec(&(id, config)).map_err(|_| ERROR)?,
    ))
}

pub fn seal(
    id: &str,
    config: &SourceConfig,
    password: &str,
    credentials: &Credentials,
) -> Result<Vec<u8>> {
    let mut data = serde_json::to_vec(credentials).map_err(|_| ERROR)?;
    let mut header = [0; 29];
    header[0] = 1;
    SystemRandom::new()
        .fill(&mut header[1..])
        .map_err(|_| ERROR)?;
    let nonce = Nonce::try_assume_unique_for_key(&header[17..]).map_err(|_| ERROR)?;
    key(password, &header[1..17])?
        .seal_in_place_append_tag(nonce, context(id, config)?, &mut data)
        .map_err(|_| ERROR)?;
    Ok([&header[..], &data].concat())
}

pub fn open(
    id: &str,
    config: &SourceConfig,
    password: &str,
    mut data: Vec<u8>,
) -> Result<Credentials> {
    // Older local vaults can include extra fields. Keep IPC credentials strict.
    #[derive(serde::Deserialize)]
    struct SavedCredentials {
        secret: String,
    }
    if data.len() < 29 + AES_256_GCM.tag_len() || data[0] != 1 {
        return Err(ERROR.into());
    }
    let (header, cipher) = data.split_at_mut(29);
    let nonce = Nonce::try_assume_unique_for_key(&header[17..]).map_err(|_| ERROR)?;
    let clear = key(password, &header[1..17])?
        .open_in_place(nonce, context(id, config)?, cipher)
        .map_err(|_| ERROR)?;
    let stored: SavedCredentials = serde_json::from_slice(clear).map_err(|_| ERROR)?;
    Ok(Credentials {
        secret: stored.secret,
    })
}
