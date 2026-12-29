use std::sync::Arc;

use async_trait::async_trait;

use crate::core::models::{
    Album, AudioQuality, ContentKind, Lyrics, Playlist, ProviderCapabilities, ProviderError,
    ProviderInfo, SearchResult, StreamSource, Track,
};

#[async_trait]
pub trait MusicProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> ProviderCapabilities;
    fn is_authenticated(&self) -> bool;

    async fn search(&self, query: &str) -> Result<SearchResult, ProviderError>;
    async fn get_liked_tracks(&self) -> Result<Vec<Track>, ProviderError>;
    async fn get_playlists(&self) -> Result<Vec<Playlist>, ProviderError>;
    async fn get_track_stream(
        &self,
        track_id: &str,
        quality: AudioQuality,
    ) -> Result<StreamSource, ProviderError>;
    async fn get_lyrics(&self, track_id: &str) -> Result<Option<Lyrics>, ProviderError>;
}

pub struct ProviderRegistry {
    providers: Vec<Arc<dyn MusicProvider>>,
}

impl ProviderRegistry {
    pub fn new(providers: Vec<Arc<dyn MusicProvider>>) -> Self {
        Self { providers }
    }

    pub fn list_info(&self) -> Vec<ProviderInfo> {
        self.providers
            .iter()
            .map(|p| ProviderInfo {
                id: p.id().to_string(),
                name: p.name().to_string(),
                enabled: true,
                authenticated: p.is_authenticated(),
                capabilities: p.capabilities(),
            })
            .collect()
    }

    pub fn filter_tracks(tracks: Vec<Track>, hide_podcasts_and_audiobooks: bool) -> Vec<Track> {
        if !hide_podcasts_and_audiobooks {
            return tracks;
        }
        tracks
            .into_iter()
            .filter(|t| !matches!(t.content_kind, ContentKind::Podcast | ContentKind::Audiobook))
            .collect()
    }

    pub fn filter_albums(albums: Vec<Album>, hide_podcasts_and_audiobooks: bool) -> Vec<Album> {
        if !hide_podcasts_and_audiobooks {
            return albums;
        }
        albums
            .into_iter()
            .filter(|a| !matches!(a.content_kind, ContentKind::Podcast | ContentKind::Audiobook))
            .collect()
    }

    pub fn filter_search(mut res: SearchResult, hide_podcasts_and_audiobooks: bool) -> SearchResult {
        if !hide_podcasts_and_audiobooks {
            return res;
        }
        res.tracks = Self::filter_tracks(res.tracks, true);
        res.albums = Self::filter_albums(res.albums, true);
        res
    }
}
