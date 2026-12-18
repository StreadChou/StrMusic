use super::probe::is_playable_response;
use crate::storage::validate_remote_url;
use reqwest::{
    Client, Response, StatusCode, Url,
    header::{CONTENT_RANGE, CONTENT_TYPE, RANGE},
    redirect::Policy,
};
use std::time::Duration;
use tokio::sync::{Mutex, watch};

const READ_TIMEOUT: Duration = Duration::from_secs(20);
const WINDOW: usize = 512 * 1024;
pub(super) const MAX_MEDIA_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Default, Clone, Copy)]
pub(super) struct RequestedRange {
    start: u64,
    end: Option<u64>,
    suffix: bool,
}

impl RequestedRange {
    pub fn at(start: u64) -> Self {
        Self {
            start,
            ..Self::default()
        }
    }

    pub fn parse(header: &str) -> Option<Self> {
        let (start, end) = header.strip_prefix("bytes=")?.split_once('-')?;
        if !start.bytes().chain(end.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        if start.is_empty() {
            let count = end.parse().ok()?;
            return (count > 0).then_some(Self {
                start: count,
                end: None,
                suffix: true,
            });
        }
        let mut range = Self::at(start.parse().ok()?);
        if !end.is_empty() {
            let end = end.parse().ok()?;
            if end < range.start {
                return None;
            }
            range.end = Some(end);
        }
        Some(range)
    }
}

pub(super) struct MediaPart {
    pub offset: u64,
    pub size: Option<u64>,
    pub mime: String,
    pub bytes: Vec<u8>,
    pub seekable: bool,
}

pub(super) struct MediaStream {
    url: Url,
    client: Client,
    cursor: Mutex<Cursor>,
    closed: watch::Sender<bool>,
}

// Keep the HTTP response open across decoder reads. A small backwards seek can
// reuse the rolling window, a distant seek opens a new Range request.
#[derive(Default)]
struct Cursor {
    response: Option<Response>,
    size: Option<u64>,
    mime: String,
    start: u64,
    buffer: Vec<u8>,
    end: Option<u64>,
    seekable: bool,
}

pub(super) fn content_range(value: &str) -> Option<(u64, u64, u64)> {
    let (range, size) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    let first = first.parse::<u64>().ok()?;
    let last = last.parse::<u64>().ok()?;
    let size = size.parse::<u64>().ok()?;
    (first <= last && last < size).then(|| (first, last + 1, size))
}

impl MediaStream {
    pub fn new(url: &str) -> Result<Self, String> {
        let url = validate_remote_url(url).map_err(|error| error.to_string())?;
        let client = Client::builder()
            .user_agent("StrMusic/0.1")
            .connect_timeout(READ_TIMEOUT)
            .redirect(Policy::custom(|attempt| {
                if attempt.previous().len() >= 5
                    || validate_remote_url(attempt.url().as_str()).is_err()
                {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .map_err(|error| error.without_url().to_string())?;
        Ok(Self {
            client,
            url,
            cursor: Mutex::default(),
            closed: watch::channel(false).0,
        })
    }

    pub fn close(&self) {
        self.closed.send_replace(true);
        if let Ok(mut cursor) = self.cursor.try_lock() {
            *cursor = Cursor::default();
        }
    }

    pub fn is_closed(&self) -> bool {
        *self.closed.borrow()
    }

    async fn open(&self, cursor: &mut Cursor, offset: u64) -> Result<(), String> {
        let response = self
            .client
            .get(self.url.clone())
            .header(RANGE, format!("bytes={offset}-"))
            .send()
            .await
            .map_err(|error| format!("媒体请求失败：{}", error.without_url()))?;
        let seekable = response.status() == StatusCode::PARTIAL_CONTENT;
        let (start, end, size) = match response.status() {
            StatusCode::PARTIAL_CONTENT => {
                let (first, end, total) = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(content_range)
                    .ok_or("无效的音频范围响应")?;
                if first != offset
                    || response
                        .content_length()
                        .is_some_and(|len| len != end - first)
                {
                    return Err("音乐源返回了错误的音频位置".into());
                }
                (first, Some(end), Some(total))
            }
            StatusCode::OK if offset <= WINDOW as u64 => {
                (0, response.content_length(), response.content_length())
            }
            StatusCode::OK => return Err("该音乐源不支持跳转到指定位置".into()),
            status => return Err(format!("媒体请求失败（HTTP {status}）")),
        };
        if size.is_some_and(|size| size == 0 || size > MAX_MEDIA_BYTES) {
            return Err("音频大小无效或超过 128 MB 限制".into());
        }
        if let (Some(old), Some(new)) = (cursor.size, size)
            && old != new
        {
            return Err("音乐源返回的音频大小发生变化".into());
        }
        cursor.size = size.or(cursor.size);
        cursor.seekable = seekable;
        cursor.end = end;
        cursor.start = start;
        cursor.buffer.clear();
        cursor.mime = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_owned();
        cursor.response = Some(response);
        Ok(())
    }

    pub async fn read(&self, range: RequestedRange, limit: usize) -> Result<MediaPart, String> {
        let mut closed = self.closed.subscribe();
        let mut cursor = self.cursor.lock().await;
        if *closed.borrow() {
            return Err("音频流已关闭".into());
        }
        let result = {
            let read = tokio::time::timeout(READ_TIMEOUT, self.read_at(&mut cursor, range, limit));
            let cancelled = closed.changed();
            match futures_util::future::select(std::pin::pin!(cancelled), std::pin::pin!(read))
                .await
            {
                futures_util::future::Either::Left(_) => Err("音频流已关闭".into()),
                futures_util::future::Either::Right((result, _)) => {
                    result.unwrap_or_else(|_| Err("读取音频超时".into()))
                }
            }
        };
        if result.is_err() {
            *cursor = Cursor::default();
        }
        result
    }

    async fn read_at(
        &self,
        cursor: &mut Cursor,
        range: RequestedRange,
        limit: usize,
    ) -> Result<MediaPart, String> {
        if cursor.response.is_none() && cursor.size.is_none() {
            self.open(cursor, 0).await?;
        }
        let offset = if range.suffix {
            cursor
                .size
                .ok_or("未知音频长度，无法定位尾部")?
                .saturating_sub(range.start)
        } else {
            range.start
        };
        let mut part = MediaPart {
            offset,
            size: cursor.size,
            mime: cursor.mime.clone(),
            bytes: Vec::new(),
            seekable: cursor.seekable,
        };
        if cursor.size.is_some_and(|size| offset >= size) {
            return Ok(part);
        }
        if offset >= MAX_MEDIA_BYTES {
            return Err("无效的音频位置".into());
        }
        let limit = limit.min(WINDOW / 2) as u64;
        let stop = range.end.map_or(offset + limit, |end| {
            end.saturating_add(1).min(offset + limit)
        });
        let buffered_end = cursor.start + cursor.buffer.len() as u64;
        // Decoders may sniff a footer before playback. A host ignoring Range
        // must not force a full read or disrupt the forward-only response.
        if !cursor.seekable && offset > buffered_end + WINDOW as u64 {
            return Ok(part);
        }
        if offset < cursor.start || offset > buffered_end + WINDOW as u64 {
            self.open(cursor, offset).await?;
        }
        loop {
            let next = cursor.start + cursor.buffer.len() as u64;
            if next >= stop.max(16) || cursor.size == Some(next) {
                break;
            }
            if cursor.end == Some(next) {
                if next > offset {
                    break;
                }
                self.open(cursor, offset).await?;
                if cursor.start != offset {
                    return Err("音乐源无法连续读取".into());
                }
            }
            let response = cursor.response.as_mut().ok_or("音频流已关闭")?;
            let Some(chunk) = response.chunk().await.map_err(|_| "音频连接中断")? else {
                if cursor.end.is_some() {
                    return Err("音频流提前结束".into());
                }
                cursor.size = Some(next);
                break;
            };
            if next + chunk.len() as u64 > MAX_MEDIA_BYTES {
                return Err("音频超过 128 MB 限制".into());
            }
            if cursor
                .end
                .is_some_and(|end| next + chunk.len() as u64 > end)
            {
                return Err("音频数据超出请求范围".into());
            }
            if cursor.buffer.len() + chunk.len() > WINDOW {
                let discard =
                    (offset.saturating_sub(cursor.start) as usize).min(cursor.buffer.len());
                cursor.buffer.drain(..discard);
                cursor.start += discard as u64;
            }
            cursor.buffer.extend_from_slice(&chunk);
        }
        if cursor.start == 0
            && (cursor.buffer.is_empty()
                || !is_playable_response(Some(&cursor.mime), &cursor.buffer))
        {
            return Err("音乐源返回的内容无法播放".into());
        }
        part.size = cursor.size;
        part.seekable = cursor.seekable;
        part.mime.clone_from(&cursor.mime);
        let first = (offset - cursor.start) as usize;
        let last = ((stop - cursor.start) as usize).min(cursor.buffer.len());
        if first < last {
            part.bytes.extend_from_slice(&cursor.buffer[first..last]);
        }
        Ok(part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
        sync::Arc,
        thread,
    };

    fn fixture() -> (MediaStream, TcpListener) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("local test server");
        let mut stream = MediaStream::new("https://example.com/track").expect("create reader");
        stream.url = Url::parse(&format!(
            "http://{}/track",
            listener.local_addr().expect("port")
        ))
        .expect("test URL");
        stream.client = Client::builder()
            .no_proxy()
            .build()
            .expect("local test client");
        (stream, listener)
    }

    fn request(listener: &TcpListener, start: u64) -> TcpStream {
        let (socket, _) = listener.accept().expect("client request");
        let headers = BufReader::new(&socket)
            .lines()
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>();
        assert!(
            headers
                .iter()
                .any(|line| line.eq_ignore_ascii_case(&format!("range: bytes={start}-")))
        );
        socket
    }

    #[test]
    fn validates_single_ranges_and_rejects_overflows() {
        for invalid in [
            "bytes=1-0",
            "bytes=1-2,4-6",
            "bytes=-0",
            "bytes=-",
            "bytes=+1-2",
            "items=1-",
        ] {
            assert!(RequestedRange::parse(invalid).is_none());
        }
        assert!(RequestedRange::parse("bytes=10-").is_some());
        assert_eq!(content_range("bytes 10-20/100"), Some((10, 21, 100)));
        assert_eq!(content_range("bytes 1-18446744073709551615/100"), None);
        assert_eq!(content_range("bytes 1-4/4"), None);
    }

    #[test]
    fn reads_before_eof_reuses_window_and_seeks_to_footer() {
        let (stream, listener) = fixture();
        let server = thread::spawn(move || {
            let mut first = request(&listener, 0);
            write!(first, "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mpeg\r\nContent-Range: bytes 0-999999/1000000\r\nContent-Length: 1000000\r\n\r\nID3abcdefghijklm").expect("first chunk");
            // Leave the rest unsent until the decoder asks for the footer.
            let mut tail = request(&listener, 999996);
            write!(tail, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 999996-999999/1000000\r\nContent-Length: 4\r\n\r\ntail").expect("footer");
        });
        tauri::async_runtime::block_on(async {
            let first = tokio::time::timeout(
                Duration::from_secs(2),
                stream.read(RequestedRange::at(0), 16),
            )
            .await
            .expect("start before EOF")
            .expect("read first bytes");
            assert_eq!(first.bytes, b"ID3abcdefghijklm");
            assert_eq!(first.size, Some(1_000_000));
            let replay = stream
                .read(RequestedRange::parse("bytes=3-5").expect("range"), 64)
                .await
                .expect("cache");
            assert_eq!(replay.bytes, b"abc");
            let tail = stream
                .read(RequestedRange::parse("bytes=-4").expect("suffix"), 64)
                .await
                .expect("seek");
            assert_eq!(tail.bytes, b"tail");
            assert!(
                stream
                    .read(RequestedRange::at(1_000_000), 64)
                    .await
                    .expect("EOF")
                    .bytes
                    .is_empty()
            );
        });
        server.join().expect("server");
    }

    #[test]
    fn closing_interrupts_a_stalled_read_on_forward_only_source() {
        let (stream, listener) = fixture();
        let stream = Arc::new(stream);
        let server = thread::spawn(move || {
            let mut socket = request(&listener, 0);
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 1000000\r\n\r\nID3abcdefghijklm").expect("first chunk");
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .expect("timeout");
            let _ = BufReader::new(socket).read_line(&mut String::new());
        });
        tauri::async_runtime::block_on(async {
            let part = stream.read(RequestedRange::at(0), 16).await.expect("start");
            assert!(!part.seekable);
            assert!(
                stream
                    .read(RequestedRange::at(999999), 1)
                    .await
                    .expect("footer")
                    .bytes
                    .is_empty()
            );
            let reader = stream.clone();
            let stalled = tauri::async_runtime::spawn(async move {
                reader.read(RequestedRange::at(16), 16).await
            });
            tokio::time::sleep(Duration::from_millis(30)).await;
            stream.close();
            assert!(
                tokio::time::timeout(Duration::from_secs(1), stalled)
                    .await
                    .expect("cancel promptly")
                    .expect("reader")
                    .is_err()
            );
        });
        server.join().expect("server");
    }
}
