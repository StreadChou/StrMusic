use crate::MusicSourceAdapter::{
    adapters::{MusicSourceAdapter, SourceSearchResult},
    base::{SourceAdapterBase, search_rows, value_string, value_u32},
};
use crate::MusicSourceAdapter::{
    error::SearchError,
    models::{CoverRef, MusicItem, PlaylistItem},
};
use async_trait::async_trait;
use reqwest::Client;

pub struct KuwoAdapter {
    base: SourceAdapterBase,
}
impl KuwoAdapter {
    pub fn new(client: Client) -> Self {
        Self {
            base: SourceAdapterBase::new(client),
        }
    }
}

#[async_trait]
impl MusicSourceAdapter for KuwoAdapter {
    fn id(&self) -> &'static str {
        "kw"
    }
    fn name(&self) -> &'static str {
        crate::platform_names::default_display_name(self.id()).unwrap_or("在线音乐")
    }
    async fn search(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
    ) -> Result<SourceSearchResult, SearchError> {
        let url = format!(
            "https://search.kuwo.cn/r.s?client=kt&all={}&pn={}&rn={}&uid=0&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1",
            urlencoding::encode(query),
            page.saturating_sub(1),
            page_size
        );
        let body = self.base.get_json(&url).await?;
        if body["TOTAL"].as_str() == Some("0") || body["TOTAL"].as_u64() == Some(0) {
            return Ok(SourceSearchResult {
                items: Vec::new(),
                total: 0,
                playlists: Vec::new(),
            });
        }
        let total = value_u32(&body["TOTAL"]);
        if page > total.div_ceil(page_size) && total > 0 {
            return Ok(SourceSearchResult {
                items: Vec::new(),
                total,
                playlists: Vec::new(),
            });
        }
        let list = body["abslist"]
            .as_array()
            .ok_or_else(|| SearchError::InvalidResponse("缺少歌曲列表".to_string()))?;
        let items = list
            .iter()
            .filter_map(|item| {
                let id = value_string(item, &["MUSICRID"]).replace("MUSIC_", "");
                let title = value_string(item, &["SONGNAME"]);
                if id.is_empty() || title.is_empty() {
                    return None;
                }
                let cover = [
                    ("web_albumpic_short", "albumcover"),
                    ("web_artistpic_short", "starheads"),
                ]
                .into_iter()
                .find_map(|(field, category)| {
                    let path = value_string(item, &[field]);
                    (!path.is_empty())
                        .then(|| format!("https://img4.kuwo.cn/star/{category}/{path}"))
                })
                .and_then(CoverRef::image);
                Some(MusicItem {
                    id,
                    title,
                    artist: value_string(item, &["ARTIST"]),
                    album: value_string(item, &["ALBUM"]),
                    duration_seconds: value_u32(&item["DURATION"]),
                    source: self.id().to_string(),
                    source_name: self.name().to_string(),
                    cover,
                    playback: None,
                })
            })
            .collect();
        Ok(SourceSearchResult {
            items,
            total,
            playlists: Vec::new(),
        })
    }

    async fn search_typed(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
        search_type: &str,
    ) -> Result<SourceSearchResult, SearchError> {
        if search_type == "music" {
            return self.search(query, page, page_size).await;
        }
        let url = format!(
            "https://search.kuwo.cn/r.s?all={}&pn={}&rn={}&rformat=json&encoding=utf8&ver=mbox&vipver=MUSIC_8.7.7.0_BCS37&plat=pc&devid=28156413&ft=playlist&pay=0&needliveshow=0",
            urlencoding::encode(query),
            page.saturating_sub(1),
            page_size
        );
        let body = self.base.get_json5(&url).await?;
        let (total, rows) = search_rows(&body, "TOTAL", "abslist")?;
        let playlists = rows
            .iter()
            .filter_map(|item| {
                let id = value_string(item, &["playlistid"]);
                let title = value_string(item, &["name"]);
                (!id.is_empty() && !title.is_empty()).then(|| PlaylistItem {
                    id,
                    title,
                    author: value_string(item, &["nickname"]),
                    description: value_string(item, &["intro"]),
                    song_count: value_u32(&item["songnum"]),
                    source: self.id().to_owned(),
                    source_name: self.name().to_owned(),
                    cover: CoverRef::image(value_string(item, &["pic", "hts_pic"])),
                    play_count: Some(value_string(item, &["listencnt", "play_count"])),
                })
            })
            .collect();
        Ok(SourceSearchResult {
            items: Vec::new(),
            total,
            playlists,
        })
    }
}
