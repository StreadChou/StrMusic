use super::*;
use crate::storage::{is_private_host, is_private_ip};
use reqwest::{Method, StatusCode, dns, header};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::Arc};

const INVALID_PATH: &str = "请选择有效的 WebDAV 目录，文件夹名称不能是 .、.. 或包含路径分隔符";
const INVALID_LIST: &str = "WebDAV 返回的目录与请求不匹配，请检查服务地址";
const CREATE_FAILED: &str =
    "无法新建文件夹（HTTP 405）。请进入可写的挂载目录，若文件夹已存在，请直接选择它。";
const MAX_REDIRECTS: usize = 5;
const PROXY_HINT: &str = "使用 OpenList 时，可将对应存储的 WebDAV 策略改为「本地代理」。";

// Filter the actual connection addresses so a second DNS lookup cannot bypass validation.
struct DownloadResolver;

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

fn download_url(base: &Url, location: &str) -> Option<Url> {
    let location = location.trim();
    if location.is_empty() || location.chars().any(char::is_control) {
        return None;
    }
    let url = base.join(location).ok()?;
    // The configured endpoint is HTTPS. Preserve that scheme on every hop, including relative URLs.
    if url.scheme() != base.scheme()
        || is_private_host(url.host_str()?)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.as_str().len() > 16 * 1024
    {
        return None;
    }
    Some(url)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrowseRequest {
    config: SourceConfig,
    credentials: Credentials,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Directory {
    folders: Vec<String>,
    has_library: bool,
}

pub(crate) async fn browse(request: BrowseRequest) -> Result<Directory> {
    let BrowseRequest {
        config,
        credentials,
    } = request;
    if config.kind != Kind::Webdav || config.folder.is_empty() {
        return Err(INVALID_PATH.into());
    }
    config.validate(&credentials)?;
    let listing = Dav::new(client()?, &config, &credentials)?
        .directory()
        .await?;
    Ok(Directory {
        folders: listing.folders.into_iter().collect(),
        has_library: listing.files.keys().any(|name| name.ends_with(".commit")),
    })
}

pub(crate) async fn prepare_directory(config: &SourceConfig, auth: &Credentials) -> Result<()> {
    if config.kind != Kind::Webdav || matches!(config.folder.as_str(), "" | "/") {
        return Err(INVALID_PATH.into());
    }
    Dav::new(client()?, config, auth)?.create().await
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
}

pub(crate) fn directory_url(address: &str, folder: &str) -> Result<Url> {
    // Old sources stored the parent address and implicitly appended this directory.
    let folder = if folder.is_empty() {
        "/StrMusic-v1"
    } else {
        folder
    };
    let mut url = endpoint(address)?;
    if folder.len() > 4096 || !folder.starts_with('/') {
        return Err(INVALID_PATH.into());
    }
    let mut segments = url.path_segments_mut().map_err(|_| INVALID_PATH)?;
    segments.pop_if_empty();
    if folder != "/" {
        for name in folder[1..].split('/') {
            if !valid_name(name) {
                return Err(INVALID_PATH.into());
            }
            segments.push(name);
        }
    }
    segments.push("");
    drop(segments);
    Ok(url)
}

pub(super) struct Dav {
    client: Client,
    downloads: Client,
    url: Url,
    account: String,
    password: String,
}

impl Dav {
    pub(super) fn new(client: Client, config: &SourceConfig, auth: &Credentials) -> Result<Self> {
        Ok(Self {
            client,
            downloads: client_builder()
                .no_proxy()
                .dns_resolver(Arc::new(DownloadResolver))
                .build()
                .map_err(|_| NETWORK)?,
            url: directory_url(&config.endpoint, &config.folder)?,
            account: config.account.clone(),
            password: auth.secret.clone(),
        })
    }

    #[cfg(test)]
    pub(super) fn for_test(client: Client, url: Url) -> Self {
        Self {
            downloads: client.clone(),
            client,
            url,
            account: "test".into(),
            password: "test".into(),
        }
    }

    fn request(&self, method: Method, name: &str) -> Result<RequestBuilder> {
        let mut url = self.url.clone();
        if !name.is_empty() {
            if !name.starts_with(PREFIX) || !valid_name(name) {
                return Err(INVALID_PATH.into());
            }
            url.path_segments_mut()
                .map_err(|_| INVALID_PATH)?
                .pop_if_empty()
                .push(name);
        }
        Ok(self
            .client
            .request(method, url)
            .basic_auth(&self.account, Some(&self.password)))
    }

    async fn directory(&self) -> Result<Listing> {
        let res = self
            .request(Method::from_bytes(b"PROPFIND").map_err(|_| NETWORK)?, "")?
            .header("Depth", "1")
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(r#"<propfind xmlns="DAV:"><prop><resourcetype/></prop></propfind>"#)
            .send()
            .await
            .map_err(|_| NETWORK)?;
        match res.status() {
            StatusCode::MULTI_STATUS => parse_listing(&self.url, &bounded(res, MAX_LIST).await?),
            StatusCode::UNAUTHORIZED => {
                Err("WebDAV 登录失败，请检查用户名和应用密码（HTTP 401）".into())
            }
            StatusCode::FORBIDDEN => Err("请检查 WebDAV 读取权限（HTTP 403）".into()),
            StatusCode::NOT_FOUND => {
                Err("WebDAV 目录不存在，请检查服务地址或重新选择目录（HTTP 404）".into())
            }
            StatusCode::METHOD_NOT_ALLOWED => Err(
                "WebDAV 目录读取失败（HTTP 405），请检查服务地址及反向代理是否允许 PROPFIND".into(),
            ),
            status => Err(format!(
                "WebDAV 目录读取失败（HTTP {status}），请检查服务地址"
            )),
        }
    }

    async fn create(&self) -> Result<()> {
        let res = self
            .request(Method::from_bytes(b"MKCOL").map_err(|_| NETWORK)?, "")?
            .send()
            .await
            .map_err(|_| NETWORK)?;
        match res.status() {
            StatusCode::METHOD_NOT_ALLOWED => Err(CREATE_FAILED.into()),
            StatusCode::FORBIDDEN => {
                Err("创建文件夹被拒绝（HTTP 403），请检查 WebDAV 管理及创建目录权限".into())
            }
            StatusCode::CONFLICT => Err("上级目录不存在（HTTP 409），请重新选择目录".into()),
            status if status.is_success() => self.list().await.map(|_| ()),
            status => Err(format!("WebDAV 新建文件夹失败（HTTP {status}）")),
        }
    }
}

#[derive(Deserialize)]
struct MultiStatus {
    response: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    href: String,
    status: Option<String>,
    #[serde(default)]
    propstat: Vec<PropStat>,
}
#[derive(Deserialize)]
struct PropStat {
    status: Option<String>,
    prop: Option<Properties>,
}
#[derive(Deserialize)]
struct Properties {
    resourcetype: Option<ResourceType>,
}
#[derive(Deserialize)]
struct ResourceType {
    collection: Option<serde::de::IgnoredAny>,
}

impl Entry {
    fn is_folder(&self) -> bool {
        self.propstat
            .iter()
            .filter(|stat| stat.status.as_ref().is_none_or(|s| s.contains(" 200 ")))
            .find_map(|stat| stat.prop.as_ref()?.resourcetype.as_ref())
            .map(|kind| kind.collection.is_some())
            .unwrap_or_else(|| self.href.ends_with('/'))
    }
}

struct Listing {
    folders: BTreeSet<String>,
    files: Files,
}

fn decoded_path(url: &Url) -> Result<String> {
    let mut result = String::new();
    for part in url.path().trim_end_matches('/').split('/').skip(1) {
        let name = urlencoding::decode(part).map_err(|_| INVALID_LIST)?;
        if !valid_name(&name) {
            return Err(INVALID_LIST.into());
        }
        result.push('/');
        result.push_str(&name);
    }
    Ok(result)
}

fn parse_listing(base: &Url, bytes: &[u8]) -> Result<Listing> {
    let listing: MultiStatus =
        quick_xml::de::from_reader(bytes).map_err(|_| "WebDAV 目录格式错误")?;
    let parent = decoded_path(base)?;
    let mut files = Files::new();
    let mut folders = BTreeSet::new();
    let mut directory_seen = false;
    for entry in listing.response {
        if entry.status.as_ref().is_some_and(|s| !s.contains(" 200 ")) {
            return Err("WebDAV 返回了不完整的目录".into());
        }
        let url = base.join(&entry.href).map_err(|_| INVALID_LIST)?;
        if url.origin() != base.origin() || url.query().is_some() || url.fragment().is_some() {
            return Err(INVALID_LIST.into());
        }
        let path = decoded_path(&url)?;
        if path == parent {
            directory_seen = true;
            continue;
        }
        let (prefix, name) = path.rsplit_once('/').ok_or(INVALID_LIST)?;
        if prefix != parent {
            return Err(INVALID_LIST.into());
        }
        if entry.is_folder() {
            folders.insert(name.to_owned());
        } else {
            insert(&mut files, name, name)?;
        }
    }
    if !directory_seen {
        return Err(INVALID_LIST.into());
    }
    Ok(Listing { folders, files })
}

#[async_trait]
impl Remote for Dav {
    async fn list(&self) -> Result<Files> {
        let files = self.directory().await?.files;
        if files.len() >= 749 {
            return Err("WebDAV 目录可能被分页截断，已暂停同步，请改用新的同步目录".into());
        }
        Ok(files)
    }
    async fn read(&self, key: &str, limit: usize) -> Result<Vec<u8>> {
        let mut res = self
            .request(Method::GET, key)?
            .send()
            .await
            .map_err(|_| NETWORK)?;
        let mut redirects = 0;
        while matches!(res.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            if redirects == MAX_REDIRECTS {
                return Err(format!(
                    "WebDAV 文件下载跳转次数过多，请检查反向代理。{PROXY_HINT}"
                ));
            }
            let url = res
                .headers()
                .get(header::LOCATION)
                .and_then(|value| std::str::from_utf8(value.as_bytes()).ok())
                .and_then(|location| download_url(res.url(), location))
                .ok_or_else(|| {
                    format!(
                        "WebDAV 下载跳转无效（HTTP {}），需要公网 HTTPS 下载链接。{PROXY_HINT}",
                        res.status().as_u16()
                    )
                })?;
            drop(res);
            // OpenList may redirect to a signed storage URL. Only the initial GET uses Basic auth.
            res =
                self.downloads.get(url).send().await.map_err(|_| {
                    format!("无法连接 WebDAV 下载地址，请检查网络和证书。{PROXY_HINT}")
                })?;
            redirects += 1;
        }
        if redirects > 0 && matches!(res.status().as_u16(), 401 | 403 | 404) {
            return Err(format!(
                "WebDAV 下载链接不可用（HTTP {}），请检查下载权限。{PROXY_HINT}",
                res.status().as_u16()
            ));
        }
        let res = checked(res)?;
        if res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/html"))
        {
            return Err(format!(
                "WebDAV 下载返回了网页，请检查服务地址和登录验证。{PROXY_HINT}"
            ));
        }
        bounded(res, limit).await
    }
    async fn write(&self, name: &str, data: Vec<u8>) -> Result<()> {
        let res = self
            .request(Method::PUT, name)?
            .header("If-None-Match", "*")
            .body(data)
            .send()
            .await
            .map_err(|_| NETWORK)?;
        match res.status() {
            StatusCode::METHOD_NOT_ALLOWED => {
                Err("WebDAV 写入失败（HTTP 405），请使用可写的存储目录，并确认服务允许 PUT".into())
            }
            StatusCode::FORBIDDEN => {
                Err("WebDAV 写入被拒绝（HTTP 403），请检查 WebDAV 管理及上传权限".into())
            }
            status if status.is_redirection() => Err(format!(
                "WebDAV 写入遇到重定向（HTTP {}），请填写最终服务地址并检查反向代理是否允许 PUT",
                status.as_u16()
            )),
            _ => checked(res).map(|_| ()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn legacy_and_explicit_paths_address_the_expected_collection() {
        let root = "https://example.org/dav/";
        assert_eq!(directory_url(root, "").unwrap().path(), "/dav/StrMusic-v1/");
        assert_eq!(directory_url(root, "/").unwrap().path(), "/dav/");
        let chosen = directory_url(root, "/挂载/我的库 #1?%").unwrap();
        assert_eq!(decoded_path(&chosen).unwrap(), "/dav/挂载/我的库 #1?%");
        assert!(chosen.query().is_none() && chosen.fragment().is_none());
        for invalid in [
            "relative", "//foo", "/dir/..", "/a/./b", "/dir/", "/a\\b", "/\n",
        ] {
            assert!(directory_url(root, invalid).is_err());
        }
    }

    #[test]
    fn lists_only_direct_collections_and_ignores_unrelated_files() {
        let url = directory_url("https://example.org/dav/", "/音乐").unwrap();
        let xml = r#"<D:multistatus xmlns:D="DAV:">
            <D:response><D:href>/dav/音乐/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>
            <D:response><D:href>/dav/音乐/自定义%20%231</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>
            <D:response><D:href>/dav/音乐/other.mp3</D:href><D:propstat><D:prop><D:resourcetype/></D:prop></D:propstat></D:response>
            <D:response><D:href>https://example.org/dav/音乐/StrMusic-v1/</D:href></D:response>
            <D:response><D:href>strmusic-v1-x.commit</D:href></D:response>
        </D:multistatus>"#;
        let listing = parse_listing(&url, xml.as_bytes()).unwrap();
        assert_eq!(
            listing.folders,
            BTreeSet::from(["自定义 #1".into(), "StrMusic-v1".into()])
        );
        assert_eq!(listing.files.len(), 1);
        assert!(listing.files.contains_key("strmusic-v1-x.commit"));
        for invalid in [
            "https://elsewhere.example/dav/音乐/dir/",
            "/dav/other/",
            "a%2Fb",
            "a/b/",
        ] {
            let changed = xml.replace("strmusic-v1-x.commit", invalid);
            assert!(parse_listing(&url, changed.as_bytes()).is_err());
        }
    }

    fn mock_dav(
        exchanges: Vec<(&'static str, &'static str, &'static str)>,
    ) -> (Dav, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for (request, status, body) in exchanges {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&socket);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                assert_eq!(first, format!("{request} HTTP/1.1\r\n"));
                let mut size = 0;
                let mut authenticated = false;
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    let line = line.to_ascii_lowercase();
                    assert!(!line.starts_with("referer:"));
                    authenticated |= line.starts_with("authorization:");
                    if let Some(length) = line.strip_prefix("content-length: ") {
                        size = length.trim().parse().unwrap();
                    }
                }
                assert_eq!(authenticated, request.contains(" /dav/"));
                reader.read_exact(&mut vec![0; size]).unwrap();
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve("dav.example.org", address)
            .resolve("storage.example.org", address)
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let dav = Dav::for_test(
            client,
            "http://dav.example.org/dav/drive/my%20sync/"
                .parse()
                .unwrap(),
        );
        (dav, server)
    }

    #[test]
    fn follows_openlist_download_redirects_without_forwarding_credentials() {
        let (dav, server) = mock_dav(vec![
            (
                "GET /dav/drive/my%20sync/strmusic-v1-x.smc",
                "302 Found\r\nLocation: /d/file?sign=one",
                "",
            ),
            (
                "GET /d/file?sign=one",
                "307 Temporary Redirect\r\nLocation: http://storage.example.org/file?sign=A%2Fb+Z&ttl=20",
                "",
            ),
            ("GET /file?sign=A%2Fb+Z&ttl=20", "200 OK", "data"),
        ]);
        tauri::async_runtime::block_on(async {
            assert_eq!(dav.read("strmusic-v1-x.smc", 4).await.unwrap(), b"data");
        });
        server.join().unwrap();
    }

    #[test]
    fn accepts_long_signed_links_and_checks_each_download_target() {
        let base = Url::parse("https://dav.example.org/dav/file").unwrap();
        let signed = format!("https://storage.example.org/file?sign={}", "a".repeat(3000));
        let target = download_url(&base, &signed).unwrap();
        assert_eq!(target.as_str(), signed);
        for invalid in [
            "",
            "http://storage.example.org/file",
            "file:///file",
            "https://user:pass@storage.example.org/file",
            "//localhost/file",
            "//127.0.0.1/file",
            "https://192.168.1.50/file",
            "https://[::ffff:127.0.0.1]/file",
            "/file#fragment",
        ] {
            assert!(download_url(&target, invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn rejects_invalid_redirects_and_checks_the_final_download() {
        let get = "GET /dav/drive/my%20sync/strmusic-v1-x.smc";
        let redirect = (get, "302 Found\r\nLocation: /d/file", "");
        let (dav, server) = mock_dav(vec![
            (get, "302 Found", ""),
            (
                get,
                "302 Found\r\nLocation: //127.0.0.1/file?sign=secret",
                "",
            ),
            redirect,
            ("GET /d/file", "200 OK", "oversize"),
            redirect,
            (
                "GET /d/file",
                "200 OK\r\nContent-Type: text/html; charset=utf-8",
                "<html>",
            ),
            redirect,
            ("GET /d/file", "403 Forbidden", ""),
            (
                "PUT /dav/drive/my%20sync/strmusic-v1-x.smc",
                "302 Found\r\nLocation: /login",
                "",
            ),
        ]);
        tauri::async_runtime::block_on(async {
            let key = "strmusic-v1-x.smc";
            for expected in ["302", "302", "同步文件过大", "网页", "403"] {
                let error = dav.read(key, 4).await.unwrap_err();
                assert!(error.contains(expected), "{error}");
                assert!(!error.contains("secret"));
            }
            let error = dav.write(key, b"data".to_vec()).await.unwrap_err();
            assert!(error.contains("PUT") && error.contains("302"));
        });
        server.join().unwrap();
    }

    #[test]
    fn stops_following_download_redirects_after_five_hops() {
        let redirect = "302 Found\r\nLocation: /loop";
        let mut exchanges = vec![("GET /dav/drive/my%20sync/strmusic-v1-x.smc", redirect, "")];
        exchanges.extend([("GET /loop", redirect, ""); 5]);
        let (dav, server) = mock_dav(exchanges);
        tauri::async_runtime::block_on(async {
            let error = dav.read("strmusic-v1-x.smc", 4).await.unwrap_err();
            assert!(error.contains("跳转次数过多"));
        });
        server.join().unwrap();
    }

    #[test]
    fn missing_collection_is_read_only_until_explicit_create_and_405_is_actionable() {
        let listing = r#"<multistatus xmlns="DAV:"><response><href>/dav/drive/my%20sync/</href></response></multistatus>"#;
        let (dav, server) = mock_dav(vec![
            ("PROPFIND /dav/drive/my%20sync/", "404 Not Found", ""),
            ("MKCOL /dav/drive/my%20sync/", "201 Created", ""),
            (
                "PROPFIND /dav/drive/my%20sync/",
                "207 Multi-Status",
                listing,
            ),
            ("MKCOL /dav/drive/my%20sync/", "405 Method Not Allowed", ""),
        ]);
        tauri::async_runtime::block_on(async {
            assert!(dav.list().await.unwrap_err().contains("404"));
            dav.create().await.unwrap();
            assert_eq!(dav.create().await.unwrap_err(), CREATE_FAILED);
        });
        server.join().unwrap();
    }
}
