use super::{error::StorageError, models::MusicSourceOrigin};
use reqwest::{Client, Url, dns, redirect::Policy};
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::Path,
    sync::Arc,
    time::Duration,
};

pub(crate) const MAX_SCRIPT_BYTES: usize = 9_000_000;
const MAX_URL_CHARS: usize = 2048;
const MAX_FILE_NAME_CHARS: usize = 255;
const MAX_NAME_CHARS: usize = 120;
const MAX_DESCRIPTION_CHARS: usize = 2000;
const MAX_AUTHOR_CHARS: usize = 200;
const MAX_VERSION_CHARS: usize = 80;
const MAX_HOMEPAGE_CHARS: usize = 1000;
const MAX_REDIRECTS: usize = 3;

#[derive(Debug, Clone)]
pub(super) struct PreparedMusicSource {
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub homepage: String,
    pub origin: MusicSourceOrigin,
    pub source_url: Option<String>,
    pub file_name: Option<String>,
    pub script: String,
}

impl PreparedMusicSource {
    pub fn script_bytes(&self) -> usize {
        self.script.len()
    }
}

#[derive(Debug)]
pub(super) struct ScriptMetadata {
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub homepage: String,
}

pub(super) fn prepare_local_import(
    content: String,
    file_name: String,
) -> Result<PreparedMusicSource, StorageError> {
    let file_name = clean_file_name(&file_name)?;
    let fallback_name = Path::new(&file_name)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("音乐源");
    let metadata = parse_metadata(&content, fallback_name)?;
    Ok(PreparedMusicSource {
        name: metadata.name,
        description: metadata.description,
        author: metadata.author,
        version: metadata.version,
        homepage: metadata.homepage,
        origin: MusicSourceOrigin::File,
        source_url: None,
        file_name: Some(file_name),
        script: content,
    })
}

pub(super) async fn prepare_url_import(value: String) -> Result<PreparedMusicSource, StorageError> {
    let url = validate_remote_url(&value)?;
    // Keep the subscribed address. A redirect can point to a specific release or expire.
    let source_url = clean_url(&url)?;
    let client = remote_client()?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|error| StorageError::Network(error.without_url().to_string()))?;
    if !response.status().is_success() {
        return Err(StorageError::Network(format!(
            "下载音乐源返回 HTTP {}",
            response.status()
        )));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_SCRIPT_BYTES as u64)
    {
        return Err(StorageError::InvalidInput(
            "音乐源脚本不能超过 9 MB".to_owned(),
        ));
    }
    let final_url = response.url().clone();
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| StorageError::Network(error.without_url().to_string()))?
    {
        if chunk.len() > MAX_SCRIPT_BYTES.saturating_sub(bytes.len()) {
            return Err(StorageError::InvalidInput(
                "音乐源脚本不能超过 9 MB".to_owned(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    let content = String::from_utf8(bytes)
        .map_err(|_| StorageError::InvalidInput("音乐源脚本必须使用 UTF-8 编码".to_owned()))?;
    let fallback_name = name_from_url(&final_url);
    let metadata = parse_metadata(&content, &fallback_name)?;
    validate_remote_url(final_url.as_str())?;
    Ok(PreparedMusicSource {
        name: metadata.name,
        description: metadata.description,
        author: metadata.author,
        version: metadata.version,
        homepage: metadata.homepage,
        origin: MusicSourceOrigin::Url,
        source_url: Some(source_url),
        file_name: None,
        script: content,
    })
}

pub(super) fn prepare_update(
    name: &str,
    description: &str,
    author: &str,
    version: &str,
    homepage: &str,
) -> Result<ScriptMetadata, StorageError> {
    let name = clean_text(name, "音乐源名称", MAX_NAME_CHARS)?;
    let description = clean_optional_text(description, MAX_DESCRIPTION_CHARS);
    let author = clean_optional_text(author, MAX_AUTHOR_CHARS);
    let version = clean_optional_text(version, MAX_VERSION_CHARS);
    let homepage = clean_optional_text(homepage, MAX_HOMEPAGE_CHARS);
    if !homepage.is_empty() {
        validate_remote_url(&homepage)?;
    }
    Ok(ScriptMetadata {
        name,
        description,
        author,
        version,
        homepage,
    })
}

pub(super) fn parse_metadata(
    script: &str,
    fallback_name: &str,
) -> Result<ScriptMetadata, StorageError> {
    if script.is_empty() {
        return Err(StorageError::InvalidInput("音乐源脚本不能为空".to_owned()));
    }
    if script.len() > MAX_SCRIPT_BYTES {
        return Err(StorageError::InvalidInput(
            "音乐源脚本不能超过 9 MB".to_owned(),
        ));
    }
    let info = script_header(script).ok_or_else(|| {
        StorageError::InvalidInput("无效的音乐源脚本：文件头部缺少 /* ... */ 信息注释".to_owned())
    })?;
    let mut metadata = ScriptMetadata {
        name: String::new(),
        description: String::new(),
        author: String::new(),
        version: String::new(),
        homepage: String::new(),
    };
    for line in info.lines() {
        let Some((key, value)) = metadata_line(line) else {
            continue;
        };
        match key {
            "name" => metadata.name = clean_optional_text(value, MAX_NAME_CHARS),
            "description" => {
                metadata.description = clean_optional_text(value, MAX_DESCRIPTION_CHARS)
            }
            "author" => metadata.author = clean_optional_text(value, MAX_AUTHOR_CHARS),
            "version" => metadata.version = clean_optional_text(value, MAX_VERSION_CHARS),
            "homepage" => {
                let value = clean_optional_text(value, MAX_HOMEPAGE_CHARS);
                metadata.homepage = if value.is_empty() || validate_remote_url(&value).is_ok() {
                    value
                } else {
                    String::new()
                };
            }
            _ => {}
        }
    }
    if metadata.name.is_empty() {
        metadata.name = clean_optional_text(fallback_name, MAX_NAME_CHARS);
    }
    if metadata.name.is_empty() {
        metadata.name = "未命名音乐源".to_owned();
    }
    Ok(metadata)
}

fn script_header(script: &str) -> Option<&str> {
    let script = script.trim_start_matches('\u{feff}').trim_start();
    let body = script.strip_prefix("/*")?;
    let end = body.find("*/")?;
    Some(&body[..end])
}

fn metadata_line(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();
    let line = line.strip_prefix('*')?.trim_start();
    let line = line.strip_prefix('@')?;
    let separator = line.find(char::is_whitespace)?;
    let (key, value) = line.split_at(separator);
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Some((key, value))
}

fn name_from_url(url: &Url) -> String {
    url.path_segments()
        .and_then(|mut segments| segments.rfind(|segment| !segment.is_empty()))
        .map(|segment| {
            let decoded = urlencoding::decode(segment)
                .map(|value| value.into_owned())
                .unwrap_or_else(|_| segment.to_owned());
            Path::new(&decoded)
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("音乐源")
                .to_owned()
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| url.host_str().unwrap_or("音乐源").to_owned())
}

pub(super) fn clean_file_name(value: &str) -> Result<String, StorageError> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > MAX_FILE_NAME_CHARS
        || value.contains('/')
        || value.contains('\\')
        || value.chars().any(char::is_control)
    {
        return Err(StorageError::InvalidInput(
            "本地音乐源文件名无效".to_owned(),
        ));
    }
    Ok(value.to_owned())
}

fn clean_text(value: &str, field: &str, max_chars: usize) -> Result<String, StorageError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(StorageError::InvalidInput(format!("{field}不能为空")));
    }
    if value.chars().count() > max_chars {
        return Err(StorageError::InvalidInput(format!(
            "{field}不能超过 {max_chars} 个字符"
        )));
    }
    Ok(value.to_owned())
}

fn clean_optional_text(value: &str, max_chars: usize) -> String {
    value
        .trim()
        .chars()
        .filter(|character| !character.is_control() || *character == '\n')
        .take(max_chars)
        .collect()
}

pub(crate) fn validate_remote_url(value: &str) -> Result<Url, StorageError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > MAX_URL_CHARS {
        return Err(StorageError::InvalidInput(
            "音乐源 URL 不能为空且不能超过 2048 个字符".to_owned(),
        ));
    }
    let mut url = Url::parse(value)
        .map_err(|_| StorageError::InvalidInput("音乐源 URL 格式无效".to_owned()))?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(StorageError::InvalidInput(
            "音乐源 URL 仅支持不含账号信息的 HTTP 或 HTTPS 地址".to_owned(),
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| StorageError::InvalidInput("音乐源 URL 缺少主机名".to_owned()))?;
    if is_private_host(host) {
        return Err(StorageError::InvalidInput(
            "音乐源 URL 不能指向本机或私有网络地址".to_owned(),
        ));
    }
    url.set_fragment(None);
    Ok(url)
}

fn clean_url(url: &Url) -> Result<String, StorageError> {
    validate_remote_url(url.as_str())?;
    let value = url.as_str();
    if value.chars().count() > MAX_URL_CHARS {
        return Err(StorageError::InvalidInput(
            "重定向后的音乐源 URL 超过 2048 个字符".to_owned(),
        ));
    }
    Ok(value.to_owned())
}

pub(crate) fn is_private_host(host: &str) -> bool {
    let normalized = host.trim_matches(['[', ']']).to_ascii_lowercase();
    let normalized = normalized.trim_end_matches('.');
    if normalized == "localhost" || normalized.ends_with(".localhost") {
        return true;
    }
    normalized
        .parse::<IpAddr>()
        .map(is_private_ip)
        .unwrap_or(false)
}

pub(crate) fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_private_ipv4(ip),
        IpAddr::V6(ip) => is_private_ipv6(ip),
    }
}

fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || first == 10
        || (first == 172 && (16..=31).contains(&second))
        || (first == 192 && second == 168)
        || (first == 100 && (64..=127).contains(&second))
}

fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(ip) = ip.to_ipv4_mapped() {
        return is_private_ipv4(ip);
    }
    let segments = ip.segments();
    ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80
}

// Filter the addresses used by the connection, including each redirect.
pub(crate) struct DownloadResolver;

impl dns::Resolve for DownloadResolver {
    fn resolve(&self, name: dns::Name) -> dns::Resolving {
        Box::pin(async move {
            let addresses = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|addr| !is_private_ip(addr.ip()))
                .collect::<Vec<_>>();
            Ok(Box::new(addresses.into_iter()) as dns::Addrs)
        })
    }
}

fn remote_client() -> Result<Client, StorageError> {
    Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(DownloadResolver))
        .user_agent("StrMusic/0.1")
        .timeout(Duration::from_secs(15))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS
                || validate_remote_url(attempt.url().as_str()).is_err()
                || (attempt.url().scheme() == "http"
                    && attempt.previous().iter().any(|url| url.scheme() == "https"))
            {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| StorageError::Network(error.without_url().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lx_script_metadata() {
        let script = "/*!\n * @name 示例音乐源\n * @description 用于测试\n * @author Alice\n * @version 1.2.0\n * @homepage https://example.com/source\n */\nconsole.log('source');";
        let metadata = parse_metadata(script, "fallback").expect("metadata");
        assert_eq!(metadata.name, "示例音乐源");
        assert_eq!(metadata.description, "用于测试");
        assert_eq!(metadata.author, "Alice");
        assert_eq!(metadata.version, "1.2.0");
        assert_eq!(metadata.homepage, "https://example.com/source");
    }

    #[test]
    fn imports_file_with_fallback_name() {
        let prepared = prepare_local_import(
            "/*\n * @version 1.0.0\n */\nconsole.log('source');".to_owned(),
            "sample-source.js".to_owned(),
        )
        .expect("prepare import");
        assert_eq!(prepared.name, "sample-source");
        assert_eq!(prepared.origin, MusicSourceOrigin::File);
        assert_eq!(prepared.file_name.as_deref(), Some("sample-source.js"));
        assert!(prepared.script_bytes() > 0);
    }

    #[test]
    fn rejects_scripts_without_metadata_header() {
        let error = prepare_local_import("console.log('source');".to_owned(), "bad.js".to_owned())
            .expect_err("missing header");
        assert!(error.to_string().contains("信息注释"));
    }

    #[test]
    fn validates_remote_source_urls() {
        assert!(validate_remote_url("https://example.com/source.js").is_ok());
        assert!(validate_remote_url("http://localhost/source.js").is_err());
        assert!(validate_remote_url("http://localhost./source.js").is_err());
        assert!(validate_remote_url("http://127.0.0.1/source.js").is_err());
        assert!(validate_remote_url("http://127.1/source.js").is_err());
        assert!(validate_remote_url("http://2130706433/source.js").is_err());
        assert!(validate_remote_url("http://[::1]/source.js").is_err());
        assert!(validate_remote_url("http://[::ffff:127.0.0.1]/source.js").is_err());
        assert!(validate_remote_url("http://10.0.0.2/source.js").is_err());
        assert!(validate_remote_url("file:///tmp/source.js").is_err());
    }
}
