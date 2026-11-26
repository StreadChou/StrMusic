mod base;
pub(crate) mod catalog;
mod kugou;
mod kuwo;
mod migu;
mod netease;
pub(crate) mod playlist;
mod qq;

use crate::search::{
    error::SearchError,
    models::{MusicItem, PlaylistItem},
};
use async_trait::async_trait;
use reqwest::Client;
use std::sync::Arc;

pub use kugou::KugouAdapter;
pub use kuwo::KuwoAdapter;

pub struct SourceSearchResult {
    pub items: Vec<MusicItem>,
    pub total: u32,
    pub playlists: Vec<PlaylistItem>,
}

#[async_trait]
pub trait MusicSourceAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    async fn search(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
    ) -> Result<SourceSearchResult, SearchError>;

    async fn search_typed(
        &self,
        query: &str,
        page: u32,
        page_size: u32,
        search_type: &str,
    ) -> Result<SourceSearchResult, SearchError> {
        if search_type != "music" {
            return Err(SearchError::InvalidResponse(
                "该音乐来源暂不支持歌单搜索".to_owned(),
            ));
        }
        self.search(query, page, page_size).await
    }
}

pub fn create_adapters(client: Client) -> Vec<Arc<dyn MusicSourceAdapter>> {
    vec![
        Arc::new(KuwoAdapter::new(client.clone())),
        Arc::new(KugouAdapter::new(client.clone())),
        Arc::new(qq::QqAdapter::new(client.clone())),
        Arc::new(netease::NeteaseAdapter::new(client.clone())),
        Arc::new(migu::MiguAdapter::new(client)),
    ]
}
