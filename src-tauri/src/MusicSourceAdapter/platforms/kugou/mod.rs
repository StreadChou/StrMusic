use crate::MusicSourceAdapter::{
    adapters::{MusicSourceAdapter, SourceSearchResult},
    base::{SourceAdapterBase, value_string, value_u32},
};
use crate::MusicSourceAdapter::{
    error::SearchError,
    models::{CoverRef, MusicItem, PlaybackMeta, PlaylistItem},
};
use async_trait::async_trait;
use reqwest::Client;

pub struct KugouAdapter {
    base: SourceAdapterBase,
}
impl KugouAdapter {
    pub fn new(client: Client) -> Self {
        Self {
            base: SourceAdapterBase::new(client),
        }
    }
}

#[async_trait]
impl MusicSourceAdapter for KugouAdapter {
    fn id(&self) -> &'static str {
        "kg"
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
            "https://songsearch.kugou.com/song_search_v2?platform=AndroidFilter&iscorrection=1&keyword={}&hifiquality=0&pagesize={}&PrivilegeFilter=0&page={}",
            urlencoding::encode(query),
            page_size,
            page
        );
        let body = self.base.get_json(&url).await?;
        if body["error_code"].as_u64() != Some(0) {
            return Err(SearchError::InvalidResponse("搜索失败".to_string()));
        }
        let data = &body["data"];
        let total = value_u32(&data["total"]);
        if data["total"].as_u64() == Some(0) || (total > 0 && page > total.div_ceil(page_size)) {
            return Ok(SourceSearchResult {
                items: Vec::new(),
                total,
                playlists: Vec::new(),
            });
        }
        let list = data["lists"]
            .as_array()
            .ok_or_else(|| SearchError::InvalidResponse("缺少歌曲列表".to_string()))?;
        let items = list
            .iter()
            .filter_map(|item| {
                let id = value_string(item, &["Audioid", "MixSongID"]);
                let title = value_string(item, &["OriSongName", "SongName"]);
                if id.is_empty() || title.is_empty() {
                    return None;
                }
                let hash = value_string(item, &["FileHash"]);
                let cover = CoverRef::image(
                    value_string(item, &["AlbumImage", "Image"]).replace("{size}", "150"),
                )
                .or_else(|| (!hash.is_empty()).then_some(CoverRef::Kugou { hash: hash.clone() }));
                Some(MusicItem {
                    id,
                    title,
                    artist: value_string(item, &["SingerName"]),
                    album: value_string(item, &["AlbumName"]),
                    duration_seconds: value_u32(&item["Duration"]),
                    source: self.id().to_string(),
                    source_name: self.name().to_string(),
                    cover,
                    playback: PlaybackMeta {
                        hash: (!hash.is_empty()).then_some(hash),
                        album_audio_id: Some(value_string(item, &["MixSongID"])),
                        ..PlaybackMeta::default()
                    }
                    .into_option(),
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
            "https://msearchretry.kugou.com/api/v3/search/special?keyword={}&page={}&pagesize={}&showtype=10&filter=0&version=7910&sver=2",
            urlencoding::encode(query),
            page,
            page_size
        );
        let body = self.base.get_json(&url).await?;
        if body["errcode"].as_u64() != Some(0) {
            return Err(SearchError::InvalidResponse("歌单搜索失败".to_owned()));
        }
        let data = &body["data"];
        let total = value_u32(&data["total"]);
        let playlists = data["info"].as_array().map_or_else(Vec::new, |list| {
            list.iter()
                .filter_map(|item| {
                    let id = value_string(item, &["specialid"]);
                    let title = value_string(item, &["specialname"]);
                    (!id.is_empty() && !title.is_empty()).then(|| PlaylistItem {
                        id,
                        title,
                        author: value_string(item, &["nickname"]),
                        description: value_string(item, &["intro"]),
                        song_count: value_u32(&item["songcount"]),
                        source: self.id().to_owned(),
                        source_name: self.name().to_owned(),
                        cover: CoverRef::image(
                            value_string(item, &["imgurl"]).replace("{size}", "150"),
                        ),
                        play_count: Some(value_string(item, &["playcount", "total_play_count"])),
                    })
                })
                .collect()
        });
        Ok(SourceSearchResult {
            items: Vec::new(),
            total,
            playlists,
        })
    }
}
