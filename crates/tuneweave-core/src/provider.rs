use std::{collections::BTreeSet, sync::Arc};

use crate::{
    CollectedPodcastFeedPage, CollectedPodcastFeedRequest, PodcastCategoryTree,
    RecommendationDislikeList, RecommendationHistoryDates, RecommendationHistoryRequest,
    ScrobbleRequest, ScrobbleResult,
};
use async_trait::async_trait;

use crate::{
    AccountDislikeList, AccountDislikeListRequest, AccountDislikeMutationRequest,
    AccountDislikeMutationResult, AccountProfile, AiLyricDictionary, AiLyricDictionaryAvailability,
    Album, AlbumListRequest, AlbumStats, AnonymousSession, AntiCheatToken, AntiCheatTokenVersion,
    Artist, ArtistCatalog, ArtistCatalogRequest, ArtistChart, ArtistChartRequest,
    ArtistDescriptionRequest, ArtistHomepageTab, ArtistHomepageTabRequest, ArtistListRequest,
    ArtistOverview, ArtistStats, ArtistTrackListRequest, ArtistUpdatesRequest,
    ArtistVideoListRequest, ArtistWorkUpdate, ArtistWorksRequest, AudioCdnDispatch, AudioContent,
    AudioFileBatch, AudioFileRequest, AudioRecognition, AudioRecognitionRequest,
    AuthChallengeDelivery, AuthChallengeRequest, AuthChallengeValidation, AuthPrincipalStatus,
    AuthPrincipalStatusRequest, AuthSecurityChallengeRequest, Banner, BannerListRequest,
    Capability, ChartCatalog, ChartCatalogRequest, ChartTrackListRequest, CloudImportRequest,
    CloudImportResult, CloudLyricsRequest, CloudMatchRequest, CloudMatchResult, CloudTrack,
    CloudTrackDeleteRequest, CloudTrackDeleteResult, CloudTrackDetailRequest,
    CloudUploadCompleteRequest, CloudUploadRequest, CloudUploadResult, CloudUploadTicket,
    CloudUploadTicketRequest, CommentDeleteRequest, CommentListRequest, CommentMutationResult,
    CommentPage, CommentReactionListRequest, CommentReactionMutationRequest,
    CommentReactionMutationResult, CommentReactionPage, CommentReportRequest, CommentReportResult,
    CommentThreadStatsBatch, CommentThreadStatsRequest, CommentWriteRequest,
    CountryCallingCodeGroup, CountryCallingCodeListRequest, CredentialMode, DigitalAlbum,
    DigitalAlbumChartEntry, DigitalAlbumChartRequest, DigitalAlbumListRequest, DimensionChart,
    DimensionChartRequest, DimensionChartTrackSnapshot, ErrorCode, Extensions,
    FavoriteIntelligenceQueue, FavoriteIntelligenceRequest, GeneralSearchRequest,
    GeneralSearchResult, ImageUploadRequest, ImageUploadResult, ListeningRightsAdCatalog,
    ListeningRightsAdRequest, ListeningRightsGainRequest, ListeningRightsGainResult,
    ListeningRightsStatus, ListeningRightsStatusRequest, LocalTrackMatchRequest,
    LocalTrackMatchResult, Lyrics, LyricsRequest, MediaDownload, MediaStream, MembershipSummary,
    MiguNativeMvStreamRequest, MultiStyleLyricTranslations, MusicVideoListRequest, Page,
    PageRequest, PasswordLoginRequest, PersonalFmRequest, Platform, PlatformApiRequest,
    PlatformBatchRequest, PlaybackHistoryEntry, PlaybackHistoryRequest, Playlist,
    PlaylistCoverUpdateResult, PlaylistCreateRequest, PlaylistDeleteRequest, PlaylistDeleteResult,
    PlaylistItemMutationAction, PlaylistItemMutationRequest, PlaylistItemMutationResult,
    PlaylistMutationResult, PlaylistOccurrenceOrderRequest, PlaylistOccurrenceOrderResult,
    PlaylistOrderRequest, PlaylistOrderResult, PlaylistPlayableItem, PlaylistTrackOccurrence,
    PlaylistTrackOrderRequest, PlaylistTrackOrderResult, PlaylistUpdateRequest,
    PlaylistVisibilityUpdateRequest, Podcast, PodcastCategoryRecommendations, PodcastChartEntry,
    PodcastChartRequest, PodcastCreatorChartEntry, PodcastCreatorChartRequest, PodcastEpisode,
    PodcastEpisodeChartEntry, PodcastEpisodeChartRequest, PodcastEpisodeDeleteRequest,
    PodcastEpisodeDeleteResult, PodcastEpisodeListRequest, PodcastEpisodeLyrics,
    PodcastEpisodeOrderRequest, PodcastEpisodeOrderResult, PodcastEpisodePlaybackHistoryEntry,
    PodcastEpisodeRecommendationRequest, PodcastEpisodeStream, PodcastEpisodeUploadRequest,
    PodcastEpisodeUploadResult, PodcastEpisodeWorkbenchSearchRequest, PodcastListRequest,
    PodcastTaxonomy, PodcastTaxonomyRequest, ProviderAuthResult, ProviderCredential,
    ProviderDescriptor, ProviderLogoutResult, ProviderQrPoll, ProviderQrStart, RadioPlaybackQueue,
    RadioPlaybackQueueRequest, RadioStation, RadioStationListRequest, RadioStyleCatalog,
    RadioStyleCatalogRequest, RadioTaxonomy, RadioTaxonomyRequest, RecentAlbumHistoryEntry,
    RecentPlaylistHistoryEntry, RecentTrackHistoryEntry, RecommendationDislikeRequest,
    RecommendationDislikeResult, RecommendationFeed, RecommendationFeedRequest,
    RecommendationRequest, RelatedPlaylistList, RelatedPlaylistRequest, RelatedVideoList,
    RelatedVideoRequest, ResolutionStatus, Result, SearchDefaultKeyword,
    SearchDefaultKeywordRequest, SearchItem, SearchKind, SearchMultiMatch, SearchMultiMatchRequest,
    SearchQuery, SearchSuggestionList, SearchSuggestionRequest, SearchTrendingList,
    SearchTrendingRequest, SheetMusicAvailability, SheetMusicList, SheetMusicSource,
    SimilarArtistList, SimilarArtistRequest, SimilarTrackList, SimilarTrackRequest,
    SingingAnnotationsAvailability, StreamBatch, StreamOutcome, StreamRequest,
    StyledRadioStationLibraryRequest, SubscriptionResult, Track, TrackAvailability,
    TrackAvailabilityRequest, TrackCredits, TrackDetailBatchRequest, TrackEntitlement,
    TrackFavoriteCount, TrackLabelList, TrackVersionList, TuneWeaveError, User, UserMusicGene,
    UserProfile, UserProfileBackend, Video, VideoAudioStream, VideoAudioStreamRequest,
    VideoCatalogOption, VideoDetail, VideoDetailRequest, VideoPart, VideoPartListRequest,
    VideoPlaybackManifest, VideoPlaybackRequest, VideoRecommendationRequest, VideoResourceKind,
    VideoStats, VideoStream, VideoStreamRequest, VideoSubtitleDocument, VideoSubtitleList,
    VideoSubtitleRequest, VideoTaxonomyRequest, VideoTrackStream, VideoTrackStreamRequest,
};

/// A dynamically registered music platform adapter.
#[async_trait]
pub trait MusicProvider: Send + Sync {
    fn platform(&self) -> Platform;

    fn name(&self) -> &'static str;

    fn capabilities(&self) -> BTreeSet<Capability>;

    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            platform: self.platform(),
            name: self.name().to_owned(),
            capabilities: self.capabilities().into_iter().collect(),
        }
    }

    /// Builds a request-scoped provider view backed only by a caller-supplied credential.
    ///
    /// Implementations must validate the platform, provider credential kind, payload shape and
    /// expiry metadata before returning. The returned provider must not persist the credential or
    /// fall back to a server-owned account for the same platform.
    fn with_caller_credential(
        &self,
        _credential: &ProviderCredential,
    ) -> Result<Arc<dyn MusicProvider>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CallerManagedCredentials,
        ))
    }

    /// Collects a credential rotated by an operation on a request-scoped caller view.
    /// Server-owned providers return None. HTTP adapters must return this material to the
    /// caller with no-store caching; it must never appear in logs or resource extensions.
    fn take_response_credential(&self) -> Result<Option<ProviderCredential>> {
        Ok(None)
    }

    /// Discards a pending caller update after the operation invalidated its session.
    /// Resolvers and batch adapters must call this when they catch such an error and continue.
    fn discard_response_credential_after_error(&self, code: ErrorCode) -> Result<()> {
        if matches!(
            code,
            ErrorCode::AuthenticationRequired | ErrorCode::Conflict
        ) {
            let _ = self.take_response_credential()?;
        }
        Ok(())
    }

    fn supports(&self, capability: Capability) -> bool {
        self.capabilities().contains(&capability)
    }

    fn require_credential_mode(&self, mode: CredentialMode) -> Result<()> {
        if mode.returns_to_caller() && !self.supports(Capability::CallerManagedCredentials) {
            return Err(TuneWeaveError::unsupported(
                self.platform(),
                Capability::CallerManagedCredentials,
            ));
        }
        Ok(())
    }

    async fn search(&self, _query: &SearchQuery) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchTracks,
        ))
    }

    async fn search_catalog(&self, query: &SearchQuery) -> Result<Page<SearchItem>> {
        if query.kind != SearchKind::Track {
            return Err(TuneWeaveError::unsupported(
                self.platform(),
                search_capability(query.kind),
            ));
        }
        let page = self.search(query).await?;
        Ok(Page {
            items: page.items.into_iter().map(SearchItem::Track).collect(),
            pagination: page.pagination,
        })
    }

    async fn general_search(&self, _request: &GeneralSearchRequest) -> Result<GeneralSearchResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchMixed,
        ))
    }

    async fn default_search_keyword(
        &self,
        _request: &SearchDefaultKeywordRequest,
    ) -> Result<SearchDefaultKeyword> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchDefault,
        ))
    }

    async fn trending_searches(
        &self,
        _request: &SearchTrendingRequest,
    ) -> Result<SearchTrendingList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchTrending,
        ))
    }

    async fn search_suggestions(
        &self,
        _request: &SearchSuggestionRequest,
    ) -> Result<SearchSuggestionList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchSuggestions,
        ))
    }

    async fn search_multi_match(
        &self,
        _request: &SearchMultiMatchRequest,
    ) -> Result<SearchMultiMatch> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchMultiMatch,
        ))
    }

    async fn match_local_track(
        &self,
        _request: &LocalTrackMatchRequest,
    ) -> Result<LocalTrackMatchResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SearchLocalTrackMatch,
        ))
    }

    async fn user_profile(
        &self,
        _id: &str,
        backend: UserProfileBackend,
        _account: Option<&str>,
    ) -> Result<UserProfile> {
        let capability = match backend {
            UserProfileBackend::Legacy => Capability::UserProfileLegacy,
            UserProfileBackend::Modern => Capability::UserProfileModern,
        };
        Err(TuneWeaveError::unsupported(self.platform(), capability))
    }

    async fn user_music_gene(&self, _id: &str, _account: Option<&str>) -> Result<UserMusicGene> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::UserMusicGene,
        ))
    }

    async fn user_membership(
        &self,
        _id: Option<&str>,
        _account: Option<&str>,
    ) -> Result<MembershipSummary> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::UserMembership,
        ))
    }

    async fn user_membership_client_info(
        &self,
        _id: Option<&str>,
        _account: Option<&str>,
    ) -> Result<MembershipSummary> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::UserMembershipClientInfo,
        ))
    }

    async fn anti_cheat_token(
        &self,
        _version: AntiCheatTokenVersion,
        _refresh: bool,
    ) -> Result<AntiCheatToken> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AntiCheatToken,
        ))
    }

    async fn anonymous_session(&self, _refresh: bool) -> Result<AnonymousSession> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AnonymousSession,
        ))
    }

    async fn listening_rights_ads(
        &self,
        _request: &ListeningRightsAdRequest,
    ) -> Result<ListeningRightsAdCatalog> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ListeningRightsAds,
        ))
    }

    async fn gain_listening_rights(
        &self,
        _request: &ListeningRightsGainRequest,
    ) -> Result<ListeningRightsGainResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ListeningRightsGain,
        ))
    }

    async fn listening_rights_status(
        &self,
        _request: &ListeningRightsStatusRequest,
    ) -> Result<ListeningRightsStatus> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ListeningRightsStatus,
        ))
    }

    async fn recognize_audio(
        &self,
        _request: &AudioRecognitionRequest,
    ) -> Result<AudioRecognition> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioRecognition,
        ))
    }

    async fn banners(&self, _request: &BannerListRequest) -> Result<Vec<Banner>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Banners,
        ))
    }

    async fn radio_taxonomy(&self, _request: &RadioTaxonomyRequest) -> Result<RadioTaxonomy> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RadioTaxonomy,
        ))
    }

    async fn radio_style_catalog(
        &self,
        _request: &RadioStyleCatalogRequest,
    ) -> Result<RadioStyleCatalog> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RadioStyleCatalog,
        ))
    }

    async fn radio_playback_queue(
        &self,
        _id: &str,
        _request: &RadioPlaybackQueueRequest,
    ) -> Result<RadioPlaybackQueue> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RadioPlaybackQueue,
        ))
    }

    async fn radio_station(&self, _id: &str, _account: Option<&str>) -> Result<RadioStation> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RadioStationDetail,
        ))
    }

    async fn radio_stations(
        &self,
        _request: &RadioStationListRequest,
    ) -> Result<Page<RadioStation>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RadioStationList,
        ))
    }

    async fn set_radio_station_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RadioStationSubscriptionWrite,
        ))
    }

    async fn podcast_categories(
        &self,
        _request: &PodcastTaxonomyRequest,
    ) -> Result<PodcastTaxonomy> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastCategories,
        ))
    }

    async fn podcast_category_recommendations(
        &self,
        _account: Option<&str>,
    ) -> Result<PodcastCategoryRecommendations> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastCategoryRecommendations,
        ))
    }

    async fn podcast_category_tree(&self, _account: Option<&str>) -> Result<PodcastCategoryTree> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastCategoryTree,
        ))
    }

    async fn collected_podcast_feed(
        &self,
        _request: &CollectedPodcastFeedRequest,
    ) -> Result<CollectedPodcastFeedPage> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CollectedPodcastFeed,
        ))
    }

    async fn podcasts(&self, _request: &PodcastListRequest) -> Result<Page<Podcast>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastList,
        ))
    }

    async fn podcast_chart(
        &self,
        _request: &PodcastChartRequest,
    ) -> Result<Page<PodcastChartEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastCharts,
        ))
    }

    async fn podcast_creator_chart(
        &self,
        _request: &PodcastCreatorChartRequest,
    ) -> Result<Page<PodcastCreatorChartEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastCreatorCharts,
        ))
    }

    async fn podcast(&self, _id: &str, _account: Option<&str>) -> Result<Podcast> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastDetail,
        ))
    }

    async fn podcast_workbench(&self, _id: &str, _account: Option<&str>) -> Result<Podcast> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastWorkbenchDetail,
        ))
    }

    async fn set_podcast_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastSubscriptionWrite,
        ))
    }

    async fn podcast_episodes(
        &self,
        _id: &str,
        _request: &PodcastEpisodeListRequest,
    ) -> Result<Page<PodcastEpisode>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeList,
        ))
    }

    async fn podcast_episodes_workbench(
        &self,
        _id: &str,
        _request: &PodcastEpisodeListRequest,
    ) -> Result<Page<PodcastEpisode>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeWorkbenchList,
        ))
    }

    async fn search_podcast_episodes_workbench(
        &self,
        _request: &PodcastEpisodeWorkbenchSearchRequest,
    ) -> Result<Page<PodcastEpisode>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeWorkbenchSearch,
        ))
    }

    async fn podcast_episode_chart(
        &self,
        _request: &PodcastEpisodeChartRequest,
    ) -> Result<Page<PodcastEpisodeChartEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeCharts,
        ))
    }

    async fn reorder_podcast_episode(
        &self,
        _podcast_id: &str,
        _request: &PodcastEpisodeOrderRequest,
    ) -> Result<PodcastEpisodeOrderResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeOrderWrite,
        ))
    }

    async fn delete_podcast_episodes(
        &self,
        _request: &PodcastEpisodeDeleteRequest,
    ) -> Result<PodcastEpisodeDeleteResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeDeleteWrite,
        ))
    }

    async fn upload_podcast_episode(
        &self,
        _podcast_id: &str,
        _request: &PodcastEpisodeUploadRequest,
    ) -> Result<PodcastEpisodeUploadResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeUploadWrite,
        ))
    }

    async fn podcast_episode(&self, _id: &str, _account: Option<&str>) -> Result<PodcastEpisode> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeDetail,
        ))
    }

    async fn podcast_episode_workbench(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<PodcastEpisode> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeWorkbenchDetail,
        ))
    }

    async fn podcast_episode_stream(
        &self,
        _id: &str,
        _request: &StreamRequest,
    ) -> Result<PodcastEpisodeStream> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeStream,
        ))
    }

    async fn podcast_episode_lyrics(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<PodcastEpisodeLyrics> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeLyrics,
        ))
    }

    async fn track(&self, _id: &str, _account: Option<&str>) -> Result<Track> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackDetail,
        ))
    }

    async fn tracks(&self, ids: &[String], account: Option<&str>) -> Result<Vec<Track>> {
        let mut tracks = Vec::with_capacity(ids.len());
        for id in ids {
            tracks.push(self.track(id, account).await?);
        }
        Ok(tracks)
    }

    async fn tracks_with_options(&self, request: &TrackDetailBatchRequest) -> Result<Vec<Track>> {
        if request
            .items
            .iter()
            .any(|item| item.track_ref.platform() != self.platform())
        {
            return Err(TuneWeaveError::invalid_request(
                "track detail request contains a foreign platform reference",
            )
            .with_platform(self.platform()));
        }
        if request.items.iter().any(|item| item.song_type.is_some()) {
            return Err(TuneWeaveError::invalid_request(format!(
                "{} track detail does not support song_type",
                self.platform()
            ))
            .with_platform(self.platform()));
        }
        let ids = request
            .items
            .iter()
            .map(|item| item.track_ref.id().to_owned())
            .collect::<Vec<_>>();
        self.tracks(&ids, request.account.as_deref()).await
    }

    async fn track_availability(
        &self,
        _id: &str,
        _request: &TrackAvailabilityRequest,
    ) -> Result<TrackAvailability> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackAvailability,
        ))
    }

    async fn scrobble(&self, _id: &str, _request: &ScrobbleRequest) -> Result<ScrobbleResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ScrobbleWrite,
        ))
    }

    async fn set_track_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackSubscriptionWrite,
        ))
    }

    async fn album(&self, _id: &str, _account: Option<&str>) -> Result<Album> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AlbumDetail,
        ))
    }

    async fn album_tracks(&self, _id: &str, _request: &PageRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AlbumDetail,
        ))
    }

    async fn albums(&self, _request: &AlbumListRequest) -> Result<Page<Album>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AlbumList,
        ))
    }

    async fn album_stats(&self, _id: &str, _account: Option<&str>) -> Result<AlbumStats> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AlbumStats,
        ))
    }

    async fn album_track_entitlements(
        &self,
        _id: &str,
        _request: &PageRequest,
    ) -> Result<Page<TrackEntitlement>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AlbumTrackEntitlements,
        ))
    }

    async fn set_album_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AlbumSubscriptionWrite,
        ))
    }

    async fn set_album_subscriptions(
        &self,
        ids: &[String],
        subscribed: bool,
        account: Option<&str>,
    ) -> Result<Vec<SubscriptionResult>> {
        let mut results = Vec::with_capacity(ids.len());
        for id in ids {
            results.push(self.set_album_subscription(id, subscribed, account).await?);
        }
        Ok(results)
    }

    async fn set_digital_album_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DigitalAlbumSubscriptionWrite,
        ))
    }

    async fn set_digital_album_subscriptions(
        &self,
        _ids: &[String],
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<Vec<SubscriptionResult>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DigitalAlbumSubscriptionWrite,
        ))
    }

    async fn digital_album(&self, _id: &str, _account: Option<&str>) -> Result<DigitalAlbum> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DigitalAlbumDetail,
        ))
    }

    async fn digital_album_tracks(&self, _id: &str, _request: &PageRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DigitalAlbumTracks,
        ))
    }

    async fn digital_albums(
        &self,
        _request: &DigitalAlbumListRequest,
    ) -> Result<Page<DigitalAlbum>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DigitalAlbumList,
        ))
    }

    async fn digital_album_chart(
        &self,
        _request: &DigitalAlbumChartRequest,
    ) -> Result<Page<DigitalAlbumChartEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DigitalAlbumCharts,
        ))
    }

    async fn chart_catalog(&self, _request: &ChartCatalogRequest) -> Result<ChartCatalog> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ChartCatalog,
        ))
    }

    async fn chart_periods(
        &self,
        _id: &str,
        _request: &PageRequest,
    ) -> Result<Page<crate::ChartPeriodSummary>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ChartPeriods,
        ))
    }

    async fn chart_tracks(&self, id: &str, request: &ChartTrackListRequest) -> Result<Page<Track>> {
        request.period.require_current(self.platform())?;
        self.playlist_tracks(
            id,
            &PageRequest {
                limit: request.limit,
                offset: request.offset,
                account: request.account.clone(),
            },
        )
        .await
    }

    async fn artist_chart(&self, _request: &ArtistChartRequest) -> Result<ArtistChart> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistCharts,
        ))
    }

    async fn dimension_chart(&self, _request: &DimensionChartRequest) -> Result<DimensionChart> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DimensionCharts,
        ))
    }

    async fn dimension_chart_tracks(
        &self,
        _request: &DimensionChartRequest,
    ) -> Result<DimensionChartTrackSnapshot> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::DimensionCharts,
        ))
    }

    async fn artist(&self, _id: &str, _account: Option<&str>) -> Result<Artist> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistDetail,
        ))
    }

    async fn artist_descriptions(
        &self,
        ids: &[String],
        request: &ArtistDescriptionRequest,
    ) -> Result<Vec<Artist>> {
        let mut artists = Vec::with_capacity(ids.len());
        for id in ids {
            artists.push(self.artist(id, request.account.as_deref()).await?);
        }
        Ok(artists)
    }

    async fn artist_homepage_tab(
        &self,
        _id: &str,
        _request: &ArtistHomepageTabRequest,
    ) -> Result<ArtistHomepageTab> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistHomepageTabs,
        ))
    }

    async fn similar_artists(
        &self,
        _id: &str,
        _request: &SimilarArtistRequest,
    ) -> Result<SimilarArtistList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SimilarArtists,
        ))
    }

    async fn similar_tracks(
        &self,
        _id: &str,
        _request: &SimilarTrackRequest,
    ) -> Result<SimilarTrackList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SimilarTracks,
        ))
    }

    async fn track_labels(&self, _id: &str, _account: Option<&str>) -> Result<TrackLabelList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackLabels,
        ))
    }

    async fn related_playlists(
        &self,
        _id: &str,
        _request: &RelatedPlaylistRequest,
    ) -> Result<RelatedPlaylistList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RelatedPlaylists,
        ))
    }

    async fn related_videos(
        &self,
        _id: &str,
        _request: &RelatedVideoRequest,
    ) -> Result<RelatedVideoList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RelatedVideos,
        ))
    }

    async fn track_versions(&self, _id: &str, _account: Option<&str>) -> Result<TrackVersionList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackVersions,
        ))
    }

    async fn track_favorite_counts(
        &self,
        _ids: &[String],
        _account: Option<&str>,
    ) -> Result<Vec<TrackFavoriteCount>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackFavoriteCounts,
        ))
    }

    async fn track_credits(&self, _id: &str, _account: Option<&str>) -> Result<TrackCredits> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::TrackCredits,
        ))
    }

    async fn sheet_music_availability(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<SheetMusicAvailability> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SheetMusicAvailability,
        ))
    }

    async fn sheet_music(
        &self,
        _id: &str,
        _source: SheetMusicSource,
        _account: Option<&str>,
    ) -> Result<SheetMusicList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SheetMusic,
        ))
    }

    async fn artist_overview(&self, _id: &str, _account: Option<&str>) -> Result<ArtistOverview> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistOverview,
        ))
    }

    async fn artist_stats(&self, _id: &str, _account: Option<&str>) -> Result<ArtistStats> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistStats,
        ))
    }

    async fn artist_catalog(&self, _request: &ArtistCatalogRequest) -> Result<ArtistCatalog> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistCatalog,
        ))
    }

    async fn artists(&self, _request: &ArtistListRequest) -> Result<Page<Artist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistList,
        ))
    }

    async fn artist_albums(&self, _id: &str, _request: &PageRequest) -> Result<Page<Album>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistAlbums,
        ))
    }

    async fn artist_albums_filtered(
        &self,
        id: &str,
        request: &PageRequest,
        filter: &crate::ArtistCatalogFilter,
    ) -> Result<Page<Album>> {
        if *filter != crate::ArtistCatalogFilter::default() {
            return Err(TuneWeaveError::invalid_request(
                "this platform does not support artist album filters",
            )
            .with_platform(self.platform()));
        }
        self.artist_albums(id, request).await
    }

    async fn artist_videos_filtered(
        &self,
        id: &str,
        request: &ArtistVideoListRequest,
        filter: &crate::ArtistCatalogFilter,
    ) -> Result<Page<Video>> {
        if *filter != crate::ArtistCatalogFilter::default() {
            return Err(TuneWeaveError::invalid_request(
                "this platform does not support artist video filters",
            )
            .with_platform(self.platform()));
        }
        self.artist_videos(id, request).await
    }

    async fn artist_homepage_tab_filtered(
        &self,
        id: &str,
        request: &ArtistHomepageTabRequest,
        filter: &crate::ArtistCatalogFilter,
    ) -> Result<ArtistHomepageTab> {
        if *filter != crate::ArtistCatalogFilter::default() {
            return Err(TuneWeaveError::invalid_request(
                "this platform does not support artist tab filters",
            )
            .with_platform(self.platform()));
        }
        self.artist_homepage_tab(id, request).await
    }

    async fn artist_video_tags(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<Vec<crate::ArtistVideoTag>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistVideoTags,
        ))
    }

    async fn artist_digital_albums(
        &self,
        _id: &str,
        _request: &PageRequest,
    ) -> Result<Page<DigitalAlbum>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistDigitalAlbums,
        ))
    }

    async fn artist_fans(&self, _id: &str, _request: &PageRequest) -> Result<Page<User>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistFans,
        ))
    }

    async fn artist_videos(
        &self,
        _id: &str,
        _request: &ArtistVideoListRequest,
    ) -> Result<Page<Video>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistVideos,
        ))
    }

    async fn music_videos(&self, _request: &MusicVideoListRequest) -> Result<Page<Video>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoCatalog,
        ))
    }

    async fn video_taxonomy(
        &self,
        _request: &VideoTaxonomyRequest,
    ) -> Result<Page<VideoCatalogOption>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoTaxonomy,
        ))
    }

    async fn video(&self, _id: &str, _request: &VideoDetailRequest) -> Result<VideoDetail> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoDetail,
        ))
    }

    async fn videos(
        &self,
        ids: &[String],
        request: &VideoDetailRequest,
    ) -> Result<Vec<VideoDetail>> {
        let mut details = Vec::with_capacity(ids.len());
        for id in ids {
            details.push(self.video(id, request).await?);
        }
        Ok(details)
    }

    async fn video_parts(
        &self,
        _id: &str,
        _request: &VideoPartListRequest,
    ) -> Result<Page<VideoPart>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoParts,
        ))
    }

    async fn video_subtitles(
        &self,
        _id: &str,
        _request: &VideoSubtitleRequest,
    ) -> Result<VideoSubtitleList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoSubtitles,
        ))
    }

    async fn video_subtitle(
        &self,
        _id: &str,
        _subtitle_id: &str,
        _request: &VideoSubtitleRequest,
    ) -> Result<VideoSubtitleDocument> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoSubtitles,
        ))
    }

    async fn video_playback_manifest(
        &self,
        _id: &str,
        _request: &VideoPlaybackRequest,
    ) -> Result<VideoPlaybackManifest> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoPlaybackManifest,
        ))
    }

    async fn video_audio_stream(
        &self,
        _id: &str,
        _request: &VideoAudioStreamRequest,
    ) -> Result<VideoAudioStream> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoAudioStream,
        ))
    }

    async fn video_track_stream(
        &self,
        _id: &str,
        _request: &VideoTrackStreamRequest,
    ) -> Result<VideoTrackStream> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoTrackStream,
        ))
    }

    async fn bilibili_space_feed(
        &self,
        _uid: u64,
        _account: &str,
    ) -> Result<Vec<serde_json::Value>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::BilibiliSpaceFeed,
        ))
    }

    async fn video_stats(&self, _id: &str, _request: &VideoDetailRequest) -> Result<VideoStats> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoStats,
        ))
    }

    async fn video_stream(&self, _id: &str, _request: &VideoStreamRequest) -> Result<VideoStream> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoStream,
        ))
    }

    async fn migu_native_mv_stream(
        &self,
        _id: &str,
        _request: &MiguNativeMvStreamRequest,
    ) -> Result<VideoStream> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoStream,
        ))
    }

    async fn video_streams(
        &self,
        ids: &[String],
        request: &VideoStreamRequest,
    ) -> Result<Vec<VideoStream>> {
        let mut streams = Vec::with_capacity(ids.len());
        for id in ids {
            streams.push(self.video_stream(id, request).await?);
        }
        Ok(streams)
    }

    async fn set_video_subscription(
        &self,
        _id: &str,
        _kind: VideoResourceKind,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoSubscriptionWrite,
        ))
    }

    async fn artist_tracks(
        &self,
        _id: &str,
        _request: &ArtistTrackListRequest,
    ) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistTracks,
        ))
    }

    async fn artist_top_tracks(&self, _id: &str, _account: Option<&str>) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistTopTracks,
        ))
    }

    async fn set_artist_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ArtistSubscriptionWrite,
        ))
    }

    async fn playlist_catalog(
        &self,
        _request: &crate::PlaylistCatalogRequest,
    ) -> Result<Page<Playlist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistCatalog,
        ))
    }

    async fn playlist_catalog_taxonomy(
        &self,
        _request: &crate::PlaylistCatalogTaxonomyRequest,
    ) -> Result<crate::PlaylistCatalogTaxonomy> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistCatalog,
        ))
    }

    async fn playlist(&self, _id: &str, _account: Option<&str>) -> Result<Playlist> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistRead,
        ))
    }

    async fn playlist_tracks(&self, _id: &str, _request: &PageRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistRead,
        ))
    }

    async fn playlist_playable_items(
        &self,
        id: &str,
        request: &PageRequest,
    ) -> Result<Page<PlaylistPlayableItem>> {
        let page = self.playlist_tracks(id, request).await?;
        Ok(Page {
            items: page
                .items
                .into_iter()
                .map(PlaylistPlayableItem::Track)
                .collect(),
            pagination: page.pagination,
        })
    }

    async fn playlist_source(
        &self,
        id: &str,
        source_type: &str,
        account: Option<&str>,
    ) -> Result<Playlist> {
        if source_type == "playlist" {
            return self.playlist(id, account).await;
        }
        Err(TuneWeaveError::new(
            ErrorCode::CapabilityNotSupported,
            format!(
                "{} does not support playlist source type {source_type}",
                self.platform()
            ),
        )
        .with_platform(self.platform())
        .with_details(serde_json::json!({ "source_type": source_type })))
    }

    async fn playlist_source_items(
        &self,
        id: &str,
        source_type: &str,
        request: &PageRequest,
    ) -> Result<Page<PlaylistPlayableItem>> {
        if source_type == "playlist" {
            return self.playlist_playable_items(id, request).await;
        }
        Err(TuneWeaveError::new(
            ErrorCode::CapabilityNotSupported,
            format!(
                "{} does not support playlist source type {source_type}",
                self.platform()
            ),
        )
        .with_platform(self.platform())
        .with_details(serde_json::json!({ "source_type": source_type })))
    }

    async fn set_playlist_subscription(
        &self,
        _id: &str,
        _subscribed: bool,
        _account: Option<&str>,
    ) -> Result<SubscriptionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistSubscriptionWrite,
        ))
    }

    async fn create_playlist(
        &self,
        _request: &PlaylistCreateRequest,
    ) -> Result<PlaylistMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    async fn update_playlist(
        &self,
        _id: &str,
        _request: &PlaylistUpdateRequest,
    ) -> Result<PlaylistMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    /// Changes visibility without changing the playlist's other metadata.
    async fn update_playlist_visibility(
        &self,
        _id: &str,
        _request: &PlaylistVisibilityUpdateRequest,
    ) -> Result<PlaylistMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistVisibilityWrite,
        ))
    }

    async fn delete_playlists(
        &self,
        _request: &PlaylistDeleteRequest,
    ) -> Result<PlaylistDeleteResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    async fn mutate_playlist_items(
        &self,
        _id: &str,
        _action: PlaylistItemMutationAction,
        _request: &PlaylistItemMutationRequest,
    ) -> Result<PlaylistItemMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    async fn playlist_track_occurrences(
        &self,
        _id: &str,
        _request: &PageRequest,
    ) -> Result<Page<PlaylistTrackOccurrence>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistOccurrenceRead,
        ))
    }

    async fn reorder_playlist_occurrences(
        &self,
        _id: &str,
        _request: &PlaylistOccurrenceOrderRequest,
    ) -> Result<PlaylistOccurrenceOrderResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistOccurrenceWrite,
        ))
    }

    async fn reorder_playlist_tracks(
        &self,
        _id: &str,
        _request: &PlaylistTrackOrderRequest,
    ) -> Result<PlaylistTrackOrderResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    async fn reorder_account_playlists(
        &self,
        _request: &PlaylistOrderRequest,
    ) -> Result<PlaylistOrderResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    /// Reorders the collected playlist directory, distinct from self-created lists.
    async fn reorder_collected_playlists(
        &self,
        _request: &PlaylistOrderRequest,
    ) -> Result<PlaylistOrderResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistCollectionOrderWrite,
        ))
    }

    async fn update_playlist_cover(
        &self,
        _id: &str,
        _request: &ImageUploadRequest,
    ) -> Result<PlaylistCoverUpdateResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistWrite,
        ))
    }

    async fn account_playlists(&self, _request: &PageRequest) -> Result<Page<Playlist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountPlaylists,
        ))
    }

    async fn account_playlist_submissions(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<crate::PlaylistSubmission>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountPlaylistSubmissions,
        ))
    }

    async fn submit_playlist(
        &self,
        _id: &str,
        _request: &crate::PlaylistSubmissionRequest,
    ) -> Result<crate::PlaylistSubmissionResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistSubmissionWrite,
        ))
    }

    async fn delete_playlist_submission_records(
        &self,
        _id: &str,
        _request: &crate::PlaylistSubmissionRecordDeleteRequest,
    ) -> Result<crate::PlaylistSubmissionRecordDeleteResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistSubmissionRecordDelete,
        ))
    }

    async fn account_purchased_tracks(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<crate::PurchasedTrack>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountPurchasedTracks,
        ))
    }

    async fn account_purchased_albums(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<crate::PurchasedAlbum>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountPurchasedAlbums,
        ))
    }

    async fn account_albums(&self, _request: &PageRequest) -> Result<Page<Album>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountAlbums,
        ))
    }

    async fn user_favorite_albums(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<Album>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountAlbums,
        ))
    }

    async fn account_digital_albums(&self, _request: &PageRequest) -> Result<Page<DigitalAlbum>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountDigitalAlbums,
        ))
    }

    async fn user_favorite_digital_albums(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<DigitalAlbum>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountDigitalAlbums,
        ))
    }

    async fn account_videos(&self, _request: &PageRequest) -> Result<Page<Video>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountVideos,
        ))
    }

    async fn user_favorite_videos(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<Video>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountVideos,
        ))
    }

    async fn account_radio_stations(&self, _request: &PageRequest) -> Result<Page<RadioStation>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountRadioStations,
        ))
    }

    async fn account_styled_radio_stations(
        &self,
        _request: &StyledRadioStationLibraryRequest,
    ) -> Result<Page<RadioStation>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountStyledRadioStations,
        ))
    }

    async fn account_podcasts(&self, _request: &PageRequest) -> Result<Page<Podcast>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountPodcasts,
        ))
    }

    async fn account_created_podcasts(&self, _request: &PageRequest) -> Result<Page<Podcast>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCreatedPodcasts,
        ))
    }

    async fn account_following_artists(&self, _request: &PageRequest) -> Result<Page<Artist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountFollowingArtists,
        ))
    }

    async fn user_following_artists(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<Artist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountFollowingArtists,
        ))
    }

    async fn account_artist_new_videos(
        &self,
        _request: &ArtistUpdatesRequest,
    ) -> Result<Page<Video>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountArtistNewVideos,
        ))
    }

    async fn account_artist_new_tracks(
        &self,
        _request: &ArtistUpdatesRequest,
    ) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountArtistNewTracks,
        ))
    }

    async fn account_artist_new_works(
        &self,
        _request: &ArtistWorksRequest,
    ) -> Result<Page<ArtistWorkUpdate>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountArtistNewWorks,
        ))
    }

    async fn account_artist_new_tracks_play_all(
        &self,
        _account: Option<&str>,
    ) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountArtistNewTracksPlayAll,
        ))
    }

    async fn favorite_tracks(&self, _request: &PageRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Favorites,
        ))
    }

    async fn favorite_playlist(&self, _account: Option<&str>) -> Result<Playlist> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Favorites,
        ))
    }

    async fn user_favorite_tracks(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Favorites,
        ))
    }

    async fn user_favorite_playlist(
        &self,
        _user_id: &str,
        _account: Option<&str>,
    ) -> Result<Playlist> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Favorites,
        ))
    }

    async fn favorite_intelligence(
        &self,
        _request: &FavoriteIntelligenceRequest,
    ) -> Result<FavoriteIntelligenceQueue> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::FavoriteIntelligence,
        ))
    }

    async fn user_created_playlists(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<Playlist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistRead,
        ))
    }

    async fn user_favorite_playlists(
        &self,
        _user_id: &str,
        _request: &PageRequest,
    ) -> Result<Page<Playlist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlaylistRead,
        ))
    }

    async fn account_history(
        &self,
        _request: &PlaybackHistoryRequest,
    ) -> Result<Page<PlaybackHistoryEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ListeningHistory,
        ))
    }

    async fn user_history(
        &self,
        _user_id: &str,
        _request: &PlaybackHistoryRequest,
    ) -> Result<Page<PlaybackHistoryEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ListeningHistory,
        ))
    }

    async fn recent_track_history(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<RecentTrackHistoryEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecentTrackHistory,
        ))
    }

    /// Provider-native music wall content. Duration units remain provider-owned.
    async fn music_wall(
        &self,
        _user_id: Option<&str>,
        _account: Option<&str>,
    ) -> Result<serde_json::Value> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::MusicWall,
        ))
    }

    async fn sound_power(
        &self,
        _query: &crate::SoundPowerQuery,
        _account: Option<&str>,
    ) -> Result<serde_json::Value> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SoundPower,
        ))
    }

    async fn recent_album_history(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<RecentAlbumHistoryEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecentAlbumHistory,
        ))
    }

    async fn recent_playlist_history(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<RecentPlaylistHistoryEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecentPlaylistHistory,
        ))
    }

    async fn recent_podcast_episode_history(
        &self,
        _request: &PageRequest,
    ) -> Result<Page<PodcastEpisodePlaybackHistoryEntry>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecentPodcastEpisodeHistory,
        ))
    }

    async fn migu_curated_playlists(&self, _account: Option<&str>) -> Result<serde_json::Value> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountPlaylists,
        ))
    }

    async fn migu_cloud_list(
        &self,
        _account: Option<&str>,
        _start: u32,
    ) -> Result<serde_json::Value> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudRead,
        ))
    }

    async fn migu_song_identifiers(&self, _song_id: &str) -> Result<crate::MiguSongIdentifiers> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SongIdLookup,
        ))
    }
    async fn migu_tracks_by_song_ids(&self, _ids: &[String]) -> Result<Vec<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SongIdLookup,
        ))
    }

    async fn recommended_tracks(&self, _request: &RecommendationRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Recommendations,
        ))
    }

    async fn recommendation_styles(
        &self,
        _account: Option<&str>,
    ) -> Result<Vec<crate::RecommendationStyleCategory>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationStyles,
        ))
    }
    async fn recommendation_style_selection(
        &self,
        _account: Option<&str>,
    ) -> Result<crate::RecommendationStyleSelection> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationStyles,
        ))
    }
    async fn update_recommendation_style(
        &self,
        _selection: &crate::RecommendationStyleSelection,
        _account: Option<&str>,
    ) -> Result<crate::RecommendationStyleSelection> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationStyleWrite,
        ))
    }
    async fn style_recommended_tracks(&self, _request: &PageRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationStyles,
        ))
    }
    async fn recommendation_history_dates(
        &self,
        _account: Option<&str>,
    ) -> Result<RecommendationHistoryDates> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationHistory,
        ))
    }

    async fn recommendation_history_tracks(
        &self,
        _request: &RecommendationHistoryRequest,
    ) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationHistory,
        ))
    }

    async fn daily_recommended_tracks_v1(&self, _request: &PageRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Recommendations,
        ))
    }

    async fn recommendation_feed(
        &self,
        _request: &RecommendationFeedRequest,
    ) -> Result<RecommendationFeed> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationFeed,
        ))
    }

    async fn recommended_playlists(
        &self,
        _request: &RecommendationRequest,
    ) -> Result<Page<Playlist>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Recommendations,
        ))
    }

    async fn recommended_videos(
        &self,
        _request: &VideoRecommendationRequest,
    ) -> Result<Page<Video>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::VideoRecommendations,
        ))
    }

    async fn recommended_podcast_episodes(
        &self,
        _request: &PodcastEpisodeRecommendationRequest,
    ) -> Result<Page<PodcastEpisode>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PodcastEpisodeRecommendations,
        ))
    }

    async fn personal_fm(&self, _request: &PersonalFmRequest) -> Result<Page<Track>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PersonalFm,
        ))
    }

    async fn dislike_recommendation(
        &self,
        _request: &RecommendationDislikeRequest,
    ) -> Result<RecommendationDislikeResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationFeedback,
        ))
    }

    async fn account_dislikes(
        &self,
        _request: &AccountDislikeListRequest,
    ) -> Result<AccountDislikeList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountDislikes,
        ))
    }

    async fn recommendation_dislikes(
        &self,
        _account: Option<&str>,
    ) -> Result<RecommendationDislikeList> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::RecommendationDislikeList,
        ))
    }

    async fn add_account_dislikes(
        &self,
        _request: &AccountDislikeMutationRequest,
    ) -> Result<AccountDislikeMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountDislikeWrite,
        ))
    }

    async fn remove_account_dislikes(
        &self,
        _request: &AccountDislikeMutationRequest,
    ) -> Result<AccountDislikeMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountDislikeWrite,
        ))
    }

    async fn clear_account_dislike_tracks(
        &self,
        _account: Option<&str>,
    ) -> Result<AccountDislikeMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountDislikeWrite,
        ))
    }

    async fn lyrics(&self, _id: &str, _account: Option<&str>) -> Result<Lyrics> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Lyrics,
        ))
    }

    async fn lyrics_with_options(&self, id: &str, request: &LyricsRequest) -> Result<Lyrics> {
        self.lyrics(id, request.account.as_deref()).await
    }

    async fn singing_annotations_availability(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<SingingAnnotationsAvailability> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Lyrics,
        ))
    }

    async fn multi_style_lyric_translations(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<MultiStyleLyricTranslations> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Lyrics,
        ))
    }

    async fn ai_lyric_dictionary_availability(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<AiLyricDictionaryAvailability> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Lyrics,
        ))
    }

    async fn ai_lyric_dictionary(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<AiLyricDictionary> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::Lyrics,
        ))
    }

    async fn audio_cdn_dispatch(&self, _account: Option<&str>) -> Result<AudioCdnDispatch> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioCdnDispatch,
        ))
    }

    async fn audio_files(&self, _request: &AudioFileRequest) -> Result<AudioFileBatch> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioFileAccess,
        ))
    }

    async fn stream(&self, _track: &Track, _request: &StreamRequest) -> Result<MediaStream> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioStream,
        ))
    }

    async fn audio_content(
        &self,
        _track: &Track,
        _request: &StreamRequest,
    ) -> Result<AudioContent> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioStream,
        ))
    }

    /// Full downloadable bytes. Implementations must check download rights;
    /// the default must never reuse playback authorization or `audio_content`.
    async fn audio_download_content(
        &self,
        _track: &Track,
        _request: &StreamRequest,
    ) -> Result<AudioContent> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioDownload,
        ))
    }

    async fn streams(&self, tracks: &[Track], request: &StreamRequest) -> Result<StreamBatch> {
        let mut outcomes = Vec::with_capacity(tracks.len());
        for track in tracks {
            match self.stream(track, request).await {
                Ok(stream) => outcomes.push(StreamOutcome {
                    track_ref: track.resource_ref.clone(),
                    status: ResolutionStatus::Success,
                    stream: Some(stream),
                    error_code: None,
                    error: None,
                    extensions: Extensions::new(),
                }),
                Err(error) => {
                    self.discard_response_credential_after_error(error.code)?;
                    outcomes.push(StreamOutcome {
                        track_ref: track.resource_ref.clone(),
                        status: stream_error_status(error.code),
                        stream: None,
                        error_code: Some(error.code),
                        error: Some(error.message),
                        extensions: Extensions::from([("details".to_owned(), error.details)]),
                    });
                }
            }
        }
        Ok(StreamBatch {
            outcomes,
            extensions: Extensions::new(),
        })
    }

    /// Whether downloading needs a separate provider authorization for this account scope.
    ///
    /// When true, a stream URL (including a full, untruncated stream) is not a download
    /// grant. Consumers must call `download` and honor its result without converting a
    /// denied download back into a successful stream-based download.
    fn requires_download_authorization(&self, _account: Option<&str>) -> bool {
        false
    }

    async fn download(&self, _track: &Track, _request: &StreamRequest) -> Result<MediaDownload> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AudioDownload,
        ))
    }

    async fn start_qr_login(&self, _login_type: Option<&str>) -> Result<ProviderQrStart> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::QrLogin,
        ))
    }

    async fn start_qr_login_with_mode(
        &self,
        login_type: Option<&str>,
        mode: CredentialMode,
    ) -> Result<ProviderQrStart> {
        self.require_credential_mode(mode)?;
        self.start_qr_login(login_type).await
    }

    /// Bind the destination alias when creating a QR transaction where supported.
    /// The default preserves providers whose existing implementation binds at polling.
    async fn start_qr_login_for_account(
        &self,
        login_type: Option<&str>,
        _account: &str,
        mode: CredentialMode,
    ) -> Result<ProviderQrStart> {
        self.start_qr_login_with_mode(login_type, mode).await
    }

    /// Start a QR flow with optional browser context supplied by the calling
    /// client. Providers that do not need it keep their existing behavior.
    async fn start_qr_login_for_account_with_context(
        &self,
        login_type: Option<&str>,
        account: &str,
        mode: CredentialMode,
        _client_context: Option<serde_json::Value>,
    ) -> Result<ProviderQrStart> {
        self.start_qr_login_for_account(login_type, account, mode)
            .await
    }

    async fn poll_qr_login(
        &self,
        _provider_transaction_id: &str,
        _account: &str,
    ) -> Result<ProviderQrPoll> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::QrLogin,
        ))
    }

    async fn poll_qr_login_with_mode(
        &self,
        provider_transaction_id: &str,
        account: &str,
        mode: CredentialMode,
    ) -> Result<ProviderQrPoll> {
        self.require_credential_mode(mode)?;
        self.poll_qr_login(provider_transaction_id, account).await
    }

    /// Continues an existing QR transaction without changing its account or ownership.
    async fn verify_qr_login(
        &self,
        _provider_transaction_id: &str,
        _account: &str,
        _mode: CredentialMode,
        _action: &crate::QrVerificationAction,
    ) -> Result<ProviderQrPoll> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::QrLoginVerification,
        ))
    }

    async fn password_login(&self, _request: &PasswordLoginRequest) -> Result<AccountProfile> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PasswordLogin,
        ))
    }

    async fn password_login_with_mode(
        &self,
        request: &PasswordLoginRequest,
        mode: CredentialMode,
    ) -> Result<ProviderAuthResult> {
        self.require_credential_mode(mode)?;
        Ok(ProviderAuthResult::server_managed(
            self.password_login(request).await?,
        ))
    }

    /// Verifies an imported credential with the platform before storing or returning it.
    /// A successful import starts a new login generation, with the requested ownership.
    async fn import_credential(
        &self,
        _request: &crate::CredentialImportRequest,
        _mode: CredentialMode,
    ) -> Result<ProviderAuthResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CredentialImport,
        ))
    }

    /// Starts password authentication, retaining no password in a pending challenge receipt.
    /// The default adapter preserves providers with a single-step password flow.
    async fn begin_password_login(
        &self,
        request: &PasswordLoginRequest,
        mode: CredentialMode,
    ) -> Result<crate::PasswordLoginProgress> {
        self.password_login_with_mode(request, mode)
            .await
            .map(crate::PasswordLoginProgress::Confirmed)
    }

    /// Starts password authentication with client browser context when a provider's
    /// documented human challenge requires it. Existing providers reject this context.
    async fn begin_password_login_with_context(
        &self,
        request: &PasswordLoginRequest,
        context: Option<&crate::PasswordLoginContext>,
        mode: CredentialMode,
    ) -> Result<crate::PasswordLoginProgress> {
        if context.is_some() {
            return Err(TuneWeaveError::invalid_request(
                "This provider does not accept password login browser context",
            )
            .with_platform(self.platform()));
        }
        self.begin_password_login(request, mode).await
    }

    async fn advance_password_login(
        &self,
        _challenge: &crate::ProviderPasswordChallenge,
        _action: &crate::PasswordChallengeAction,
    ) -> Result<crate::PasswordLoginProgress> {
        Err(TuneWeaveError::invalid_request(
            "This provider does not support password challenge actions",
        )
        .with_platform(self.platform()))
    }

    async fn start_auth_challenge(&self, _request: &AuthChallengeRequest) -> Result<()> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PhoneLogin,
        ))
    }

    async fn start_auth_challenge_with_mode(
        &self,
        request: &AuthChallengeRequest,
        mode: CredentialMode,
    ) -> Result<()> {
        request.reject_account_creation_option(self.platform())?;
        self.require_credential_mode(mode)?;
        self.start_auth_challenge(request).await
    }

    /// Sends a challenge and returns the receipt required by `complete_auth_challenge`.
    /// The default adapter preserves existing stateless provider implementations.
    async fn begin_auth_challenge(
        &self,
        request: &AuthChallengeRequest,
        mode: CredentialMode,
    ) -> Result<crate::ProviderAuthChallenge> {
        self.start_auth_challenge_with_mode(request, mode).await?;
        Ok(crate::ProviderAuthChallenge::stateless(
            self.platform(),
            request.clone(),
            mode,
        ))
    }

    /// Verifies the original receipt without accepting a different principal or ownership.
    /// Providers issuing stateful receipts must override this method and enforce one-time use.
    async fn complete_auth_challenge(
        &self,
        challenge: &crate::ProviderAuthChallenge,
        code: &str,
    ) -> Result<ProviderAuthResult> {
        if challenge.platform() != self.platform() || challenge.provider_transaction_id().is_some()
        {
            return Err(TuneWeaveError::invalid_request(
                "Authentication challenge does not belong to this provider protocol",
            )
            .with_platform(self.platform()));
        }
        self.verify_auth_challenge_with_mode(challenge.request(), code, challenge.credential_mode())
            .await
    }

    /// Reads a receipt's current nonterminal state without sending another challenge.
    /// Stateful providers with additional verification must override this method.
    async fn auth_challenge_status(
        &self,
        challenge: &crate::ProviderAuthChallenge,
    ) -> Result<crate::AuthChallengeStatus> {
        if challenge.platform() != self.platform() {
            return Err(
                TuneWeaveError::invalid_request("Challenge platform does not match")
                    .with_platform(self.platform()),
            );
        }
        Ok(crate::AuthChallengeStatus::Waiting)
    }

    /// Continues the original transaction; only Confirmed can contain credentials.
    async fn advance_auth_challenge(
        &self,
        challenge: &crate::ProviderAuthChallenge,
        action: &crate::AuthChallengeAction,
    ) -> Result<crate::AuthChallengeProgress> {
        match action {
            crate::AuthChallengeAction::SubmitCode { code } => self
                .complete_auth_challenge(challenge, code)
                .await
                .map(crate::AuthChallengeProgress::Confirmed),
            _ => Err(TuneWeaveError::invalid_request(
                "This provider does not support the requested challenge action",
            )
            .with_platform(self.platform())),
        }
    }

    async fn validate_auth_challenge(
        &self,
        _request: &AuthChallengeRequest,
        _code: &str,
    ) -> Result<AuthChallengeValidation> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::ChallengeValidation,
        ))
    }

    async fn send_auth_security_challenge(
        &self,
        _request: &AuthSecurityChallengeRequest,
    ) -> Result<AuthChallengeDelivery> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountSecurityChallenge,
        ))
    }

    async fn country_calling_codes(
        &self,
        _request: &CountryCallingCodeListRequest,
    ) -> Result<Vec<CountryCallingCodeGroup>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CountryCallingCodes,
        ))
    }

    async fn auth_principal_status(
        &self,
        _request: &AuthPrincipalStatusRequest,
    ) -> Result<AuthPrincipalStatus> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PrincipalStatus,
        ))
    }

    async fn verify_auth_challenge(
        &self,
        _request: &AuthChallengeRequest,
        _code: &str,
    ) -> Result<AccountProfile> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PhoneLogin,
        ))
    }

    async fn verify_auth_challenge_with_mode(
        &self,
        request: &AuthChallengeRequest,
        code: &str,
        mode: CredentialMode,
    ) -> Result<ProviderAuthResult> {
        request.reject_account_creation_option(self.platform())?;
        self.require_credential_mode(mode)?;
        Ok(ProviderAuthResult::server_managed(
            self.verify_auth_challenge(request, code).await?,
        ))
    }

    async fn logout(&self, _account: &str) -> Result<bool> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SessionManagement,
        ))
    }

    async fn logout_with_ownership(
        &self,
        account: &str,
        source_credential: Option<&ProviderCredential>,
        mode: CredentialMode,
    ) -> Result<ProviderLogoutResult> {
        if source_credential.is_some() || mode != CredentialMode::Server {
            return Err(TuneWeaveError::unsupported(
                self.platform(),
                Capability::CallerManagedCredentials,
            ));
        }
        Ok(ProviderLogoutResult {
            removed: self.logout(account).await?,
            caller_credential_discard_required: false,
        })
    }

    async fn session_profile(&self, _account: &str) -> Result<AccountProfile> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SessionManagement,
        ))
    }

    /// Explicitly revoke the selected upstream session, independently of local logout.
    async fn revoke_session_with_ownership(
        &self,
        _account: &str,
        _source_credential: Option<&ProviderCredential>,
        _mode: CredentialMode,
    ) -> Result<crate::ProviderSessionRevocationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SessionRevocation,
        ))
    }

    async fn refresh_session(&self, _account: &str) -> Result<AccountProfile> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::SessionManagement,
        ))
    }

    async fn refresh_session_with_ownership(
        &self,
        account: &str,
        source_credential: Option<&ProviderCredential>,
        mode: CredentialMode,
    ) -> Result<ProviderAuthResult> {
        if source_credential.is_some() || mode != CredentialMode::Server {
            return Err(TuneWeaveError::unsupported(
                self.platform(),
                Capability::CallerManagedCredentials,
            ));
        }
        Ok(ProviderAuthResult::server_managed(
            self.refresh_session(account).await?,
        ))
    }

    async fn upload_account_avatar(
        &self,
        _request: &ImageUploadRequest,
    ) -> Result<ImageUploadResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountAvatarWrite,
        ))
    }

    async fn upload_cloud_track(&self, _request: &CloudUploadRequest) -> Result<CloudUploadResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudUpload,
        ))
    }

    async fn cloud_upload_ticket(
        &self,
        _request: &CloudUploadTicketRequest,
    ) -> Result<CloudUploadTicket> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudDirectUpload,
        ))
    }

    /// Stateful direct-upload planning. No provider-specific response parsing belongs in clients.
    async fn begin_cloud_upload_transfer(
        &self,
        _request: &crate::CloudUploadTransferRequest,
    ) -> Result<crate::CloudUploadTransfer> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudUploadTransfer,
        ))
    }
    async fn cloud_upload_transfer(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<crate::CloudUploadTransfer> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudUploadTransfer,
        ))
    }
    async fn advance_cloud_upload_transfer(
        &self,
        _id: &str,
        _response: &crate::CloudUploadStepResponse,
        _account: Option<&str>,
    ) -> Result<crate::CloudUploadTransfer> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudUploadTransfer,
        ))
    }
    async fn cancel_cloud_upload_transfer(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<bool> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudUploadTransfer,
        ))
    }
    async fn publish_cloud_upload_transfer(
        &self,
        _id: &str,
        _metadata: &crate::CloudUploadPublishMetadata,
        _account: Option<&str>,
    ) -> Result<CloudUploadResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudUploadTransfer,
        ))
    }

    async fn complete_cloud_upload(
        &self,
        _request: &CloudUploadCompleteRequest,
    ) -> Result<CloudUploadResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudDirectUpload,
        ))
    }

    async fn import_cloud_track(&self, _request: &CloudImportRequest) -> Result<CloudImportResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudImport,
        ))
    }

    async fn cloud_lyrics(&self, _request: &CloudLyricsRequest) -> Result<Lyrics> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudLyrics,
        ))
    }

    async fn match_cloud_track(&self, _request: &CloudMatchRequest) -> Result<CloudMatchResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudMatch,
        ))
    }

    async fn cloud_tracks(&self, _request: &PageRequest) -> Result<Page<CloudTrack>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudRead,
        ))
    }

    async fn cloud_track_details(
        &self,
        _request: &CloudTrackDetailRequest,
    ) -> Result<Vec<CloudTrack>> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudRead,
        ))
    }

    async fn delete_cloud_tracks(
        &self,
        _request: &CloudTrackDeleteRequest,
    ) -> Result<CloudTrackDeleteResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudDelete,
        ))
    }

    async fn download_cloud_track(
        &self,
        _id: &str,
        _account: Option<&str>,
    ) -> Result<MediaDownload> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::AccountCloudDownload,
        ))
    }

    async fn post_comment(&self, _request: &CommentWriteRequest) -> Result<CommentMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentWrite,
        ))
    }

    async fn delete_comment(
        &self,
        _request: &CommentDeleteRequest,
    ) -> Result<CommentMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentWrite,
        ))
    }

    async fn comments(&self, _request: &CommentListRequest) -> Result<CommentPage> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentsRead,
        ))
    }

    async fn comment_reactions(
        &self,
        _request: &CommentReactionListRequest,
    ) -> Result<CommentReactionPage> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentReactionsRead,
        ))
    }

    async fn set_comment_reaction(
        &self,
        _request: &CommentReactionMutationRequest,
    ) -> Result<CommentReactionMutationResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentReactionsWrite,
        ))
    }

    async fn report_comment(&self, _request: &CommentReportRequest) -> Result<CommentReportResult> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentReportsWrite,
        ))
    }

    async fn comment_thread_stats(
        &self,
        _request: &CommentThreadStatsRequest,
    ) -> Result<CommentThreadStatsBatch> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::CommentThreadStats,
        ))
    }

    async fn platform_api(&self, _request: &PlatformApiRequest) -> Result<serde_json::Value> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlatformApi,
        ))
    }

    async fn platform_batch(&self, _request: &PlatformBatchRequest) -> Result<serde_json::Value> {
        Err(TuneWeaveError::unsupported(
            self.platform(),
            Capability::PlatformBatch,
        ))
    }
}

fn search_capability(kind: SearchKind) -> Capability {
    match kind {
        SearchKind::Track => Capability::SearchTracks,
        SearchKind::Album => Capability::SearchAlbums,
        SearchKind::Artist => Capability::SearchArtists,
        SearchKind::Playlist => Capability::SearchPlaylists,
        SearchKind::User => Capability::SearchUsers,
        SearchKind::Mv => Capability::SearchMvs,
        SearchKind::Lyric => Capability::SearchLyrics,
        SearchKind::RadioStation => Capability::SearchRadioStations,
        SearchKind::Podcast => Capability::SearchPodcasts,
        SearchKind::Video => Capability::SearchVideos,
        SearchKind::Mixed => Capability::SearchMixed,
        SearchKind::Voice => Capability::SearchVoices,
        SearchKind::Ringtone => Capability::SearchRingtones,
    }
}

fn stream_error_status(code: ErrorCode) -> ResolutionStatus {
    match code {
        ErrorCode::AuthenticationRequired => ResolutionStatus::AuthenticationRequired,
        ErrorCode::PermissionDenied => ResolutionStatus::PermissionDenied,
        ErrorCode::MatchRejected => ResolutionStatus::NoMatch,
        ErrorCode::CapabilityNotSupported
        | ErrorCode::PlatformUnavailable
        | ErrorCode::ResourceNotFound => ResolutionStatus::Unavailable,
        ErrorCode::InvalidRequest
        | ErrorCode::Conflict
        | ErrorCode::RateLimited
        | ErrorCode::UpstreamError
        | ErrorCode::UpstreamTimeout
        | ErrorCode::InternalError => ResolutionStatus::UpstreamError,
    }
}
