use super::*;
use rusty_s3::{
    Bucket, S3Action, UrlStyle,
    actions::{GetObject, PutObject},
};
use serde::Deserialize;

const TTL: Duration = Duration::from_secs(180);

struct S3 {
    client: Client,
    bucket: Bucket,
    keys: rusty_s3::Credentials,
    prefix: String,
}

pub(super) fn connect(
    client: Client,
    config: &SourceConfig,
    auth: &Credentials,
) -> Result<Box<dyn Remote>> {
    let url = endpoint(&config.endpoint)?;
    let style = if config.path_style {
        UrlStyle::Path
    } else {
        UrlStyle::VirtualHost
    };
    let bucket = Bucket::new(url, style, config.bucket.clone(), config.region.clone())
        .map_err(|_| "S3 地址或存储桶名称无效")?;
    let keys = rusty_s3::Credentials::new(config.account.clone(), auth.secret.clone());
    let prefix = if config.folder.is_empty() {
        PREFIX.into()
    } else {
        format!("{}/{PREFIX}", config.folder)
    };
    Ok(Box::new(S3 {
        client,
        bucket,
        keys,
        prefix,
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Page {
    #[serde(default)]
    contents: Vec<Object>,
    is_truncated: bool,
    next_continuation_token: Option<String>,
}
#[derive(Deserialize)]
struct Object {
    #[serde(rename = "Key")]
    key: String,
}

#[async_trait]
impl Remote for S3 {
    async fn list(&self) -> Result<Files> {
        let mut files = Files::new();
        let mut token = None;
        for _ in 0..100 {
            // ListObjectsV2 与对象 GET 共用签名器，复用 WebDAV 的 XML 解析库。
            let mut action = GetObject::new(&self.bucket, Some(&self.keys), "");
            action.query_mut().insert("list-type", "2");
            action.query_mut().insert("prefix", self.prefix.as_str());
            if let Some(value) = token.take() {
                action.query_mut().insert("continuation-token", value);
            }
            let response = request(self.client.get(action.sign(TTL))).await?;
            let data = bounded(response, MAX_LIST).await?;
            let page: Page =
                quick_xml::de::from_reader(&data[..]).map_err(|_| "S3 列表解析失败")?;
            for item in page.contents {
                let suffix = item.key.strip_prefix(&self.prefix).ok_or(API_ERROR)?;
                insert(&mut files, &format!("{PREFIX}{suffix}"), &item.key)?;
            }
            if !page.is_truncated {
                return Ok(files);
            }
            token = Some(
                page.next_continuation_token
                    .filter(|v| !v.is_empty())
                    .ok_or(API_ERROR)?,
            );
        }
        Err("S3 分页超出限制".into())
    }
    async fn read(&self, key: &str, limit: usize) -> Result<Vec<u8>> {
        let url = GetObject::new(&self.bucket, Some(&self.keys), key).sign(TTL);
        bounded(request(self.client.get(url)).await?, limit).await
    }
    async fn write(&self, name: &str, data: Vec<u8>) -> Result<()> {
        let key = format!(
            "{}{}",
            self.prefix,
            name.strip_prefix(PREFIX).ok_or(API_ERROR)?
        );
        let url = PutObject::new(&self.bucket, Some(&self.keys), &key).sign(TTL);
        request(self.client.put(url).body(data)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::webdav::Dav;
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn webdav_and_s3_list_write_read_over_http() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let dav = r#"<D:multistatus xmlns:D="DAV:"><D:response><D:href>/dav/StrMusic-v1/</D:href></D:response><D:response><D:href>/dav/StrMusic-v1/strmusic-v1-a</D:href></D:response></D:multistatus>"#;
            let s3 = r#"<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><IsTruncated>true</IsTruncated><NextContinuationToken>next</NextContinuationToken><Contents><Key>strmusic-v1-a</Key></Contents></ListBucketResult>"#;
            let end = r#"<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>"#;
            for (index, body) in [dav, "", "data", s3, end, "", "data"].iter().enumerate() {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut headers = Vec::new();
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    headers.push(line.trim().to_ascii_lowercase());
                }
                let size: usize = headers
                    .iter()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .unwrap_or("0")
                    .parse()
                    .unwrap();
                let mut bytes = vec![0; size];
                reader.read_exact(&mut bytes).unwrap();
                let first = &headers[0];
                if index < 3 {
                    assert!(
                        headers
                            .iter()
                            .any(|h| h.starts_with("authorization: basic "))
                    );
                    assert!(first.contains(" /dav/strmusic-v1/"));
                } else {
                    assert!(first.contains(" /bucket/"));
                    assert!(first.contains("x-amz-signature="));
                }
                if index == 0 {
                    assert!(first.starts_with("propfind "));
                }
                if index == 4 {
                    assert!(first.contains("continuation-token=next"));
                }
                if matches!(index, 1 | 5) {
                    assert!(first.starts_with("put "));
                    assert_eq!(bytes, b"data");
                }
                let status = if index == 0 {
                    "207 Multi-Status"
                } else {
                    "200 OK"
                };
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        tauri::async_runtime::block_on(async {
            let client = Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap();
            let dav = Dav::for_test(
                client.clone(),
                format!("http://{address}/dav/StrMusic-v1/")
                    .parse()
                    .unwrap(),
            );
            let s3 = S3 {
                client,
                bucket: Bucket::new(
                    format!("http://{address}").parse().unwrap(),
                    UrlStyle::Path,
                    "bucket",
                    "test",
                )
                .unwrap(),
                keys: rusty_s3::Credentials::new("test", "test"),
                prefix: PREFIX.into(),
            };
            for adapter in [&dav as &dyn Remote, &s3] {
                let keys = adapter.list().await.unwrap();
                assert_eq!(keys.len(), 1);
                adapter
                    .write("strmusic-v1-a", b"data".to_vec())
                    .await
                    .unwrap();
                assert_eq!(
                    adapter.read(&keys["strmusic-v1-a"], 4).await.unwrap(),
                    b"data"
                );
            }
        });
        server.join().unwrap();
    }
}
