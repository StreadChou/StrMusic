mod s3;
mod webdav;

pub(super) use webdav::{BrowseRequest, Directory, browse, directory_url, prepare_directory};

use super::{Credentials, Kind, SourceConfig, model::*};
use async_trait::async_trait;
use reqwest::{Client, RequestBuilder, Response, Url};
use std::{collections::BTreeMap, time::Duration};

pub type Files = BTreeMap<String, String>;
pub const PREFIX: &str = "strmusic-v1-";
const NETWORK: &str = "同步源连接失败，请检查网络、服务地址和证书";
const API_ERROR: &str = "同步源返回了无效数据，请检查目录和授权范围";
const MAX_LIST: usize = 8 * 1024 * 1024;
const MAX_FILES: usize = 20000;

#[async_trait]
pub trait Remote: Send + Sync {
    async fn list(&self) -> Result<Files>;
    async fn read(&self, key: &str, limit: usize) -> Result<Vec<u8>>;
    async fn write(&self, name: &str, data: Vec<u8>) -> Result<()>;
}

fn client_builder() -> reqwest::ClientBuilder {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(75))
}

fn client() -> Result<Client> {
    client_builder().build().map_err(|_| NETWORK.into())
}

pub(super) fn connect(config: &SourceConfig, credentials: &Credentials) -> Result<Box<dyn Remote>> {
    let client = client()?;
    match config.kind {
        Kind::Webdav => Ok(Box::new(webdav::Dav::new(client, config, credentials)?)),
        Kind::S3 => s3::connect(client, config, credentials),
    }
}

pub(super) fn endpoint(value: &str) -> Result<Url> {
    let url = crate::storage::validate_remote_url(value)
        .map_err(|_| "请填写有效的公网 HTTPS 服务地址")?;
    if url.scheme() != "https" || url.query().is_some() || value.contains('#') {
        return Err("服务地址需为 HTTPS，且不含查询参数或片段".into());
    }
    Ok(url)
}

fn insert(files: &mut Files, name: &str, key: &str) -> Result<()> {
    if !name.starts_with(PREFIX) {
        return Ok(());
    }
    if files.len() >= MAX_FILES
        || name.len() > 240
        || key.is_empty()
        || key.len() > 500
        || files.insert(name.into(), key.into()).is_some()
    {
        return Err("同步目录文件重复或过多，请检查同步源目录".into());
    }
    Ok(())
}

async fn request(req: RequestBuilder) -> Result<Response> {
    let res = req.send().await.map_err(|_| NETWORK)?;
    checked(res)
}

fn checked(res: Response) -> Result<Response> {
    match res.status().as_u16() {
        200..=299 => Ok(res),
        401 | 403 => Err("同步源拒绝访问，请更新授权或检查读写权限".into()),
        404 => Err("同步目录或文件不存在，请检查配置".into()),
        429 => Err("请求过于频繁，请稍后再试".into()),
        code => Err(format!("同步请求失败（HTTP {code}）")),
    }
}

async fn bounded(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err("同步文件过大".into());
    }
    while let Some(chunk) = response.chunk().await.map_err(|_| NETWORK)? {
        if bytes.len() + chunk.len() > limit {
            return Err("同步文件过大".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
