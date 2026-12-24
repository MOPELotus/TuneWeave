use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::{
    Client, Proxy, StatusCode,
    header::{
        ACCEPT, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, LOCATION, USER_AGENT as USER_AGENT_HEADER,
    },
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tuneweave_core::{
    AccountCredentialStore, Album, AlbumSummary, ArtistSummary, AudioContent, DigitalAlbum,
    ErrorCode, Extensions, LyricContributor, Lyrics, Platform, Playlist, Quality, ResourceRef,
    Result, Track, TrackAvailability, TrackAvailabilityRequest, TuneWeaveError,
    UpstreamBusinessClass, UpstreamOutcome, UpstreamRequestSummary,
};
use url::Url;

use crate::bdms::{SodaBdmsSigner, is_passport_url, should_sign_url, signer_required_error};

mod account_album;
mod account_digital_albums;
mod account_media;
pub(crate) mod account_search;
pub(crate) use account_album::SodaAccountAlbum;
#[cfg(test)]
pub(crate) use account_album::test_fixture as test_account_album_fixture;
pub(crate) use account_digital_albums::{
    BACKEND as ACCOUNT_DIGITAL_ALBUMS_BACKEND, SodaAccountDigitalAlbums,
};
mod account_playlist;
mod artist;
pub(crate) mod artist_catalog;
mod artist_collection;
mod playlist_sort;
pub(crate) mod recent_history;
pub(crate) use account_media::SodaAccountTrack;
pub(crate) use account_playlist::SodaAccountPlaylistPage;
pub(crate) use artist_catalog::SodaArtistCatalogue;
mod catalog;
pub(crate) mod charts;
pub(crate) mod discovery;
mod lyrics;
pub(crate) mod membership;
mod music_wall;
pub(crate) mod player_info;
pub(crate) mod session_revocation;
mod suggestions;
pub(crate) use catalog::SodaCatalogKind;
#[cfg(test)]
pub(crate) use player_info::test_secondary_fixture;
pub(crate) use suggestions::validate_suggestion_query;

use crate::device::{SodaDeviceState, SodaDeviceStore};
use crate::identity::{
    SodaTrackIdentity, SodaTrackIdentityInput, classify_track_identity,
    parse_short_redirect_location,
};
use crate::media::{DecryptedSodaAudio, SodaAudioContainer, SodaAudioFormat, decrypt_cenc_audio};

pub(crate) const UPSTREAM_SEARCH_PAGE_SIZE: u32 = 20;
pub(crate) const SIGNED_TRACK_SEARCH_BACKEND: &str = "official_pc_signed_track_search";
pub(crate) const UPSTREAM_PLAYLIST_PAGE_SIZE: u32 = 100;
pub(crate) const UPSTREAM_ACCOUNT_PLAYLIST_PAGE_SIZE: u32 = 50;
pub(crate) const MAX_UPSTREAM_PLAYLIST_PAGES: u32 = 128;
const SEARCH_ENDPOINT: &str = "https://api.qishui.com/luna/search/track";
const SIGNED_TRACK_SEARCH_ENDPOINT: &str = "https://api.qishui.com/luna/pc/search/track";
const TRACK_DETAIL_ENDPOINT: &str = "https://beta-luna.douyin.com/luna/h5/seo_track";
const PLAYLIST_DETAIL_ENDPOINT: &str = "https://api.qishui.com/luna/pc/playlist/detail";
const ALBUM_SHARE_ENDPOINT: &str = "https://www.qishui.com/share/album";
const SODA_APP_ID: &str = "386088";
const MAX_API_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_MEDIA_RESPONSE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_LYRIC_CONTENT_BYTES: usize = 4 * 1024 * 1024;
const MAX_LYRIC_LINES: usize = 20_000;
const MAX_WORDS_PER_LINE: usize = 2_000;
const USER_AGENT: &str = "TuneWeave/0.1 (Soda public music provider)";

#[derive(Clone, Default)]
pub struct SodaConfig {
    pub proxy_url: Option<String>,
    pub device_path: Option<PathBuf>,
    pub credential_store: Option<Arc<dyn AccountCredentialStore>>,
}

impl fmt::Debug for SodaConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SodaConfig")
            .field(
                "proxy_url",
                &self.proxy_url.as_ref().map(|_| "[configured]"),
            )
            .field("device_path", &self.device_path)
            .field(
                "credential_store_configured",
                &self.credential_store.is_some(),
            )
            .finish()
    }
}

#[derive(Clone)]
pub struct SodaClient {
    http: Client,
    proxy_configured: bool,
    device: Arc<SodaDeviceStore>,
    anonymous_search_device: Arc<SodaDeviceStore>,
    bdms_signer: Option<SodaBdmsSigner>,
    #[cfg(test)]
    auth_origin: Option<Url>,
}

impl fmt::Debug for SodaClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SodaClient")
            .field("bdms_signer_configured", &self.bdms_signer.is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub(crate) struct SodaSearchPage {
    pub tracks: Vec<Track>,
    pub next_cursor: Option<u32>,
    pub has_more: bool,
}

#[derive(Debug)]
pub(crate) struct SodaPlaylistPage {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
    pub total: u64,
    pub raw_total: Option<u64>,
    pub updated_at: u64,
    pub next_cursor: Option<u64>,
    pub has_more: bool,
}

#[derive(Debug)]
pub(crate) struct SodaAlbumPage {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Serialize)]
struct SodaSearchQuery<'a> {
    q: &'a str,
    aid: &'static str,
    cursor: u32,
    count: u32,
    app_name: &'static str,
    device_platform: &'static str,
    version_name: &'static str,
    version_code: &'static str,
}

#[derive(Serialize)]
struct SodaTrackDetailQuery<'a> {
    track_id: &'a str,
    device_platform: &'static str,
}

#[derive(Serialize)]
struct SodaPlaylistDetailQuery<'a> {
    playlist_id: &'a str,
    cursor: u64,
    count: u32,
    aid: &'static str,
    device_platform: &'static str,
    channel: &'static str,
}

#[derive(Serialize)]
struct SodaAlbumShareQuery<'a> {
    album_id: &'a str,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaTrackDetailEnvelope {
    status_code: Option<i64>,
    status_msg: Option<Value>,
    status_info: SodaStatusInfo,
    track: Option<SodaTrack>,
    seo_track: Option<SodaSeoTrack>,
    risk_result: Option<i64>,
    lyric: SodaLyricPayload,
    track_player: Option<SodaTrackPlayer>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaSeoTrack {
    track: Option<SodaTrack>,
    lyric: SodaLyricPayload,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaLyricPayload {
    #[serde(rename = "type")]
    kind: Option<String>,
    content: String,
    translations: Option<SodaLyricTranslations>,
    lyric_contributor: Option<SodaLyricContributorPayload>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaLyricTranslations {
    cn: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct SodaLyricLanguageTranslations {
    #[serde(rename = "CHINESE")]
    chinese: Option<SodaChineseLyricTranslation>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct SodaChineseLyricTranslation {
    content: String,
    lyric_contributor: Option<SodaLyricContributorPayload>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct SodaLyricContributorPayload {
    user: Option<SodaLyricContributorUser>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct SodaLyricContributorUser {
    nickname: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct SodaTrackLyricPayload {
    #[serde(rename = "type")]
    kind: Option<String>,
    content: String,
    lang_translations: Option<SodaLyricLanguageTranslations>,
    lyric_contributor: Option<SodaLyricContributorPayload>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaTrackPlayer {
    expire_at: u64,
    media_id: String,
    video_model: Option<String>,
    url_player_info: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaVideoModel {
    status: i64,
    message: String,
    video_id: String,
    enable_ssl: bool,
    video_duration: f64,
    media_type: String,
    url_expire: u64,
    video_list: Vec<SodaVideoVariant>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaVideoVariant {
    main_url: String,
    backup_url: FlexibleStringList,
    video_meta: SodaVideoMeta,
    encrypt_info: SodaMediaEncryption,
}

#[derive(Default, Deserialize)]
#[serde(untagged)]
enum FlexibleStringList {
    One(String),
    Many(Vec<String>),
    #[default]
    Null,
}

impl FlexibleStringList {
    fn into_vec(self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value],
            Self::Many(values) => values,
            Self::Null => Vec::new(),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaVideoMeta {
    quality: String,
    vtype: String,
    bitrate: u64,
    size: u64,
    codec_type: String,
    real_bitrate: u64,
    audio_sample_rate: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaMediaEncryption {
    encrypt: bool,
    kid: String,
    spade_a: String,
    encryption_method: String,
}

#[derive(Clone, Serialize)]
struct SodaPublicMediaSpec {
    quality: String,
    format: String,
    codec: String,
    bitrate: u64,
    real_bitrate: u64,
    size: u64,
    sample_rate_hz: Option<u64>,
    encrypted: bool,
    encryption_method: Option<String>,
}

struct SodaAuthorizedVariant {
    main_url: String,
    backup_urls: Vec<String>,
    key_id: Option<String>,
    spade_a: Option<String>,
    spec: SodaPublicMediaSpec,
}

pub(crate) struct SodaPlayback {
    pub preview: bool,
    pub preview_start_ms: Option<u64>,
    pub preview_duration_ms: Option<u64>,
    pub duration_ms: u64,
    pub bitrate: u64,
    pub quality: Quality,
    pub codec: String,
    pub size: Option<u64>,
    pub platform_code: i64,
    pub encrypted: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaSearchEnvelope {
    status_code: Option<Value>,
    status_msg: Option<Value>,
    status_info: SodaStatusInfo,
    result_groups: Vec<SodaSearchGroup>,
    extra: SodaSearchExtra,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaStatusInfo {
    log_id: String,
    now: u64,
    now_ts_ms: u64,
    status_code: Option<Value>,
    status_msg: Option<Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaSearchExtra {
    empty_search: Option<u8>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistEnvelope {
    status_code: Option<i64>,
    status_msg: Option<Value>,
    status_info: SodaStatusInfo,
    has_more: Option<bool>,
    next_cursor: FlexibleText,
    playlist: Option<SodaPlaylistMetadata>,
    media_resources: Vec<SodaPlaylistResource>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistMetadata {
    id: String,
    title: String,
    public_title: String,
    desc: String,
    is_private: Option<bool>,
    url_cover: SodaImage,
    count_tracks: u64,
    owner: SodaPlaylistOwner,
    stats: SodaPlaylistStats,
    resource_cnt: SodaPlaylistResourceCount,
    create_time: u64,
    update_time: u64,
    review_status: String,
    #[serde(rename = "type")]
    playlist_type: i64,
    current_sort_type: i64,
    all_sort_types: Vec<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistOwner {
    id: String,
    nickname: String,
    public_name: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaPlaylistStats {
    count_collected: u64,
    count_shared: u64,
    count_commented: u64,
    count_played: u64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistResourceCount {
    track_cnt: u64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistResource {
    id: String,
    #[serde(rename = "type")]
    resource_type: String,
    entity: SodaPlaylistResourceEntity,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistResourceEntity {
    track_wrapper: SodaPlaylistTrackWrapper,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaPlaylistTrackWrapper {
    track: SodaTrack,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaRouterEnvelope {
    #[serde(rename = "loaderData")]
    loader_data: SodaRouterLoader,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaRouterLoader {
    album_page: SodaShareAlbumPage,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaShareAlbumPage {
    #[serde(rename = "albumInfo")]
    album_info: SodaAlbumMetadata,
    #[serde(rename = "trackList")]
    track_list: Vec<SodaTrack>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct SodaAlbumMetadata {
    id: String,
    name: String,
    artists: Vec<SodaArtist>,
    company: String,
    count_tracks: u64,
    url_cover: SodaImage,
    release_date: u64,
    pclines: Vec<String>,
    #[serde(rename = "hasError")]
    has_error: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaSearchGroup {
    id: String,
    next_cursor: FlexibleText,
    has_more: bool,
    data: Vec<SodaSearchItem>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaSearchItem {
    entity: SodaSearchEntity,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SodaSearchEntity {
    track: Option<SodaTrack>,
}

fn deserialize_vocal<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> std::result::Result<Option<i64>, D::Error> {
    Ok(Value::deserialize(decoder)?.as_i64())
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaTrack {
    id: String,
    name: String,
    duration: u64,
    #[serde(skip_serializing)]
    lyric: Option<SodaTrackLyricPayload>,
    vid: String,
    artists: Vec<SodaArtist>,
    album: SodaAlbum,
    bit_rates: Vec<SodaBitRate>,
    preview: Option<SodaPreview>,
    audition_info: Option<SodaAuditionInfo>,
    label_info: SodaLabelInfo,
    state: SodaTrackState,
    stats: SodaTrackStats,
    song_maker_team: SodaSongMakerTeam,
    media_type: String,
    chorus: Option<SodaTimedSegment>,
    first_vocal: Option<SodaTimedSegment>,
    lang_codes: Vec<String>,
    sharable_platforms: Vec<String>,
    tags: Vec<SodaTrackTag>,
    karaoke: SodaKaraoke,
    #[serde(default, deserialize_with = "deserialize_vocal")]
    vocal: Option<i64>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaArtist {
    id: String,
    name: String,
    simple_display_name: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaAlbum {
    id: String,
    name: String,
    release_date: i64,
    url_cover: SodaImage,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct SodaImage {
    uri: String,
    urls: Vec<String>,
    template_prefix: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaBitRate {
    br: u64,
    size: u64,
    quality: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaPreview {
    vid: String,
    start: u64,
    duration: u64,
    bit_rates: Vec<SodaBitRate>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaAuditionInfo {
    vid: String,
    start_time_ms: u64,
    duration_ms: u64,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaLabelInfo {
    only_vip_download: Option<bool>,
    only_vip_playable: Option<bool>,
    quality_only_vip_can_download: Vec<String>,
    quality_only_vip_can_play: Vec<String>,
    quality_map: BTreeMap<String, SodaQualityPolicy>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaQualityPolicy {
    play_detail: Option<SodaQualityBenefit>,
    download_detail: Option<SodaQualityBenefit>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaQualityBenefit {
    condition: String,
    need_vip: bool,
    need_purchase: bool,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaTrackState {
    offline: Option<bool>,
    is_collected: Option<bool>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaTrackStats {
    count_collected: u64,
    count_comment: u64,
    count_shared: u64,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaSongMakerTeam {
    composers: Vec<SodaCredit>,
    lyricists: Vec<SodaCredit>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaCredit {
    name: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaTimedSegment {
    start: u64,
    duration: u64,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaTrackTag {
    category: SodaTagLevel,
    first_level_tag: SodaTagLevel,
    second_level_tag: SodaTagLevel,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaTagLevel {
    tag_id: u64,
    tag_name: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct SodaKaraoke {
    supported: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(untagged)]
enum FlexibleText {
    Text(String),
    Unsigned(u64),
    Signed(i64),
    #[default]
    Null,
}

impl FlexibleText {
    fn to_u32(&self) -> Option<u32> {
        match self {
            Self::Text(value) => {
                canonical_nonnegative_decimal(value).and_then(|value| value.parse::<u32>().ok())
            }
            Self::Unsigned(value) => u32::try_from(*value).ok(),
            Self::Signed(value) => u32::try_from(*value).ok(),
            Self::Null => None,
        }
    }

    fn to_u64(&self) -> Option<u64> {
        match self {
            Self::Text(value) => {
                canonical_nonnegative_decimal(value).and_then(|value| value.parse::<u64>().ok())
            }
            Self::Unsigned(value) => Some(*value),
            Self::Signed(value) => u64::try_from(*value).ok(),
            Self::Null => None,
        }
    }
}

impl SodaClient {
    pub fn new(config: &SodaConfig) -> Result<Self> {
        let bdms_signer = SodaBdmsSigner::from_env()?;
        let mut builder = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .user_agent(USER_AGENT);
        if let Some(proxy_url) = config.proxy_url.as_deref() {
            let proxy = Proxy::all(proxy_url).map_err(|_| {
                soda_invalid_request("Soda proxy configuration is not a valid proxy URL")
            })?;
            builder = builder.proxy(proxy);
        }
        let http = builder.build().map_err(|_| {
            TuneWeaveError::new(ErrorCode::InternalError, "failed to build Soda HTTP client")
                .with_platform(Platform::Soda)
        })?;
        Ok(Self {
            http,
            proxy_configured: config.proxy_url.is_some(),
            device: Arc::new(SodaDeviceStore::new(config.device_path.clone())),
            anonymous_search_device: Arc::new(SodaDeviceStore::new(None)),
            bdms_signer,
            #[cfg(test)]
            auth_origin: None,
        })
    }

    /// Initializes the private device identity used by Soda account flows.
    /// Public anonymous music operations do not call this method.
    pub fn initialize_login_device(&self) -> Result<()> {
        self.device.initialize()
    }

    pub(crate) fn login_request(
        &self,
        method: reqwest::Method,
        url: Url,
    ) -> reqwest::RequestBuilder {
        self.http.request(method, self.request_target(url))
    }

    fn request_target(&self, url: Url) -> Url {
        #[cfg(test)]
        if let Some(origin) = &self.auth_origin {
            let mut target = origin.clone();
            target.set_path(url.path());
            target.set_query(url.query());
            return target;
        }
        url
    }

    pub(crate) async fn send_login_request(
        &self,
        builder: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let mut request = builder.build().map_err(soda_network_error)?;
        if request_requires_soda_signer(&request) {
            let signer = self
                .bdms_signer
                .as_ref()
                .ok_or_else(signer_required_error)?;
            if is_passport_url(request.url()) {
                let headers = soda_signing_headers(request.headers())?;
                let body = request
                    .body()
                    .map(|body| {
                        let bytes = body.as_bytes().ok_or_else(soda_signing_context_error)?;
                        std::str::from_utf8(bytes)
                            .map(str::to_owned)
                            .map_err(|_| soda_signing_context_error())
                    })
                    .transpose()?;
                let cookies = soda_cookie_context(request.headers().get(COOKIE))?;
                let signed_url = signer
                    .sign_passport(
                        request.method().as_str().to_owned(),
                        request.url().as_str().to_owned(),
                        headers,
                        body,
                        cookies,
                    )
                    .await?;
                *request.url_mut() = signed_url;
            } else {
                let device = self.login_device()?;
                let headers = soda_signing_headers(request.headers())?;
                let signed = signer
                    .sign(device.device_id, request.url().as_str().to_owned(), headers)
                    .await?;
                request.headers_mut().extend(signed);
            }
        }
        self.http.execute(request).await.map_err(soda_network_error)
    }

    #[cfg(test)]
    pub(crate) fn with_auth_test_origin(mut self, origin: Url) -> Self {
        assert_eq!(origin.host_str(), Some("127.0.0.1"));
        self.auth_origin = Some(origin);
        self
    }

    #[cfg(test)]
    pub(crate) fn with_track_search_test_signer(mut self, origin: &Url) -> Self {
        self.bdms_signer = Some(SodaBdmsSigner::test_remote(origin.as_str()));
        self
    }

    pub(crate) fn login_device(&self) -> Result<SodaDeviceState> {
        self.device.snapshot()
    }

    #[cfg(test)]
    pub(crate) fn test_client() -> Self {
        Self::new(&SodaConfig::default()).expect("build Soda test client")
    }

    pub(crate) async fn search_tracks_page(
        &self,
        query: &str,
        cursor: u32,
    ) -> Result<SodaSearchPage> {
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .http
                .get(self.request_target(Url::parse(SEARCH_ENDPOINT).expect("fixed Soda URL")))
                .query(&SodaSearchQuery {
                    q: query,
                    aid: SODA_APP_ID,
                    cursor,
                    count: UPSTREAM_SEARCH_PAGE_SIZE,
                    app_name: "luna",
                    device_platform: "android",
                    version_name: "19.8.0",
                    version_code: "100198030",
                })
                .send()
                .await
                .map_err(soda_network_error)?;
            http_status = Some(response.status());
            read_anonymous_track_search_response(response, cursor, "official_android_track_search")
                .await
        }
        .await;
        self.log_upstream_request(
            "search",
            "api.qishui.com",
            "/luna/search/track",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub(crate) fn has_track_search_signer(&self) -> bool {
        self.bdms_signer.is_some()
    }

    pub(crate) async fn signed_anonymous_track_search_page(
        &self,
        query: &str,
        cursor: u32,
        search_id: &str,
    ) -> Result<SodaSearchPage> {
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let signer = self
                .bdms_signer
                .as_ref()
                .ok_or_else(signer_required_error)?;
            let device = self.anonymous_search_device.snapshot()?;
            let mut url = Url::parse(SIGNED_TRACK_SEARCH_ENDPOINT).expect("fixed Soda URL");
            url.query_pairs_mut()
                .append_pair("aid", SODA_APP_ID)
                .append_pair("app_name", "luna_pc")
                .append_pair("region", "cn")
                .append_pair("geo_region", "cn")
                .append_pair("os_region", "cn")
                .append_pair("sim_region", "")
                .append_pair("device_id", &device.device_id)
                .append_pair("iid", &device.install_id)
                .append_pair("fp", &device.device_id)
                .append_pair("cdid", "")
                .append_pair("device_platform", "windows")
                .append_pair("device_type", "Windows")
                .append_pair("os_version", "Windows 10 Education")
                .append_pair("version_name", "3.8.0")
                .append_pair("version_code", "38000000")
                .append_pair("channel", "official")
                .append_pair("build_mode", "master")
                .append_pair("network_carrier", "")
                .append_pair("ac", "wifi")
                .append_pair("tz_name", "Asia/Shanghai")
                .append_pair("resolution", "")
                .append_pair("q", query)
                .append_pair("cursor", &cursor.to_string())
                .append_pair("search_id", search_id)
                .append_pair("search_method", "input")
                .append_pair("debug_params", "")
                .append_pair("from_search_id", "")
                .append_pair("search_scene", "");
            let mut request = self
                .http
                .get(url)
                .header(USER_AGENT_HEADER, "LunaPC/3.8.0")
                .header(ACCEPT, "application/json")
                .header("x-luna-background-type", "foreground")
                .header("x-luna-is-background-req", "0")
                .header("x-luna-is-local-user", "0")
                .build()
                .map_err(soda_network_error)?;
            let headers = soda_signing_headers(request.headers())?;
            let signed = signer
                .sign(device.device_id, request.url().as_str().to_owned(), headers)
                .await?;
            request.headers_mut().extend(signed);
            #[cfg(test)]
            {
                *request.url_mut() = self.request_target(request.url().clone());
            }
            let response = self
                .http
                .execute(request)
                .await
                .map_err(soda_network_error)?;
            http_status = Some(response.status());
            read_anonymous_track_search_response(response, cursor, SIGNED_TRACK_SEARCH_BACKEND)
                .await
        }
        .await;
        self.log_upstream_request(
            "signed_anonymous_track_search",
            "api.qishui.com",
            "/luna/pc/search/track",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub(crate) async fn playlist_page(
        &self,
        playlist_id: &str,
        cursor: u64,
        count: u32,
    ) -> Result<SodaPlaylistPage> {
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .http
                .get(PLAYLIST_DETAIL_ENDPOINT)
                .query(&SodaPlaylistDetailQuery {
                    playlist_id,
                    cursor,
                    count,
                    aid: SODA_APP_ID,
                    device_platform: "web",
                    channel: "pc_web",
                })
                .send()
                .await
                .map_err(soda_network_error)?;
            http_status = Some(response.status());
            let body = read_bounded_response(response, "Soda playlist detail").await?;
            parse_playlist_response(&body, playlist_id, cursor, count)
        }
        .await;
        self.log_upstream_request(
            "playlist_page",
            "api.qishui.com",
            "/luna/pc/playlist/detail",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub(crate) async fn album_page(&self, album_id: &str) -> Result<SodaAlbumPage> {
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .http
                .get(ALBUM_SHARE_ENDPOINT)
                .query(&SodaAlbumShareQuery { album_id })
                .send()
                .await
                .map_err(soda_network_error)?;
            http_status = Some(response.status());
            if !response.status().is_success() {
                return Err(soda_http_error(response.status()));
            }
            if response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| !value.to_ascii_lowercase().starts_with("text/html"))
            {
                return Err(soda_upstream_error(
                    "Soda album share page returned an unexpected content type",
                ));
            }
            let body = read_bounded_response(response, "Soda album share page").await?;
            parse_album_share_page(&body, album_id)
        }
        .await;
        self.log_upstream_request(
            "album_page",
            "www.qishui.com",
            "/share/album",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    async fn fetch_track_body(
        &self,
        identity: &SodaTrackIdentity,
        operation: &'static str,
    ) -> Result<Vec<u8>> {
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .http
                .get(TRACK_DETAIL_ENDPOINT)
                .query(&SodaTrackDetailQuery {
                    track_id: identity.id(),
                    device_platform: "web",
                })
                .send()
                .await
                .map_err(soda_network_error)?;
            http_status = Some(response.status());
            read_bounded_response(response, operation).await
        }
        .await;
        let (business_class, upstream_outcome) = match &outcome {
            Ok(_) => (
                UpstreamBusinessClass::NotInspected,
                UpstreamOutcome::Success,
            ),
            Err(error) => soda_upstream_classification(error),
        };
        self.emit_upstream_request(
            soda_track_v2_operation(operation),
            "beta-luna.douyin.com",
            "/luna/h5/seo_track",
            http_status,
            started,
            business_class,
            upstream_outcome,
        );
        outcome
    }

    pub(crate) async fn track_detail(&self, identity: &SodaTrackIdentity) -> Result<Track> {
        let body = self.fetch_track_body(identity, "Soda track detail").await?;
        parse_track_detail_response(&body, identity)
    }

    pub(crate) async fn lyrics(&self, identity: &SodaTrackIdentity) -> Result<Lyrics> {
        let body = self.fetch_track_body(identity, "Soda lyrics").await?;
        parse_lyrics_response(&body, identity)
    }

    pub(crate) async fn track_availability(
        &self,
        identity: &SodaTrackIdentity,
        request: &TrackAvailabilityRequest,
    ) -> Result<TrackAvailability> {
        let body = self
            .fetch_track_body(identity, "Soda track availability")
            .await?;
        self.availability_body(&body, identity, request).await
    }

    async fn availability_body(
        &self,
        body: &[u8],
        identity: &SodaTrackIdentity,
        request: &TrackAvailabilityRequest,
    ) -> Result<TrackAvailability> {
        let envelope = parse_track_envelope(body)?;
        let track = validate_media_track(&envelope, identity, "Soda availability")?;
        let model = if track.state.offline != Some(true) {
            if let Some(player) = &envelope.track_player {
                Some(self.player_model(player, envelope.status_info.now).await?)
            } else {
                None
            }
        } else {
            None
        };
        map_track_availability(envelope, identity, request, model)
    }

    pub(crate) async fn playback(
        &self,
        identity: &SodaTrackIdentity,
        requested_bitrate: u64,
    ) -> Result<SodaPlayback> {
        let media = self
            .authorized_media(identity, requested_bitrate, "Soda playback")
            .await?;
        media.deliverable_playback()
    }

    pub(crate) async fn audio_content(
        &self,
        identity: &SodaTrackIdentity,
        requested_bitrate: u64,
    ) -> Result<AudioContent> {
        let media = self
            .authorized_media(identity, requested_bitrate, "Soda audio content")
            .await?;
        self.deliver_audio_content(identity, media).await
    }

    async fn deliver_audio_content(
        &self,
        identity: &SodaTrackIdentity,
        media: ValidatedSodaMedia,
    ) -> Result<AudioContent> {
        let track_ref = identity.resource_ref()?;
        let bytes = self.download_authorized_variant(&media.selected).await?;
        let _received_bytes = bytes.len();
        let mut validation_phase = if media.selected.spec.encrypted {
            "cenc_authorization"
        } else {
            "unencrypted_container"
        };
        let validation_result = if media.selected.spec.encrypted {
            (|| {
                let spade_a = media.selected.spade_a.as_deref().ok_or_else(|| {
                    soda_upstream_error("Soda encrypted media omitted its authorization")
                })?;
                let key_id = media.selected.key_id.as_deref().ok_or_else(|| {
                    soda_upstream_error("Soda encrypted media omitted its key identifier")
                })?;
                validation_phase = "cenc_decrypt";
                let decrypted = decrypt_cenc_audio(bytes, spade_a, key_id)?;
                validation_phase = "cenc_plaintext";
                crate::media::plaintext::validate(decrypted.bytes, decrypted.format)
            })()
        } else {
            validate_unencrypted_audio(bytes, &media.selected.spec)
        };
        let decrypted = match validation_result {
            Ok(decrypted) => decrypted,
            Err(error) => {
                #[cfg(debug_assertions)]
                eprintln!(
                    "DIAGNOSTIC soda_audio_delivery_failed phase={} encrypted={} codec={} declared_bytes={} received_bytes={} error_code={}",
                    validation_phase,
                    media.selected.spec.encrypted,
                    diagnostic_soda_codec(&media.selected.spec.codec),
                    media.selected.spec.size,
                    _received_bytes,
                    error.code.as_str(),
                );
                return Err(error);
            }
        };
        let codec_validation = validate_decrypted_codec(&decrypted, &media.selected.spec.codec);
        #[cfg(debug_assertions)]
        if let Err(error) = &codec_validation {
            eprintln!(
                "DIAGNOSTIC soda_audio_delivery_failed phase=codec_identity encrypted={} codec={} declared_bytes={} received_bytes={} error_code={}",
                media.selected.spec.encrypted,
                diagnostic_soda_codec(&media.selected.spec.codec),
                media.selected.spec.size,
                _received_bytes,
                error.code.as_str(),
            );
        }
        codec_validation?;
        let (content_type, extension) = match decrypted.container {
            SodaAudioContainer::IsoBaseMedia => ("audio/mp4", "m4a"),
            SodaAudioContainer::Flac => ("audio/flac", "flac"),
        };
        Ok(AudioContent {
            track_ref,
            bytes: decrypted.bytes,
            content_type: content_type.to_owned(),
            filename: format!("soda-{}.{}", identity.id(), extension),
            trial: media.preview.then(|| tuneweave_core::TrialWindow {
                start_ms: media.preview_start_ms.expect("validated preview start"),
                end_ms: media.preview_start_ms.expect("validated preview start")
                    + media
                        .preview_duration_ms
                        .expect("validated preview duration"),
            }),
        })
    }

    async fn authorized_media(
        &self,
        identity: &SodaTrackIdentity,
        requested_bitrate: u64,
        operation: &'static str,
    ) -> Result<ValidatedSodaMedia> {
        let body = self.fetch_track_body(identity, operation).await?;
        parse_authorized_media(self, &body, identity, requested_bitrate, operation).await
    }

    async fn download_authorized_variant(&self, media: &SodaAuthorizedVariant) -> Result<Vec<u8>> {
        if media.spec.size > MAX_MEDIA_RESPONSE_BYTES {
            return Err(soda_upstream_error(
                "Soda media exceeds the local delivery size limit",
            ));
        }
        let mut last_error = None;
        for (index, url) in std::iter::once(&media.main_url)
            .chain(&media.backup_urls)
            .enumerate()
        {
            let started = Instant::now();
            let mut http_status = None;
            let outcome = async {
                // URLs have already passed the media allowlist. Never forward account cookies.
                let url = Url::parse(url)
                    .map_err(|_| soda_upstream_error("Soda media URL is invalid"))?;
                let response = self
                    .send_login_request(self.login_request(reqwest::Method::GET, url))
                    .await?;
                http_status = Some(response.status());
                read_bounded_media_response(response, media.spec.size).await
            }
            .await;
            let retry_count = u8::try_from(index).unwrap_or(u8::MAX);
            let (business_class, upstream_outcome) = match &outcome {
                Ok(_) => (UpstreamBusinessClass::Success, UpstreamOutcome::Success),
                Err(error) => soda_upstream_classification(error),
            };
            self.emit_upstream_request_with_retry(
                "authorized_media_download",
                "*-luna.douyinvod.com",
                "/{authorized_media_path}",
                http_status,
                started,
                retry_count,
                index > 0,
                business_class,
                upstream_outcome,
            );
            match outcome {
                Ok(bytes) => return Ok(bytes),
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| {
            soda_upstream_error("Soda media did not contain an available CDN source")
        }))
    }

    pub async fn resolve_track_identity(&self, input: &str) -> Result<SodaTrackIdentity> {
        let short_url = match classify_track_identity(input)? {
            SodaTrackIdentityInput::Direct(identity) => return Ok(identity),
            SodaTrackIdentityInput::ShortLink(url) => url,
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .http
                .head(short_url)
                .send()
                .await
                .map_err(soda_network_error)?;
            http_status = Some(response.status());
            if !response.status().is_redirection() {
                return Err(soda_upstream_error(
                    "Soda short link did not return a redirect",
                ));
            }
            let location = response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| {
                    soda_upstream_error("Soda short link omitted its redirect location")
                })?;
            parse_short_redirect_location(location).map_err(|_| {
                soda_upstream_error("Soda short link returned an untrusted destination")
            })
        }
        .await;
        self.log_upstream_request(
            "short_link_resolve",
            "qishui.douyin.com",
            "/s/{short_code}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn log_upstream_request<T>(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        outcome: &Result<T>,
    ) {
        let (business_class, upstream_outcome) = match outcome {
            Ok(_) => (UpstreamBusinessClass::Success, UpstreamOutcome::Success),
            Err(error) => soda_upstream_classification(error),
        };
        self.emit_upstream_request(
            operation,
            upstream_host,
            endpoint,
            http_status,
            started,
            business_class,
            upstream_outcome,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_upstream_request(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        business_class: UpstreamBusinessClass,
        outcome: UpstreamOutcome,
    ) {
        self.emit_upstream_request_with_retry(
            operation,
            upstream_host,
            endpoint,
            http_status,
            started,
            0,
            false,
            business_class,
            outcome,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_upstream_request_with_retry(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        retry_count: u8,
        fallback: bool,
        business_class: UpstreamBusinessClass,
        outcome: UpstreamOutcome,
    ) {
        UpstreamRequestSummary {
            provider: Platform::Soda,
            operation,
            upstream_host,
            endpoint,
            http_status: http_status.map(|status| status.as_u16()),
            business_class,
            duration: started.elapsed(),
            batch_size: None,
            retry_count,
            proxy: self.proxy_configured,
            fallback,
            outcome,
        }
        .emit();
    }
}

#[cfg(debug_assertions)]
fn diagnostic_soda_codec(codec: &str) -> &'static str {
    match codec.trim().to_ascii_lowercase().as_str() {
        "aac" => "aac",
        "alac" => "alac",
        "flac" => "flac",
        _ => "other",
    }
}

fn request_requires_soda_signer(request: &reqwest::Request) -> bool {
    is_passport_url(request.url())
        || (should_sign_url(request.url()) && request.headers().contains_key(COOKIE))
}

fn soda_signing_headers(headers: &reqwest::header::HeaderMap) -> Result<Vec<(String, String)>> {
    let mut output = Vec::with_capacity(headers.len());
    for (name, value) in headers {
        let value = value.to_str().map_err(|_| soda_signing_context_error())?;
        if !matches!(name.as_str(), "x-helios" | "x-medusa") {
            output.push((name.as_str().to_owned(), value.to_owned()));
        }
    }
    Ok(output)
}

fn soda_cookie_context(
    header: Option<&reqwest::header::HeaderValue>,
) -> Result<std::collections::BTreeMap<String, String>> {
    let Some(header) = header else {
        return Ok(std::collections::BTreeMap::new());
    };
    let header = header.to_str().map_err(|_| soda_signing_context_error())?;
    let mut cookies = std::collections::BTreeMap::new();
    if header.is_empty() {
        return Ok(cookies);
    }
    for pair in header.split(';') {
        let (name, value) = pair
            .trim()
            .split_once('=')
            .ok_or_else(soda_signing_context_error)?;
        if name.is_empty()
            || value.is_empty()
            || name
                .bytes()
                .any(|byte| byte.is_ascii_control() || byte == b';' || byte == b'=')
            || value
                .bytes()
                .any(|byte| byte.is_ascii_control() || byte == b';')
            || cookies.insert(name.to_owned(), value.to_owned()).is_some()
        {
            return Err(soda_signing_context_error());
        }
    }
    Ok(cookies)
}

fn soda_signing_context_error() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::UpstreamError,
        "Soda request context could not be passed to the local security runtime",
    )
    .with_platform(Platform::Soda)
}

fn soda_track_v2_operation(operation: &'static str) -> &'static str {
    match operation {
        "Soda track detail" => "track_detail",
        "Soda lyrics" => "lyrics",
        "Soda track availability" => "track_availability",
        "Soda playback" => "playback_metadata",
        "Soda audio content" => "audio_content_metadata",
        _ => "track_v2",
    }
}

fn soda_upstream_classification(
    error: &TuneWeaveError,
) -> (UpstreamBusinessClass, UpstreamOutcome) {
    let business_class = if error
        .details
        .get("platform_code")
        .and_then(serde_json::Value::as_i64)
        .is_some()
        || matches!(
            error.code,
            ErrorCode::AuthenticationRequired
                | ErrorCode::PermissionDenied
                | ErrorCode::ResourceNotFound
                | ErrorCode::Conflict
                | ErrorCode::RateLimited
                | ErrorCode::MatchRejected
        ) {
        UpstreamBusinessClass::RejectedError
    } else {
        UpstreamBusinessClass::Unavailable
    };
    (
        business_class,
        UpstreamOutcome::Failure {
            code: error.code,
            retryable: error.retryable,
        },
    )
}

async fn read_anonymous_track_search_response(
    response: reqwest::Response,
    requested_cursor: u32,
    backend: &'static str,
) -> Result<SodaSearchPage> {
    let status = response.status();
    if status.is_success() && response.headers().contains_key("bdturing-verify") {
        return Err(TuneWeaveError::new(
            ErrorCode::CapabilityNotSupported,
            "Soda search requires an additional platform verification challenge",
        )
        .with_platform(Platform::Soda)
        .with_details(json!({"upstream_http_status": status.as_u16()})));
    }
    let body = read_bounded_response(response, "Soda track search").await?;
    if body.is_empty() {
        return Err(soda_upstream_error(
            "Soda anonymous track search returned an empty HTTP response",
        )
        .with_details(json!({
            "upstream_http_status": status.as_u16(),
            "upstream_response_empty": true,
        })));
    }
    parse_search_response_with_backend(&body, requested_cursor, backend)
}

fn parse_search_response(body: &[u8], requested_cursor: u32) -> Result<SodaSearchPage> {
    parse_search_response_with_backend(body, requested_cursor, "official_android_track_search")
}

fn parse_search_response_with_backend(
    body: &[u8],
    requested_cursor: u32,
    backend: &'static str,
) -> Result<SodaSearchPage> {
    let envelope: SodaSearchEnvelope = serde_json::from_slice(body).map_err(|error| {
        soda_upstream_error("Soda search returned malformed JSON").with_source(&error)
    })?;
    if let Some((code, messages)) = envelope.status_info.rejection(
        envelope.status_code.as_ref().and_then(Value::as_i64),
        envelope.status_msg.as_ref(),
    ) {
        return Err(soda_business_diagnostic(
            soda_upstream_error("Soda rejected the track search"),
            code,
            messages,
        ));
    }
    validate_status_metadata(&envelope.status_info, "Soda search")?;

    let mut track_groups = envelope
        .result_groups
        .into_iter()
        .filter(|group| group.id == "tracks");
    let Some(group) = track_groups.next() else {
        if envelope.extra.empty_search == Some(1) {
            return Ok(SodaSearchPage {
                tracks: Vec::new(),
                next_cursor: None,
                has_more: false,
            });
        }
        return Err(soda_upstream_error(
            "Soda search response did not contain the track group",
        ));
    };
    if track_groups.next().is_some() {
        return Err(soda_upstream_error(
            "Soda search response contained duplicate track groups",
        ));
    }
    if group.data.len() > usize::try_from(UPSTREAM_SEARCH_PAGE_SIZE).unwrap_or(usize::MAX) {
        return Err(soda_upstream_error(
            "Soda search returned more than one physical page",
        ));
    }

    let next_cursor = if group.has_more {
        let cursor = group.next_cursor.to_u32().ok_or_else(|| {
            soda_upstream_error("Soda search omitted a valid continuation cursor")
        })?;
        if cursor <= requested_cursor {
            return Err(soda_upstream_error(
                "Soda search continuation cursor did not advance",
            ));
        }
        Some(cursor)
    } else {
        None
    };
    if group.data.is_empty() && group.has_more {
        return Err(soda_upstream_error(
            "Soda search returned an empty page with a continuation cursor",
        ));
    }

    let tracks = group
        .data
        .into_iter()
        .map(|item| {
            item.entity.track.ok_or_else(|| {
                soda_upstream_error("Soda track search item omitted its track payload")
            })
        })
        .map(|track| track.and_then(|track| map_track(track, backend)))
        .collect::<Result<Vec<_>>>()?;
    Ok(SodaSearchPage {
        tracks,
        next_cursor,
        has_more: group.has_more,
    })
}

fn parse_playlist_response(
    body: &[u8],
    expected_id: &str,
    requested_cursor: u64,
    requested_count: u32,
) -> Result<SodaPlaylistPage> {
    let envelope: SodaPlaylistEnvelope = serde_json::from_slice(body).map_err(|error| {
        soda_upstream_error("Soda playlist detail returned malformed JSON").with_source(&error)
    })?;
    if let Some((code, messages)) = envelope
        .status_info
        .rejection(envelope.status_code, envelope.status_msg.as_ref())
    {
        let error = if code == 1_000_005 {
            TuneWeaveError::new(
                ErrorCode::ResourceNotFound,
                "Soda playlist was not found or is not public",
            )
            .with_platform(Platform::Soda)
        } else {
            soda_upstream_error("Soda rejected the playlist detail request")
        };
        return Err(soda_business_diagnostic(error, code, messages));
    }
    validate_status_metadata(&envelope.status_info, "Soda playlist detail")?;
    if requested_count == 0
        || requested_count > UPSTREAM_PLAYLIST_PAGE_SIZE
        || envelope.media_resources.len() > usize::try_from(requested_count).unwrap_or(usize::MAX)
    {
        return Err(soda_upstream_error(
            "Soda playlist detail returned an invalid physical page",
        ));
    }
    let source = envelope
        .playlist
        .ok_or_else(|| soda_upstream_error("Soda playlist detail omitted its playlist metadata"))?;
    let (playlist, total, raw_total, updated_at) = map_playlist(source, expected_id)?;

    let mut tracks = Vec::with_capacity(envelope.media_resources.len());
    for resource in envelope.media_resources {
        if resource.resource_type != "track" {
            continue;
        }
        let source = resource.entity.track_wrapper.track;
        if !resource.id.trim().is_empty() && resource.id.trim() != source.id.trim() {
            return Err(soda_upstream_error(
                "Soda playlist item returned a mismatched track identity",
            ));
        }
        let mut track = map_track(source, "official_pc_playlist_detail")?;
        if !resource.id.trim().is_empty() {
            track
                .extensions
                .insert("playlist_item_id".to_owned(), json!(resource.id));
        }
        tracks.push(track);
    }
    if u64::try_from(tracks.len()).unwrap_or(u64::MAX) > total {
        return Err(soda_upstream_error(
            "Soda playlist page exceeded its visible track total",
        ));
    }

    let has_more = envelope.has_more == Some(true);
    let next_cursor = if has_more {
        let cursor = envelope.next_cursor.to_u64().ok_or_else(|| {
            soda_upstream_error("Soda playlist detail omitted a valid continuation cursor")
        })?;
        if cursor <= requested_cursor || cursor > 10_000_000 {
            return Err(soda_upstream_error(
                "Soda playlist continuation cursor did not advance safely",
            ));
        }
        Some(cursor)
    } else {
        None
    };

    Ok(SodaPlaylistPage {
        playlist,
        tracks,
        total,
        raw_total,
        updated_at,
        next_cursor,
        has_more,
    })
}

fn map_playlist(
    source: SodaPlaylistMetadata,
    expected_id: &str,
) -> Result<(Playlist, u64, Option<u64>, u64)> {
    let playlist_id = canonical_positive_decimal(&source.id)
        .filter(|id| *id == expected_id)
        .ok_or_else(|| {
            soda_upstream_error("Soda playlist detail returned a mismatched playlist identity")
        })?;
    let title = source.title.trim();
    if title.is_empty()
        || title.len() > 2_000
        || source.public_title.len() > 2_000
        || source.desc.len() > 64 * 1024
        || source.owner.id.len() > 256
        || source.owner.nickname.len() > 1_000
        || source.owner.public_name.len() > 1_000
        || source.review_status.len() > 128
        || source.all_sort_types.len() > 32
        || source.count_tracks > 1_000_000
        || source.resource_cnt.track_cnt > 10_000_000
        || source.create_time > 4_102_444_800
        || source.update_time > 4_102_444_800
        || (source.create_time > 0
            && source.update_time > 0
            && source.update_time < source.create_time)
    {
        return Err(soda_upstream_error(
            "Soda playlist detail returned invalid playlist metadata",
        ));
    }
    if !source.owner.id.is_empty()
        && (canonical_positive_decimal(&source.owner.id).is_none() || source.owner.id.len() > 64)
    {
        return Err(soda_upstream_error(
            "Soda playlist detail returned an invalid owner identity",
        ));
    }
    let resource_ref = ResourceRef::new(Platform::Soda, playlist_id)
        .map_err(|_| soda_upstream_error("Soda playlist identity could not be normalized"))?;
    let creator_name = bounded_text(&source.owner.public_name, 1_000)
        .or_else(|| bounded_text(&source.owner.nickname, 1_000));
    let raw_total = (source.resource_cnt.track_cnt > 0).then_some(source.resource_cnt.track_cnt);
    let mut extensions = Extensions::new();
    extensions.insert("backend".to_owned(), json!("official_pc_playlist_detail"));
    if let Some(is_private) = source.is_private {
        extensions.insert("is_private".to_owned(), json!(is_private));
    }
    extensions.insert(
        "canonical_share_url".to_owned(),
        json!(format!("https://www.qishui.com/playlist/{playlist_id}")),
    );
    extensions.insert("stats".to_owned(), json!(source.stats));
    extensions.insert("review_status".to_owned(), json!(source.review_status));
    extensions.insert("playlist_type".to_owned(), json!(source.playlist_type));
    extensions.insert(
        "current_sort_type".to_owned(),
        json!(source.current_sort_type),
    );
    extensions.insert(
        "available_sort_types".to_owned(),
        json!(source.all_sort_types),
    );
    if let Some(total) = raw_total {
        extensions.insert("raw_resource_count".to_owned(), json!(total));
    }
    if source.create_time > 0 {
        extensions.insert(
            "created_at_epoch_seconds".to_owned(),
            json!(source.create_time),
        );
    }
    if source.update_time > 0 {
        extensions.insert(
            "updated_at_epoch_seconds".to_owned(),
            json!(source.update_time),
        );
    }
    if !source.owner.id.is_empty() {
        extensions.insert("owner_id".to_owned(), json!(source.owner.id));
    }
    if let Some(public_title) = bounded_text(&source.public_title, 2_000)
        && public_title != title
    {
        extensions.insert("public_title".to_owned(), json!(public_title));
    }
    let total = source.count_tracks;
    Ok((
        Playlist {
            resource_ref,
            platform: Platform::Soda,
            id: playlist_id.to_owned(),
            name: title.to_owned(),
            description: source.desc.trim().to_owned(),
            cover_url: normalize_image(&source.url_cover),
            creator: creator_name.map(|name| ArtistSummary {
                resource_ref: None,
                name,
            }),
            track_count: Some(total),
            tags: Vec::new(),
            subscribed: None,
            created_at: None,
            updated_at: None,
            extensions,
        },
        total,
        raw_total,
        source.update_time,
    ))
}

fn parse_album_share_page(body: &[u8], expected_id: &str) -> Result<SodaAlbumPage> {
    let router_json = extract_router_json(body)?;
    let envelope: SodaRouterEnvelope = serde_json::from_slice(router_json).map_err(|error| {
        soda_upstream_error("Soda album share page contained malformed router JSON")
            .with_source(&error)
    })?;
    let page = envelope.loader_data.album_page;
    if page.album_info.has_error {
        return Err(TuneWeaveError::new(
            ErrorCode::ResourceNotFound,
            "Soda album was not found or is not public",
        )
        .with_platform(Platform::Soda));
    }
    if page.track_list.len() > 10_000 {
        return Err(soda_upstream_error(
            "Soda album share page exceeded the track safety limit",
        ));
    }
    let actual_track_count = u64::try_from(page.track_list.len()).unwrap_or(u64::MAX);
    let album = map_album_metadata(&page.album_info, expected_id, actual_track_count)?;
    let mut tracks = Vec::with_capacity(page.track_list.len());
    for (position, mut source) in page.track_list.into_iter().enumerate() {
        if source.album.id.trim().is_empty() {
            source.album.id = expected_id.to_owned();
        } else if canonical_positive_decimal(&source.album.id) != Some(expected_id) {
            return Err(soda_upstream_error(
                "Soda album share page returned a track from a different album",
            ));
        }
        if source.album.name.trim().is_empty() {
            source.album.name.clone_from(&page.album_info.name);
        }
        if normalize_image(&source.album.url_cover).is_none() {
            source
                .album
                .url_cover
                .clone_from(&page.album_info.url_cover);
        }
        if source.album.release_date <= 0 && page.album_info.release_date > 0 {
            source.album.release_date = i64::try_from(page.album_info.release_date)
                .map_err(|_| soda_upstream_error("Soda album release date was out of range"))?;
        }
        if source.artists.is_empty() {
            source.artists.clone_from(&page.album_info.artists);
        }
        let mut track = map_track(source, "official_web_album_share")?;
        track.extensions.insert(
            "album_position".to_owned(),
            json!(u64::try_from(position).unwrap_or(u64::MAX)),
        );
        tracks.push(track);
    }
    Ok(SodaAlbumPage { album, tracks })
}

fn map_album_metadata(
    source: &SodaAlbumMetadata,
    expected_id: &str,
    actual_track_count: u64,
) -> Result<Album> {
    let album_id = canonical_positive_decimal(&source.id)
        .filter(|id| *id == expected_id)
        .ok_or_else(|| {
            soda_upstream_error("Soda album share page returned a mismatched album identity")
        })?;
    let name = source.name.trim();
    let lines = source
        .pclines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let description = lines.join("\n");
    if name.is_empty()
        || name.len() > 1_000
        || source.company.len() > 4_000
        || source.artists.len() > 128
        || source.pclines.len() > 256
        || source.pclines.iter().any(|line| line.len() > 4_000)
        || description.len() > 64 * 1024
        || source.count_tracks > 10_000
        || source.count_tracks != actual_track_count
        || source.release_date > 4_102_444_800
        || source.artists.iter().any(|artist| {
            artist.name.len() > 1_000
                || artist.simple_display_name.len() > 1_000
                || (!artist.id.trim().is_empty()
                    && canonical_positive_decimal(&artist.id).is_none())
        })
    {
        return Err(soda_upstream_error(
            "Soda album share page returned invalid album metadata",
        ));
    }
    let resource_ref = ResourceRef::new(Platform::Soda, album_id)
        .map_err(|_| soda_upstream_error("Soda album identity could not be normalized"))?;
    let mut extensions = Extensions::new();
    extensions.insert("backend".to_owned(), json!("official_web_album_share"));
    extensions.insert(
        "canonical_share_url".to_owned(),
        json!(format!(
            "https://www.qishui.com/share/album?album_id={album_id}"
        )),
    );
    if source.release_date > 0 {
        extensions.insert(
            "release_date_epoch_seconds".to_owned(),
            json!(source.release_date),
        );
    }
    if !source.pclines.is_empty() {
        extensions.insert("description_lines".to_owned(), json!(source.pclines));
    }
    let company = bounded_text(&source.company, 4_000);
    Ok(Album {
        resource_ref,
        platform: Platform::Soda,
        id: album_id.to_owned(),
        name: name.to_owned(),
        aliases: Vec::new(),
        artists: source
            .artists
            .iter()
            .filter_map(map_artist_summary)
            .collect(),
        description: if description.is_empty() {
            company.clone().unwrap_or_default()
        } else {
            description
        },
        cover_url: normalize_image(&source.url_cover),
        published_at: (source.release_date > 0)
            .then(|| unix_rfc3339(source.release_date))
            .flatten(),
        track_count: Some(actual_track_count),
        company,
        kind: None,
        extensions,
    })
}

fn extract_router_json(body: &[u8]) -> Result<&[u8]> {
    const MARKER: &[u8] = b"_ROUTER_DATA = ";
    let marker_start = body
        .windows(MARKER.len())
        .position(|window| window == MARKER)
        .ok_or_else(|| soda_upstream_error("Soda share page omitted its router data"))?;
    let mut start = marker_start.saturating_add(MARKER.len());
    while body.get(start).is_some_and(u8::is_ascii_whitespace) {
        start = start.saturating_add(1);
    }
    if body.get(start) != Some(&b'{') {
        return Err(soda_upstream_error(
            "Soda share page contained invalid router data",
        ));
    }

    let mut depth = 0_u16;
    let mut in_string = false;
    let mut escaped = false;
    for (relative, byte) in body[start..].iter().copied().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => {
                depth = depth
                    .checked_add(1)
                    .ok_or_else(|| soda_upstream_error("Soda router data nested too deeply"))?;
                if depth > 128 {
                    return Err(soda_upstream_error("Soda router data nested too deeply"));
                }
            }
            b'}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| soda_upstream_error("Soda router data closed unexpectedly"))?;
                if depth == 0 {
                    return Ok(&body[start..=start.saturating_add(relative)]);
                }
            }
            _ => {}
        }
    }
    Err(soda_upstream_error(
        "Soda share page contained incomplete router data",
    ))
}

fn parse_track_envelope(body: &[u8]) -> Result<SodaTrackDetailEnvelope> {
    let mut envelope: SodaTrackDetailEnvelope = serde_json::from_slice(body).map_err(|error| {
        soda_upstream_error("Soda track response returned malformed JSON").with_source(&error)
    })?;
    if let Some((code, messages)) = envelope
        .status_info
        .rejection(envelope.status_code, envelope.status_msg.as_ref())
    {
        return Err(soda_business_diagnostic(
            soda_upstream_error("Soda rejected the track request"),
            code,
            messages,
        ));
    }
    if let Some(seo) = envelope.seo_track.take() {
        if let (Some(legacy), Some(current)) = (&envelope.track, &seo.track)
            && legacy.id != current.id
        {
            return Err(soda_upstream_error(
                "Soda returned conflicting track identities",
            ));
        }
        envelope.track = seo.track.or(envelope.track);
        if envelope.lyric.content.trim().is_empty() {
            envelope.lyric = seo.lyric;
        }
    }
    Ok(envelope)
}

fn parse_track_detail_response(body: &[u8], identity: &SodaTrackIdentity) -> Result<Track> {
    let envelope = parse_track_envelope(body)?;
    validate_status_metadata(&envelope.status_info, "Soda track detail")?;
    if envelope.risk_result.is_some_and(|value| value != 0) {
        return Err(soda_upstream_error(
            "Soda track detail was rejected by platform risk control",
        ));
    }
    let track = envelope
        .track
        .ok_or_else(|| soda_upstream_error("Soda track detail omitted its track payload"))?;
    if track.id.trim() != identity.id() {
        return Err(soda_upstream_error(
            "Soda track detail returned a mismatched track identity",
        ));
    }
    if !track.media_type.trim().is_empty() && track.media_type.trim() != "track" {
        return Err(soda_upstream_error(
            "Soda track detail returned a non-track media type",
        ));
    }
    let mut mapped = map_track(track, "official_seo_track")?;
    mapped.extensions.insert(
        "canonical_share_url".to_owned(),
        json!(identity.canonical_url()),
    );
    Ok(mapped)
}

fn parse_lyrics_response(body: &[u8], identity: &SodaTrackIdentity) -> Result<Lyrics> {
    let envelope = parse_track_envelope(body)?;
    validate_status_metadata(&envelope.status_info, "Soda lyrics")?;
    if envelope.risk_result.is_some_and(|value| value != 0) {
        return Err(soda_upstream_error(
            "Soda lyrics were rejected by platform risk control",
        ));
    }
    let track = envelope
        .track
        .ok_or_else(|| soda_upstream_error("Soda lyrics omitted the track payload"))?;
    if track.id.trim() != identity.id() {
        return Err(soda_upstream_error(
            "Soda lyrics returned a mismatched track identity",
        ));
    }
    if !track.media_type.trim().is_empty() && track.media_type.trim() != "track" {
        return Err(soda_upstream_error(
            "Soda lyrics returned a non-track media type",
        ));
    }
    let android_lyric = track.lyric.as_ref();
    let use_android_lyric = envelope.lyric.content.trim().is_empty()
        && envelope.lyric.kind.is_none()
        && envelope.lyric.translations.is_none()
        && android_lyric.is_some();
    let (kind, content) = if use_android_lyric {
        let lyric = android_lyric.expect("checked Android lyric is present");
        (lyric.kind.as_deref(), lyric.content.as_str())
    } else {
        (
            envelope.lyric.kind.as_deref(),
            envelope.lyric.content.as_str(),
        )
    };
    let mut extensions = Extensions::new();
    extensions.insert("backend".to_owned(), json!("official_seo_track"));
    let (plain, word_synced, format) = if kind == Some("text") {
        // Official TEXT lyrics have no time axis. Only an explicit declaration
        // selects this branch; malformed timed lyrics must not become plain text.
        let parsed = lyrics::parse_text(content)?;
        extensions.insert("line_count".to_owned(), json!(parsed.line_count));
        extensions.insert("plain_derived_from_word_synced".to_owned(), json!(false));
        (parsed.content, None, "text")
    } else if lyrics::is_word_synced(content) {
        let parsed = parse_word_synced_lyrics(content)?;
        extensions.insert("line_count".to_owned(), json!(parsed.line_count));
        extensions.insert("word_count".to_owned(), json!(parsed.word_count));
        extensions.insert("line_time_unit".to_owned(), json!("milliseconds"));
        extensions.insert(
            "word_offset_origin".to_owned(),
            json!("relative_to_line_start"),
        );
        extensions.insert("plain_derived_from_word_synced".to_owned(), json!(true));
        extensions.insert("unknown_word_tag_field_preserved".to_owned(), json!(true));
        (parsed.plain, Some(parsed.word_synced), "krc")
    } else {
        let parsed = lyrics::parse_lrc(content)?;
        extensions.insert("line_count".to_owned(), json!(parsed.line_count));
        extensions.insert("plain_derived_from_word_synced".to_owned(), json!(false));
        (parsed.content, None, "lrc")
    };
    let pc_translation = envelope
        .lyric
        .translations
        .as_ref()
        .and_then(|translations| translations.cn.as_deref())
        .filter(|content| !content.trim().is_empty());
    let android_translation = android_lyric
        .and_then(|lyric| lyric.lang_translations.as_ref())
        .and_then(|translations| translations.chinese.as_ref())
        .map(|translation| translation.content.as_str())
        .filter(|content| !content.trim().is_empty());
    let (translated_content, translated_language) = match (pc_translation, android_translation) {
        (Some(content), _) => (Some(content), Some("zh-CN")),
        (None, Some(content)) => (Some(content), Some("zh-Hans-CN")),
        (None, None) => (None, None),
    };
    let translated = translated_content
        .map(lyrics::parse_lrc)
        .transpose()?
        .map(|parsed| parsed.content);
    if translated.is_some() {
        extensions.insert("translated_format".to_owned(), json!("lrc"));
        extensions.insert(
            "translated_language".to_owned(),
            json!(translated_language.expect("translated content has a language")),
        );
    }
    let contributors = track
        .song_maker_team
        .lyricists
        .into_iter()
        .filter_map(|credit| bounded_text(&credit.name, 1_000))
        .map(|name| LyricContributor {
            role: "lyricist".to_owned(),
            resource_ref: None,
            name,
        })
        .collect::<Vec<_>>();
    let primary_lyric_contributor = if use_android_lyric {
        android_lyric.and_then(|lyric| lyric.lyric_contributor.as_ref())
    } else {
        envelope.lyric.lyric_contributor.as_ref()
    };
    let mut contributors = contributors;
    if let Some(contributor) =
        map_soda_lyric_contributor(primary_lyric_contributor, "lyric_contributor")
    {
        contributors.push(contributor);
    }
    // PC exposes a translation_contributor key, but the inspected PC consumer
    // does not read it. Only attribute a translator when Android's selected
    // CHINESE translation carries the contributor consumed by its lyric view.
    if pc_translation.is_none() && android_translation.is_some() {
        let android_translation_contributor = android_lyric
            .and_then(|lyric| lyric.lang_translations.as_ref())
            .and_then(|translations| translations.chinese.as_ref())
            .and_then(|translation| translation.lyric_contributor.as_ref());
        if let Some(contributor) =
            map_soda_lyric_contributor(android_translation_contributor, "translation_contributor")
        {
            contributors.push(contributor);
        }
    }
    Ok(Lyrics {
        track_ref: identity.resource_ref()?,
        plain: Some(plain),
        translated,
        romanized: None,
        word_synced,
        singing_annotations: None,
        singing_annotations_timestamp: None,
        format: format.to_owned(),
        contributors,
        extensions,
    })
}

fn map_soda_lyric_contributor(
    payload: Option<&SodaLyricContributorPayload>,
    role: &str,
) -> Option<LyricContributor> {
    let name = payload?.user.as_ref()?.nickname.as_deref()?;
    Some(LyricContributor {
        role: role.to_owned(),
        resource_ref: None,
        name: bounded_text(name, 1_000)?,
    })
}

#[cfg(test)]
fn parse_track_availability_response(
    body: &[u8],
    identity: &SodaTrackIdentity,
    request: &TrackAvailabilityRequest,
) -> Result<TrackAvailability> {
    map_track_availability(parse_track_envelope(body)?, identity, request, None)
}

fn map_track_availability(
    envelope: SodaTrackDetailEnvelope,
    identity: &SodaTrackIdentity,
    request: &TrackAvailabilityRequest,
    model: Option<SodaVideoModel>,
) -> Result<TrackAvailability> {
    let track = validate_media_track(&envelope, identity, "Soda availability")?;
    let mut extensions = Extensions::new();
    extensions.insert("backend".to_owned(), json!("official_seo_track"));
    extensions.insert(
        "catalog_only_vip_playable".to_owned(),
        json!(track.label_info.only_vip_playable),
    );
    if track.state.offline == Some(true) {
        extensions.insert("unavailable_reason".to_owned(), json!("offline"));
        return Ok(TrackAvailability {
            track_ref: identity.resource_ref()?,
            playable: false,
            requested_bitrate: request.bitrate,
            actual_bitrate: None,
            platform_code: None,
            message: "Soda reported that this track is offline".to_owned(),
            extensions,
        });
    }

    let Some(player) = envelope.track_player.as_ref() else {
        extensions.insert("preview_available".to_owned(), json!(false));
        return Ok(TrackAvailability {
            track_ref: identity.resource_ref()?,
            playable: false,
            requested_bitrate: request.bitrate,
            actual_bitrate: None,
            platform_code: None,
            message: "Soda did not authorize media for this request".to_owned(),
            extensions,
        });
    };
    let media = if let Some(model) = model {
        validate_decoded_player_model(
            track,
            player,
            model,
            request.bitrate,
            envelope.status_info.now,
        )?
    } else {
        validate_player_model(track, player, request.bitrate, envelope.status_info.now)?
    };
    extensions.insert("preview_available".to_owned(), json!(media.preview));
    extensions.insert("encrypted".to_owned(), json!(media.encrypted));
    extensions.insert(
        "requires_local_decryption".to_owned(),
        json!(media.encrypted),
    );
    extensions.insert("media_duration_ms".to_owned(), json!(media.duration_ms));
    extensions.insert("available_qualities".to_owned(), json!(media.qualities));
    extensions.insert("media_specs".to_owned(), json!(media.specs));
    extensions.insert(
        "media_expires_at_epoch_seconds".to_owned(),
        json!(media.expires_at),
    );
    if media.preview {
        let start_ms = media
            .preview_start_ms
            .expect("validated preview contains a start time");
        let duration_ms = media
            .preview_duration_ms
            .expect("validated preview contains a duration");
        extensions.insert("preview_start_ms".to_owned(), json!(start_ms));
        extensions.insert("preview_duration_ms".to_owned(), json!(duration_ms));
        extensions.insert(
            "preview_actual_bitrate".to_owned(),
            json!(media.selected_bitrate),
        );
    }
    Ok(TrackAvailability {
        track_ref: identity.resource_ref()?,
        playable: !media.preview,
        requested_bitrate: request.bitrate,
        actual_bitrate: (!media.preview).then_some(media.selected_bitrate),
        platform_code: Some(media.platform_code),
        message: if media.preview {
            "Soda only permits an anonymous preview".to_owned()
        } else {
            "ok".to_owned()
        },
        extensions,
    })
}

fn validate_media_track<'a>(
    envelope: &'a SodaTrackDetailEnvelope,
    identity: &SodaTrackIdentity,
    operation: &str,
) -> Result<&'a SodaTrack> {
    validate_status_metadata(&envelope.status_info, operation)?;
    if envelope.risk_result.is_some_and(|value| value != 0) {
        return Err(soda_upstream_error(format!(
            "{operation} was rejected by platform risk control"
        )));
    }
    let track = envelope
        .track
        .as_ref()
        .ok_or_else(|| soda_upstream_error(format!("{operation} omitted the track payload")))?;
    if track.id.trim() != identity.id()
        || (!track.media_type.trim().is_empty() && track.media_type.trim() != "track")
    {
        return Err(soda_upstream_error(format!(
            "{operation} returned a mismatched track identity"
        )));
    }
    Ok(track)
}

async fn parse_authorized_media(
    client: &SodaClient,
    body: &[u8],
    identity: &SodaTrackIdentity,
    requested_bitrate: u64,
    operation: &str,
) -> Result<ValidatedSodaMedia> {
    let envelope = parse_track_envelope(body)?;
    let track = validate_media_track(&envelope, identity, operation)?;
    if track.state.offline == Some(true) {
        return Err(TuneWeaveError::new(
            ErrorCode::ResourceNotFound,
            "Soda reported that this track is offline",
        )
        .with_platform(Platform::Soda));
    }
    let player = envelope.track_player.as_ref().ok_or_else(|| {
        TuneWeaveError::new(
            ErrorCode::PermissionDenied,
            "Soda did not authorize media for this request",
        )
        .with_platform(Platform::Soda)
    })?;
    let model = client
        .player_model(player, envelope.status_info.now)
        .await?;
    validate_decoded_player_model(
        track,
        player,
        model,
        requested_bitrate,
        envelope.status_info.now,
    )
}

struct ValidatedSodaMedia {
    preview: bool,
    preview_start_ms: Option<u64>,
    preview_duration_ms: Option<u64>,
    encrypted: bool,
    duration_ms: u64,
    selected_bitrate: u64,
    platform_code: i64,
    expires_at: u64,
    qualities: Vec<Quality>,
    specs: Vec<SodaPublicMediaSpec>,
    selected: SodaAuthorizedVariant,
}

impl ValidatedSodaMedia {
    fn deliverable_playback(&self) -> Result<SodaPlayback> {
        if self.selected.spec.size > MAX_MEDIA_RESPONSE_BYTES {
            return Err(soda_upstream_error(
                "Soda media exceeds the local delivery size limit",
            ));
        }
        Ok(self.playback())
    }

    fn playback(&self) -> SodaPlayback {
        SodaPlayback {
            preview: self.preview,
            preview_start_ms: self.preview_start_ms,
            preview_duration_ms: self.preview_duration_ms,
            duration_ms: self.duration_ms,
            bitrate: self.selected_bitrate,
            quality: map_quality(&self.selected.spec.quality).unwrap_or(Quality::Auto),
            codec: self.selected.spec.codec.clone(),
            size: (!self.selected.spec.codec.eq_ignore_ascii_case("flac"))
                .then_some(self.selected.spec.size),
            platform_code: self.platform_code,
            encrypted: self.selected.spec.encrypted,
        }
    }
}

fn validate_player_model(
    track: &SodaTrack,
    player: &SodaTrackPlayer,
    requested_bitrate: u64,
    upstream_now: u64,
) -> Result<ValidatedSodaMedia> {
    validate_decoded_player_model(
        track,
        player,
        decode_direct_player_model(player)?,
        requested_bitrate,
        upstream_now,
    )
}

fn decode_direct_player_model(player: &SodaTrackPlayer) -> Result<SodaVideoModel> {
    let source = player.video_model.as_deref().unwrap_or_default();
    if source.is_empty() || source.len() > MAX_API_RESPONSE_BYTES as usize {
        return Err(soda_upstream_error(
            "Soda availability omitted a bounded player model",
        ));
    }
    serde_json::from_str(source).map_err(|json_cause| {
        let mapped = soda_upstream_error("Soda availability returned a malformed player model");
        mapped.with_json_source(&json_cause)
    })
}

fn validate_decoded_player_model(
    track: &SodaTrack,
    player: &SodaTrackPlayer,
    model: SodaVideoModel,
    requested_bitrate: u64,
    upstream_now: u64,
) -> Result<ValidatedSodaMedia> {
    let duration_ms = seconds_to_milliseconds(model.video_duration).ok_or_else(|| {
        soda_upstream_error("Soda availability returned an invalid media duration")
    })?;
    if model.status != 10
        || model.message.trim() != "success"
        || model.media_type.trim() != "audio"
        || !model.enable_ssl
        || model.video_id.trim().is_empty()
        || model.video_id.trim() != player.media_id.trim()
        || model.video_list.is_empty()
        || model.video_list.len() > 16
    {
        return Err(soda_upstream_error(
            "Soda availability returned inconsistent player metadata",
        ));
    }
    let full = !track.vid.trim().is_empty()
        && player.media_id.trim() == track.vid.trim()
        && duration_ms.abs_diff(track.duration) <= 2_000;
    let preview_id = track
        .audition_info
        .as_ref()
        .map(|info| info.vid.trim())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            track
                .preview
                .as_ref()
                .map(|preview| preview.vid.trim())
                .filter(|value| !value.is_empty())
        });
    let preview = !full
        && preview_id.is_some_and(|value| value == player.media_id.trim())
        && track
            .audition_info
            .as_ref()
            .map(|info| info.duration_ms)
            .or_else(|| track.preview.as_ref().map(|preview| preview.duration))
            .is_some_and(|expected| duration_ms.abs_diff(expected) <= 2_000);
    if !full && !preview {
        return Err(soda_upstream_error(
            "Soda availability could not classify full or preview media",
        ));
    }

    let mut specs = Vec::with_capacity(model.video_list.len());
    let mut qualities = Vec::new();
    let mut variants = Vec::with_capacity(model.video_list.len());
    for variant in model.video_list {
        let variant = validate_video_variant(variant)?;
        let spec = variant.spec.clone();
        if let Some(quality) = map_quality(&spec.quality)
            && !qualities.contains(&quality)
        {
            qualities.push(quality);
        }
        specs.push(spec);
        variants.push(variant);
    }
    qualities = [
        Quality::Low,
        Quality::Standard,
        Quality::High,
        Quality::Lossless,
        Quality::Hires,
        Quality::Spatial,
    ]
    .into_iter()
    .filter(|quality| qualities.contains(quality))
    .collect();
    let selected_bitrate = select_bitrate(
        &variants
            .iter()
            .map(|variant| variant.spec.bitrate)
            .collect::<Vec<_>>(),
        requested_bitrate,
    )
    .ok_or_else(|| soda_upstream_error("Soda availability omitted a usable bitrate"))?;
    let selected_index = variants
        .iter()
        .position(|variant| variant.spec.bitrate == selected_bitrate)
        .ok_or_else(|| soda_upstream_error("Soda availability lost its selected media"))?;
    let selected = variants.swap_remove(selected_index);
    let expires_at = [player.expire_at, model.url_expire]
        .into_iter()
        .filter(|value| *value > 0)
        .min()
        .ok_or_else(|| soda_upstream_error("Soda availability omitted media expiry"))?;
    if upstream_now == 0
        || expires_at <= upstream_now
        || expires_at > upstream_now.saturating_add(2 * 24 * 60 * 60)
    {
        return Err(soda_upstream_error(
            "Soda availability returned an invalid media expiry",
        ));
    }
    let (preview_start_ms, preview_duration_ms) = if preview {
        let (start, duration) = validated_preview_window(track, duration_ms)?;
        (Some(start), Some(duration))
    } else {
        (None, None)
    };
    Ok(ValidatedSodaMedia {
        preview,
        preview_start_ms,
        preview_duration_ms,
        encrypted: selected.spec.encrypted,
        duration_ms,
        selected_bitrate,
        platform_code: model.status,
        expires_at,
        qualities,
        specs,
        selected,
    })
}

fn validate_video_variant(variant: SodaVideoVariant) -> Result<SodaAuthorizedVariant> {
    let meta = variant.video_meta;
    let backup_urls = variant.backup_url.into_vec();
    if meta.quality.is_empty()
        || meta.quality.len() > 64
        || map_quality(&meta.quality).is_none()
        || meta.vtype.is_empty()
        || meta.vtype.len() > 32
        || !matches!(meta.vtype.to_ascii_lowercase().as_str(), "m4a" | "mp4")
        || meta.codec_type.is_empty()
        || meta.codec_type.len() > 32
        || !matches!(
            meta.codec_type.to_ascii_lowercase().as_str(),
            "aac" | "flac" | "alac"
        )
        || meta.bitrate == 0
        || meta.bitrate > 10_000_000
        || meta.real_bitrate == 0
        || meta.real_bitrate > 10_000_000
        || meta.size == 0
        || meta.size > 10 * 1024 * 1024 * 1024
        || backup_urls.len() > 4
    {
        return Err(soda_upstream_error(
            "Soda availability returned an invalid media specification",
        ));
    }
    validate_media_url(&variant.main_url)?;
    for url in &backup_urls {
        validate_media_url(url)?;
    }
    let (encryption_method, key_id, spade_a) = if variant.encrypt_info.encrypt {
        if variant.encrypt_info.encryption_method != "cenc-aes-ctr"
            || variant.encrypt_info.kid.len() != 32
            || !variant
                .encrypt_info
                .kid
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
            || variant.encrypt_info.spade_a.is_empty()
            || variant.encrypt_info.spade_a.len() > 16 * 1024
            || !variant
                .encrypt_info
                .spade_a
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
        {
            return Err(soda_upstream_error(
                "Soda availability returned unsupported media encryption",
            ));
        }
        (
            Some(variant.encrypt_info.encryption_method),
            Some(variant.encrypt_info.kid),
            Some(variant.encrypt_info.spade_a),
        )
    } else {
        if !variant.encrypt_info.encryption_method.is_empty()
            || !variant.encrypt_info.kid.is_empty()
            || !variant.encrypt_info.spade_a.is_empty()
        {
            return Err(soda_upstream_error(
                "Soda availability returned inconsistent media encryption",
            ));
        }
        (None, None, None)
    };
    let sample_rate_hz = canonical_positive_decimal(&meta.audio_sample_rate)
        .and_then(|value| value.parse::<u64>().ok());
    Ok(SodaAuthorizedVariant {
        main_url: variant.main_url,
        backup_urls,
        key_id,
        spade_a,
        spec: SodaPublicMediaSpec {
            quality: meta.quality,
            format: meta.vtype,
            codec: meta.codec_type,
            bitrate: meta.bitrate,
            real_bitrate: meta.real_bitrate,
            size: meta.size,
            sample_rate_hz,
            encrypted: variant.encrypt_info.encrypt,
            encryption_method,
        },
    })
}

fn validate_media_url(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 8_192 {
        return Err(soda_upstream_error(
            "Soda availability returned an invalid media URL",
        ));
    }
    let url = tuneweave_core::validate_upstream_media_url(value).map_err(|error| {
        soda_upstream_error("Soda availability returned an invalid media URL").with_source(&error)
    })?;
    if url.scheme() != "https"
        || !url
            .host_str()
            .is_some_and(|host| host == "douyinvod.com" || host.ends_with(".douyinvod.com"))
    {
        return Err(soda_upstream_error(
            "Soda media fetch requires its official HTTPS CDN family",
        ));
    }
    Ok(())
}

fn validated_preview_window(track: &SodaTrack, media_duration_ms: u64) -> Result<(u64, u64)> {
    let audition = track.audition_info.as_ref();
    let preview = track.preview.as_ref();
    if let (Some(audition), Some(preview)) = (audition, preview)
        && (audition.vid.trim() != preview.vid.trim()
            || audition.start_time_ms != preview.start
            || audition.duration_ms.abs_diff(preview.duration) > 100)
    {
        return Err(soda_upstream_error(
            "Soda availability returned conflicting preview windows",
        ));
    }
    let (start, duration) = audition
        .map(|value| (value.start_time_ms, value.duration_ms))
        .or_else(|| preview.map(|value| (value.start, value.duration)))
        .ok_or_else(|| soda_upstream_error("Soda availability omitted its preview window"))?;
    if duration == 0
        || duration.abs_diff(media_duration_ms) > 2_000
        || start
            .checked_add(duration)
            .is_none_or(|end| end > track.duration.saturating_add(2_000))
    {
        return Err(soda_upstream_error(
            "Soda availability returned an invalid preview window",
        ));
    }
    Ok((start, duration))
}

fn seconds_to_milliseconds(value: f64) -> Option<u64> {
    if !value.is_finite() || value <= 0.0 || value > 24.0 * 60.0 * 60.0 {
        return None;
    }
    let milliseconds = (value * 1_000.0).round();
    (milliseconds > 0.0 && milliseconds <= u64::MAX as f64).then_some(milliseconds as u64)
}

fn select_bitrate(values: &[u64], requested: u64) -> Option<u64> {
    values
        .iter()
        .copied()
        .filter(|value| *value <= requested)
        .max()
        .or_else(|| values.iter().copied().min())
}

struct ParsedSodaLyrics {
    plain: String,
    word_synced: String,
    line_count: usize,
    word_count: usize,
}

fn parse_word_synced_lyrics(raw: &str) -> Result<ParsedSodaLyrics> {
    if raw.is_empty() || raw.len() > MAX_LYRIC_CONTENT_BYTES {
        return Err(soda_upstream_error(
            "Soda lyrics contained no bounded lyric content",
        ));
    }
    if raw
        .chars()
        .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
    {
        return Err(soda_upstream_error(
            "Soda lyrics contained unsupported control characters",
        ));
    }

    let mut plain = String::with_capacity(raw.len());
    let mut normalized = String::with_capacity(raw.len());
    let mut line_count = 0_usize;
    let mut word_count = 0_usize;
    for source_line in raw.lines() {
        let line = source_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        line_count = line_count.saturating_add(1);
        if line_count > MAX_LYRIC_LINES {
            return Err(soda_upstream_error(
                "Soda lyrics exceeded the line count limit",
            ));
        }
        let close = line
            .find(']')
            .filter(|_| line.starts_with('['))
            .ok_or_else(|| soda_upstream_error("Soda lyrics contained a malformed line header"))?;
        let (line_start, line_duration) = parse_pair(&line[1..close], "line header")?;
        if line_duration == 0
            || line_start > 24 * 60 * 60 * 1_000
            || line_duration > 24 * 60 * 60 * 1_000
        {
            return Err(soda_upstream_error(
                "Soda lyrics contained an invalid line time range",
            ));
        }
        let payload = &line[close + 1..];
        let text = parse_word_payload(payload, line_duration, &mut word_count)?;
        if text.is_empty() {
            return Err(soda_upstream_error(
                "Soda lyrics contained an empty timed line",
            ));
        }
        if !normalized.is_empty() {
            normalized.push('\n');
            plain.push('\n');
        }
        normalized.push_str(line);
        plain.push_str(&format_lrc_timestamp(line_start));
        plain.push_str(&text);
    }
    if line_count == 0 || word_count == 0 {
        return Err(soda_upstream_error(
            "Soda lyrics did not contain word-synchronized lines",
        ));
    }
    Ok(ParsedSodaLyrics {
        plain,
        word_synced: normalized,
        line_count,
        word_count,
    })
}

fn parse_word_payload(
    payload: &str,
    line_duration: u64,
    total_words: &mut usize,
) -> Result<String> {
    let mut remaining = payload;
    let mut text = String::new();
    let mut previous_offset = 0_u64;
    let mut words_in_line = 0_usize;
    while !remaining.is_empty() {
        if !remaining.starts_with('<') {
            return Err(soda_upstream_error(
                "Soda lyrics contained text without a word timing tag",
            ));
        }
        let close = remaining
            .find('>')
            .ok_or_else(|| soda_upstream_error("Soda lyrics contained an open word timing tag"))?;
        let (offset, duration, _unknown) = parse_triplet(&remaining[1..close], "word tag")?;
        // Official KRC can contain instantaneous text segments with zero duration.
        // Keep the original timing rather than dropping text or inventing a duration.
        if offset < previous_offset || offset.saturating_add(duration) > line_duration {
            return Err(soda_upstream_error(
                "Soda lyrics contained an invalid word time range",
            ));
        }
        previous_offset = offset;
        remaining = &remaining[close + 1..];
        let next = remaining.find('<').unwrap_or(remaining.len());
        let word = &remaining[..next];
        if word.is_empty() {
            return Err(soda_upstream_error(
                "Soda lyrics contained an empty timed word",
            ));
        }
        text.push_str(word);
        words_in_line = words_in_line.saturating_add(1);
        *total_words = total_words.saturating_add(1);
        if words_in_line > MAX_WORDS_PER_LINE {
            return Err(soda_upstream_error(
                "Soda lyrics exceeded the per-line word limit",
            ));
        }
        remaining = &remaining[next..];
    }
    Ok(text)
}

fn parse_pair(value: &str, context: &str) -> Result<(u64, u64)> {
    let mut fields = value.split(',');
    let first = parse_lyric_u64(fields.next(), context)?;
    let second = parse_lyric_u64(fields.next(), context)?;
    if fields.next().is_some() {
        return Err(soda_upstream_error(format!(
            "Soda lyrics contained a malformed {context}"
        )));
    }
    Ok((first, second))
}

fn parse_triplet(value: &str, context: &str) -> Result<(u64, u64, i64)> {
    let mut fields = value.split(',');
    let first = parse_lyric_u64(fields.next(), context)?;
    let second = parse_lyric_u64(fields.next(), context)?;
    let third = fields
        .next()
        .and_then(|field| field.parse::<i64>().ok())
        .ok_or_else(|| {
            soda_upstream_error(format!("Soda lyrics contained a malformed {context}"))
        })?;
    if fields.next().is_some() {
        return Err(soda_upstream_error(format!(
            "Soda lyrics contained a malformed {context}"
        )));
    }
    Ok((first, second, third))
}

fn parse_lyric_u64(value: Option<&str>, context: &str) -> Result<u64> {
    let value = value
        .filter(|value| canonical_nonnegative_decimal(value).is_some())
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            soda_upstream_error(format!("Soda lyrics contained a malformed {context}"))
        })?;
    Ok(value)
}

fn format_lrc_timestamp(milliseconds: u64) -> String {
    let minutes = milliseconds / 60_000;
    let seconds = milliseconds % 60_000 / 1_000;
    let millis = milliseconds % 1_000;
    format!("[{minutes:02}:{seconds:02}.{millis:03}]")
}

fn validate_status_metadata(status: &SodaStatusInfo, operation: &str) -> Result<()> {
    if status.log_id.len() > 256 || status.now_ts_ms < status.now.saturating_mul(1_000) {
        return Err(soda_upstream_error(format!(
            "{operation} returned invalid status metadata"
        )));
    }
    Ok(())
}

impl SodaStatusInfo {
    fn rejection<'a>(
        &'a self,
        top_code: Option<i64>,
        top_message: Option<&'a Value>,
    ) -> Option<(i64, [Option<&'a Value>; 2])> {
        let nested = self.status_msg.as_ref();
        if let Some(code) = top_code.filter(|code| *code != 0) {
            Some((code, [top_message, nested]))
        } else {
            self.status_code
                .as_ref()
                .and_then(Value::as_i64)
                .filter(|code| *code != 0)
                .map(|code| (code, [nested, top_message]))
        }
    }
}

fn soda_business_diagnostic(
    mut error: TuneWeaveError,
    code: i64,
    messages: [Option<&Value>; 2],
) -> TuneWeaveError {
    error.message.push_str(&format!(" (platform code {code})"));
    let error = error.with_details(json!({ "platform_code": code }));
    match messages
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find(|message| !message.trim().is_empty())
    {
        Some(message) => error.with_upstream_message(message),
        None => error,
    }
}

fn map_track(source: SodaTrack, backend: &'static str) -> Result<Track> {
    validate_track_metadata_bounds(&source)?;
    let track_id = canonical_positive_decimal(&source.id)
        .ok_or_else(|| soda_upstream_error("Soda search returned an invalid track id"))?;
    let name = source.name.trim();
    if name.is_empty() || name.len() > 1_000 {
        return Err(soda_upstream_error(
            "Soda search returned an invalid track name",
        ));
    }

    let track_ref = ResourceRef::new(Platform::Soda, track_id)
        .map_err(|_| soda_upstream_error("Soda search returned an invalid track reference"))?;
    let mut track = Track::new(track_ref, name);
    track.duration_ms =
        (source.duration > 0 && source.duration <= 24 * 60 * 60 * 1_000).then_some(source.duration);
    track.artists = source
        .artists
        .iter()
        .filter_map(map_artist_summary)
        .collect();
    if !source.album.id.trim().is_empty() || !source.album.name.trim().is_empty() {
        let album_ref = canonical_positive_decimal(&source.album.id)
            .and_then(|id| ResourceRef::new(Platform::Soda, id).ok());
        track.album = Some(AlbumSummary {
            resource_ref: album_ref,
            name: bounded_text(&source.album.name, 1_000).unwrap_or_default(),
            cover_url: normalize_image(&source.album.url_cover),
        });
    }
    track.available_qualities = map_qualities(&source.bit_rates);
    if source.state.offline == Some(true) {
        track.playable = Some(false);
    }

    let mut extensions = Extensions::new();
    extensions.insert("backend".to_owned(), json!(backend));
    extensions.insert("media_specs".to_owned(), json!(source.bit_rates));
    extensions.insert("rights".to_owned(), json!(source.label_info));
    if let Some(preview) = source.preview {
        extensions.insert("preview".to_owned(), json!(preview));
    }
    if let Some(audition_info) = source.audition_info {
        extensions.insert("audition_info".to_owned(), json!(audition_info));
    }
    if !source.vid.trim().is_empty() && source.vid.len() <= 256 {
        extensions.insert("media_vid".to_owned(), json!(source.vid));
    }
    if source.album.release_date > 0 {
        extensions.insert(
            "album_release_epoch_seconds".to_owned(),
            json!(source.album.release_date),
        );
    }
    extensions.insert("stats".to_owned(), json!(source.stats));
    extensions.insert("credits".to_owned(), json!(source.song_maker_team));
    if let Some(chorus) = source.chorus {
        extensions.insert("chorus".to_owned(), json!(chorus));
    }
    if let Some(first_vocal) = source.first_vocal {
        extensions.insert("first_vocal".to_owned(), json!(first_vocal));
    }
    if !source.lang_codes.is_empty() {
        extensions.insert("language_codes".to_owned(), json!(source.lang_codes));
    }
    if !source.sharable_platforms.is_empty() {
        extensions.insert(
            "sharable_platforms".to_owned(),
            json!(source.sharable_platforms),
        );
    }
    if !source.tags.is_empty() {
        extensions.insert("tags".to_owned(), json!(source.tags));
    }
    extensions.insert("karaoke".to_owned(), json!(source.karaoke));
    if let Some(vocal) = source.vocal {
        extensions.insert("vocal".to_owned(), json!(vocal));
        extensions.insert("is_instrumental".to_owned(), json!(vocal == 2));
    }
    extensions.insert(
        "catalog_rights_are_not_live_playback".to_owned(),
        json!(true),
    );
    track.extensions = extensions;
    Ok(track)
}

fn validate_track_metadata_bounds(source: &SodaTrack) -> Result<()> {
    let bounded = source.artists.len() <= 128
        && source.bit_rates.len() <= 32
        && source
            .preview
            .as_ref()
            .is_none_or(|value| value.bit_rates.len() <= 32)
        && source.label_info.quality_map.len() <= 32
        && source.label_info.quality_only_vip_can_download.len() <= 32
        && source.label_info.quality_only_vip_can_play.len() <= 32
        && source.song_maker_team.composers.len() <= 128
        && source.song_maker_team.lyricists.len() <= 128
        && source.lang_codes.len() <= 32
        && source.sharable_platforms.len() <= 32
        && source.tags.len() <= 128;
    let text_bounded = source
        .artists
        .iter()
        .all(|artist| artist.name.len() <= 1_000 && artist.simple_display_name.len() <= 1_000)
        && source
            .song_maker_team
            .composers
            .iter()
            .chain(source.song_maker_team.lyricists.iter())
            .all(|credit| credit.name.len() <= 1_000)
        && source
            .lang_codes
            .iter()
            .chain(source.sharable_platforms.iter())
            .all(|value| value.len() <= 128)
        && source.tags.iter().all(|tag| {
            [&tag.category, &tag.first_level_tag, &tag.second_level_tag]
                .into_iter()
                .all(|level| level.tag_name.len() <= 256)
        });
    if !bounded || !text_bounded {
        return Err(soda_upstream_error(
            "Soda track metadata exceeded structural limits",
        ));
    }
    Ok(())
}

fn map_artist_summary(source: &SodaArtist) -> Option<ArtistSummary> {
    let name = bounded_text(
        if source.name.trim().is_empty() {
            &source.simple_display_name
        } else {
            &source.name
        },
        1_000,
    )?;
    let resource_ref = canonical_positive_decimal(&source.id)
        .and_then(|id| ResourceRef::new(Platform::Soda, id).ok());
    Some(ArtistSummary { resource_ref, name })
}

fn map_qualities(specs: &[SodaBitRate]) -> Vec<Quality> {
    let mut qualities = Vec::new();
    for quality in [
        Quality::Low,
        Quality::Standard,
        Quality::High,
        Quality::Lossless,
        Quality::Hires,
        Quality::Spatial,
    ] {
        if specs
            .iter()
            .any(|spec| map_quality(&spec.quality) == Some(quality))
        {
            qualities.push(quality);
        }
    }
    qualities
}

fn map_quality(value: &str) -> Option<Quality> {
    match value.trim().to_ascii_lowercase().as_str() {
        "medium" => Some(Quality::Low),
        "higher" => Some(Quality::Standard),
        "highest" => Some(Quality::High),
        "lossless" => Some(Quality::Lossless),
        "hi_res" | "hires" => Some(Quality::Hires),
        "spatial" => Some(Quality::Spatial),
        _ => None,
    }
}

pub(crate) fn normalize_image(image: &SodaImage) -> Option<String> {
    let uri = image.uri.trim();
    if uri.is_empty()
        || uri.len() > 1_024
        || uri.starts_with('/')
        || uri.contains('?')
        || uri.contains('#')
        || uri.contains('\\')
        || uri
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        || !uri
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'_' | b'-' | b'.'))
    {
        return None;
    }
    let template = image.template_prefix.trim();
    if template.len() > 128
        || !template
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return None;
    }
    image.urls.iter().find_map(|base| {
        let url = Url::parse(base.trim()).ok()?;
        let host = url.host_str()?;
        let image_node = host.strip_suffix("-luna.douyinpic.com")?;
        if !image_node
            .strip_prefix('p')?
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            || url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || !matches!(url.port(), None | Some(443))
            || url.path() != "/img/"
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return None;
        }
        let joined = url.join(uri).ok()?;
        (joined.host_str() == Some(host)
            && joined.scheme() == "https"
            && joined.query().is_none()
            && joined.fragment().is_none())
        .then(|| {
            if template.is_empty() {
                joined.to_string()
            } else {
                format!("{joined}~{template}-resize:960:960.png")
            }
        })
    })
}

fn bounded_text(value: &str, maximum_bytes: usize) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= maximum_bytes).then(|| value.to_owned())
}

pub(crate) fn canonical_positive_decimal(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()
        && !value.starts_with('0')
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u64>().is_ok_and(|value| value > 0))
    .then_some(value)
}

fn canonical_nonnegative_decimal(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()
        && (value == "0" || !value.starts_with('0'))
        && value.bytes().all(|byte| byte.is_ascii_digit()))
    .then_some(value)
}

pub(crate) fn unix_rfc3339(timestamp: u64) -> Option<String> {
    let days = i64::try_from(timestamp / 86_400).ok()?;
    let seconds = timestamp % 86_400;
    let shifted_days = days.checked_add(719_468)?;
    let era = shifted_days / 146_097;
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    if !(0..=9_999).contains(&year) {
        return None;
    }
    let hour = seconds / 3_600;
    let minute = (seconds % 3_600) / 60;
    let second = seconds % 60;
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

pub(crate) async fn read_bounded_response(
    response: reqwest::Response,
    operation: &str,
) -> Result<Vec<u8>> {
    let mut response = response;
    let status = response.status();
    if !status.is_success() {
        return Err(soda_http_error(status));
    }
    if response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_API_RESPONSE_BYTES)
    {
        return Err(soda_upstream_error(format!(
            "{operation} response exceeded the size limit"
        )));
    }
    let maximum = usize::try_from(MAX_API_RESPONSE_BYTES).unwrap_or(usize::MAX);
    let mut body = Vec::with_capacity(
        response
            .content_length()
            .and_then(|length| usize::try_from(length).ok())
            .unwrap_or_default()
            .min(maximum),
    );
    while let Some(chunk) = response.chunk().await.map_err(soda_network_error)? {
        if body.len().saturating_add(chunk.len()) > maximum {
            return Err(soda_upstream_error(format!(
                "{operation} response exceeded the size limit"
            )));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn read_bounded_media_response(
    mut response: reqwest::Response,
    expected_size: u64,
) -> Result<Vec<u8>> {
    if response.status() != StatusCode::OK {
        return Err(soda_media_http_error(response.status()));
    }
    if expected_size == 0 || expected_size > MAX_MEDIA_RESPONSE_BYTES {
        return Err(soda_upstream_error(
            "Soda media declared a size outside the local delivery limit",
        ));
    }
    if response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|length| length != expected_size)
    {
        return Err(soda_upstream_error(
            "Soda media response length did not match its authorization",
        ));
    }
    let maximum = usize::try_from(MAX_MEDIA_RESPONSE_BYTES).unwrap_or(usize::MAX);
    let expected = usize::try_from(expected_size)
        .map_err(|_| soda_upstream_error("Soda media size is unsupported on this platform"))?;
    let mut body = Vec::with_capacity(expected.min(maximum));
    while let Some(chunk) = response.chunk().await.map_err(soda_network_error)? {
        if body.len().saturating_add(chunk.len()) > expected {
            return Err(soda_upstream_error(
                "Soda media response exceeded its authorized size",
            ));
        }
        body.extend_from_slice(&chunk);
    }
    if body.len() != expected {
        return Err(soda_upstream_error(
            "Soda media response ended before its authorized size",
        ));
    }
    Ok(body)
}

fn validate_unencrypted_audio(
    bytes: Vec<u8>,
    spec: &SodaPublicMediaSpec,
) -> Result<DecryptedSodaAudio> {
    let codec = spec.codec.to_ascii_lowercase();
    let format = match codec.as_str() {
        "aac" => SodaAudioFormat::Aac,
        "alac" => SodaAudioFormat::Alac,
        "flac" => SodaAudioFormat::Flac,
        _ => {
            return Err(soda_upstream_error(
                "Soda returned an unrecognized unencrypted audio container",
            ));
        }
    };
    crate::media::plaintext::validate(bytes, format)
}

fn validate_decrypted_codec(audio: &DecryptedSodaAudio, declared_codec: &str) -> Result<()> {
    let valid = match declared_codec.to_ascii_lowercase().as_str() {
        "aac" => {
            audio.format == SodaAudioFormat::Aac
                && audio.container == SodaAudioContainer::IsoBaseMedia
        }
        "alac" => {
            audio.format == SodaAudioFormat::Alac
                && audio.container == SodaAudioContainer::IsoBaseMedia
        }
        "flac" => {
            audio.format == SodaAudioFormat::Flac && audio.container == SodaAudioContainer::Flac
        }
        _ => false,
    };
    if !valid {
        return Err(soda_upstream_error(
            "Soda decrypted audio did not match its declared codec",
        ));
    }
    Ok(())
}

pub(crate) fn soda_network_error(error: reqwest::Error) -> TuneWeaveError {
    let code = if error.is_timeout() {
        ErrorCode::UpstreamTimeout
    } else {
        ErrorCode::UpstreamError
    };
    TuneWeaveError::new(code, "Soda API request failed")
        .with_platform(Platform::Soda)
        .retryable(true)
        .with_source(&error.without_url())
}

pub(crate) fn soda_http_error(status: StatusCode) -> TuneWeaveError {
    let code = if status == StatusCode::TOO_MANY_REQUESTS {
        ErrorCode::RateLimited
    } else {
        ErrorCode::UpstreamError
    };
    TuneWeaveError::new(code, format!("Soda API returned HTTP {status}"))
        .with_platform(Platform::Soda)
        .retryable(status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS)
        .with_details(json!({ "http_status": status.as_u16() }))
}

fn soda_media_http_error(status: StatusCode) -> TuneWeaveError {
    let code = if status == StatusCode::TOO_MANY_REQUESTS {
        ErrorCode::RateLimited
    } else if status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED {
        ErrorCode::PermissionDenied
    } else {
        ErrorCode::UpstreamError
    };
    TuneWeaveError::new(code, format!("Soda media CDN returned HTTP {status}"))
        .with_platform(Platform::Soda)
        .retryable(status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS)
        .with_details(json!({ "http_status": status.as_u16() }))
}

fn soda_invalid_request(message: impl Into<String>) -> TuneWeaveError {
    TuneWeaveError::invalid_request(message).with_platform(Platform::Soda)
}

pub(crate) fn soda_upstream_error(message: impl Into<String>) -> TuneWeaveError {
    TuneWeaveError::new(ErrorCode::UpstreamError, message).with_platform(Platform::Soda)
}

#[cfg(test)]
pub(crate) fn test_account_playlist_fixture() -> serde_json::Value {
    serde_json::from_slice(&tests::playlist_fixture(false)).unwrap()
}

#[cfg(test)]
pub(crate) fn test_account_track_fixture(preview: bool) -> Vec<u8> {
    let mut body: serde_json::Value =
        serde_json::from_slice(&tests::availability_fixture(preview)).unwrap();
    body["status_code"] = json!(0);
    body["lyric"] = json!({"content":"[0,1000]<0,500,0>测试"});
    serde_json::to_vec(&body).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_summary_keeps_track_operations_static_and_failures_classified() {
        assert_eq!(soda_track_v2_operation("Soda track detail"), "track_detail");
        assert_eq!(
            soda_track_v2_operation("Soda audio content"),
            "audio_content_metadata"
        );

        let denied = TuneWeaveError::new(ErrorCode::PermissionDenied, "sensitive platform text")
            .with_platform(Platform::Soda);
        assert_eq!(
            soda_upstream_classification(&denied),
            (
                UpstreamBusinessClass::RejectedError,
                UpstreamOutcome::Failure {
                    code: ErrorCode::PermissionDenied,
                    retryable: false
                }
            )
        );

        let timeout = TuneWeaveError::new(ErrorCode::UpstreamTimeout, "sensitive transport text")
            .with_platform(Platform::Soda)
            .retryable(true);
        assert_eq!(
            soda_upstream_classification(&timeout),
            (
                UpstreamBusinessClass::Unavailable,
                UpstreamOutcome::Failure {
                    code: ErrorCode::UpstreamTimeout,
                    retryable: true
                }
            )
        );
    }
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn media_fetch_accepts_new_official_cdn_node_shapes_and_ports() {
        assert!(
            validate_media_url(
                "https://edge-other.douyinvod.com:8443/new/path/audio?signature=opaque"
            )
            .is_ok()
        );
        assert!(validate_media_url("https://v3-luna.douyinvod.com/audio").is_ok());
        for value in [
            "https://douyinvod.com.evil.invalid/audio",
            "https://user:secret@v3-luna.douyinvod.com/audio",
            "https://127.0.0.1/audio",
            "file:///audio",
        ] {
            assert!(validate_media_url(value).is_err());
        }
    }

    #[test]
    fn seo_envelope_keeps_identity_and_lyric_precedence_and_rejects_business_errors() {
        let mut legacy: serde_json::Value = serde_json::from_str(TRACK_DETAIL_RESPONSE).unwrap();
        let track = legacy.as_object_mut().unwrap().remove("track").unwrap();
        legacy["seo_track"] = json!({"track": track, "lyric": {"content": "nested"}});
        let identity = SodaTrackIdentity::parse("7304719759323564095").unwrap();
        let bytes = serde_json::to_vec(&legacy).unwrap();
        assert_eq!(
            parse_track_detail_response(&bytes, &identity).unwrap().id,
            identity.id()
        );
        assert_eq!(
            parse_track_envelope(&bytes).unwrap().lyric.content,
            "not part of track detail"
        );
        legacy["lyric"]["content"] = json!("");
        assert_eq!(
            parse_track_envelope(&serde_json::to_vec(&legacy).unwrap())
                .unwrap()
                .lyric
                .content,
            "nested"
        );
        legacy["track"] = json!({"id": "123"});
        assert!(parse_track_envelope(&serde_json::to_vec(&legacy).unwrap()).is_err());
        legacy.as_object_mut().unwrap().remove("track");
        legacy["status_code"] = json!(403);
        assert!(parse_track_envelope(&serde_json::to_vec(&legacy).unwrap()).is_err());
    }

    #[test]
    fn seo_image_templates_are_bounded_path_suffixes() {
        let mut image = SodaImage {
            uri: "tos-cn-v-2774c002/cover".to_owned(),
            urls: vec!["https://p3-luna.douyinpic.com/img/".to_owned()],
            template_prefix: "tplv-b829550vbb".to_owned(),
        };
        assert!(
            normalize_image(&image)
                .unwrap()
                .ends_with("~tplv-b829550vbb-resize:960:960.png")
        );
        image.template_prefix = "../bad?url=x".to_owned();
        assert!(normalize_image(&image).is_none());
    }

    const SEARCH_RESPONSE: &str = r#"{
      "status_info":{"log_id":"safe-log","now":1785335031,"now_ts_ms":1785335031384},
      "result_groups":[{
        "id":"tracks","next_cursor":"20","has_more":true,
        "data":[{"entity":{"track":{
          "id":"7304719759323564095","name":"落了白","duration":180822,
          "vid":"v10ad6g50000d6po467og65ocf8m2mcg",
          "artists":[{"id":"6795393014723250177","name":"蒋雪儿Snow.J","url_avatar":{"uri":"tos-cn-v-2774c002/avatar","urls":["https://p3-luna.douyinpic.com/img/"]}}],
          "album":{"id":"7304719759323580479","name":"落了白","release_date":1606665600,"url_cover":{"uri":"tos-cn-v-2774c002/cover","urls":["https://p6-luna.douyinpic.com/img/"]}},
          "bit_rates":[{"br":66163,"size":1495476,"quality":"medium"},{"br":132219,"size":2988531,"quality":"higher"},{"br":260264,"size":5882690,"quality":"highest"}],
          "preview":{"vid":"preview","start":107904,"duration":60001,"bit_rates":[{"br":68413,"size":513101,"quality":"medium"}]},
          "audition_info":{"vid":"preview","start_time_ms":107904,"duration_ms":60001},
          "label_info":{"only_vip_download":true,"only_vip_playable":true,"quality_only_vip_can_download":["medium","higher","highest","lossless"],"quality_only_vip_can_play":["lossless"],"quality_map":{"lossless":{"play_detail":{"condition":"benefit_play_lossless","need_vip":true,"need_purchase":false}}}}
        }}}]
      }],
      "extra":{"log_extra":"redacted"}
    }"#;

    const TRACK_DETAIL_RESPONSE: &str = r#"{
      "status_info":{"log_id":"safe-detail","now":1785336862,"now_ts_ms":1785336862374},
      "risk_result":0,
      "track":{
        "id":"7304719759323564095","name":"落了白","duration":180822,
        "media_type":"track","vid":"v03ad6g10000cli4pgjc77u93k8r7pbg",
        "artists":[{"id":"6795393014723250177","name":"蒋雪儿Snow.J"}],
        "album":{"id":"7304719759323580479","name":"落了白","release_date":1606665600,"url_cover":{"uri":"tos-cn-v-2774c002/cover","urls":["https://p6-luna.douyinpic.com/img/"]}},
        "bit_rates":[{"br":66163,"size":1495476,"quality":"medium"},{"br":260264,"size":5882690,"quality":"highest"}],
        "state":{"offline":false},
        "stats":{"count_collected":3548864,"count_comment":9024,"count_shared":18667},
        "song_maker_team":{"composers":[{"name":"刘涛"}],"lyricists":[{"name":"堇临|刘涛"}]},
        "chorus":{"start":29184,"duration":0},"first_vocal":{"start":3072,"duration":26112},
        "lang_codes":["ZH"],"sharable_platforms":["link","wechat"],
        "tags":[{"category":{"tag_id":1,"tag_name":"Genre"},"first_level_tag":{"tag_id":6730932201380170498,"tag_name":"Pop"}}],
        "karaoke":{"supported":true},"vocal":1,
        "label_info":{"only_vip_download":true,"quality_only_vip_can_play":["lossless"]}
      },
      "lyric":{"content":"not part of track detail"},
      "track_player":{"url_player_info":"https://vod-luna.douyin.com/?token=private","video_model":"private-player-model"}
    }"#;

    #[test]
    fn search_maps_stable_identity_metadata_catalog_quality_and_rights() {
        let page = parse_search_response(SEARCH_RESPONSE.as_bytes(), 0)
            .expect("parse Soda search response");
        assert!(page.has_more);
        assert_eq!(page.next_cursor, Some(20));
        assert_eq!(page.tracks.len(), 1);
        let track = &page.tracks[0];
        assert_eq!(track.resource_ref.to_string(), "soda:7304719759323564095");
        assert_eq!(track.name, "落了白");
        assert_eq!(track.duration_ms, Some(180_822));
        assert_eq!(track.artists[0].name, "蒋雪儿Snow.J");
        assert_eq!(
            track.album.as_ref().map(|album| album.name.as_str()),
            Some("落了白")
        );
        assert_eq!(
            track.available_qualities,
            [Quality::Low, Quality::Standard, Quality::High]
        );
        assert_eq!(track.playable, None);
        assert_eq!(track.extensions["rights"]["only_vip_playable"], true);
        assert_eq!(track.extensions["preview"]["duration"], 60_001);
        assert_eq!(
            track
                .album
                .as_ref()
                .and_then(|album| album.cover_url.as_deref()),
            Some("https://p6-luna.douyinpic.com/img/tos-cn-v-2774c002/cover")
        );
    }

    #[test]
    fn search_rejects_cursor_identity_and_group_drift() {
        let stalled = SEARCH_RESPONSE.replace("\"next_cursor\":\"20\"", "\"next_cursor\":\"0\"");
        assert!(parse_search_response(stalled.as_bytes(), 0).is_err());
        let invalid_id = SEARCH_RESPONSE.replace("7304719759323564095", "07304719759323564095");
        assert!(parse_search_response(invalid_id.as_bytes(), 0).is_err());
        let wrong_group = SEARCH_RESPONSE.replace("\"id\":\"tracks\"", "\"id\":\"albums\"");
        assert!(parse_search_response(wrong_group.as_bytes(), 0).is_err());
    }

    #[test]
    fn track_detail_tolerates_unknown_vocal_shapes() {
        let id = SodaTrackIdentity::parse("7304719759323564095").unwrap();
        for (field, expected) in [
            ("", None),
            ("null", None),
            ("true", None),
            ("2.0", None),
            (r#""2""#, None),
            ("{}", None),
            ("1", Some(1)),
            ("2", Some(2)),
        ] {
            let replacement = if field.is_empty() {
                String::new()
            } else {
                format!(r#""vocal":{field},"#)
            };
            let body = TRACK_DETAIL_RESPONSE.replace(r#""vocal":1,"#, &replacement);
            let track = parse_track_detail_response(body.as_bytes(), &id).unwrap();
            assert_eq!(
                track.extensions.get("vocal").and_then(|v| v.as_i64()),
                expected
            );
            assert_eq!(
                track
                    .extensions
                    .get("is_instrumental")
                    .and_then(|v| v.as_bool()),
                expected.map(|v| v == 2)
            );
        }
    }

    #[test]
    fn track_detail_maps_rich_metadata_without_exposing_ephemeral_playback_data() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let track = parse_track_detail_response(TRACK_DETAIL_RESPONSE.as_bytes(), &identity)
            .expect("parse Soda track detail");
        assert_eq!(track.resource_ref.to_string(), "soda:7304719759323564095");
        assert_eq!(track.name, "落了白");
        assert_eq!(track.duration_ms, Some(180_822));
        assert_eq!(track.available_qualities, vec![Quality::Low, Quality::High]);
        assert_eq!(track.playable, None);
        assert_eq!(track.extensions["backend"], "official_seo_track");
        assert_eq!(track.extensions["stats"]["count_collected"], 3_548_864);
        assert_eq!(track.extensions["credits"]["composers"][0]["name"], "刘涛");
        assert_eq!(track.extensions["karaoke"]["supported"], true);
        assert_eq!(
            track.extensions["canonical_share_url"],
            "https://www.qishui.com/track/7304719759323564095"
        );
        let serialized = serde_json::to_string(&track).expect("serialize Soda track detail");
        assert!(!serialized.contains("private"));
        assert!(!serialized.contains("url_player_info"));
        assert!(!serialized.contains("video_model"));
    }

    #[test]
    fn track_detail_rejects_identity_media_risk_and_structure_drift() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let wrong_id = TRACK_DETAIL_RESPONSE.replace("7304719759323564095", "7304719759323564096");
        assert!(parse_track_detail_response(wrong_id.as_bytes(), &identity).is_err());
        let wrong_media =
            TRACK_DETAIL_RESPONSE.replace("\"media_type\":\"track\"", "\"media_type\":\"podcast\"");
        assert!(parse_track_detail_response(wrong_media.as_bytes(), &identity).is_err());
        let risk = TRACK_DETAIL_RESPONSE.replace("\"risk_result\":0", "\"risk_result\":1");
        assert!(parse_track_detail_response(risk.as_bytes(), &identity).is_err());
        let oversized = TRACK_DETAIL_RESPONSE.replace(
            "\"lang_codes\":[\"ZH\"]",
            &format!("\"lang_codes\":{}", json!(vec!["ZH"; 33])),
        );
        assert!(parse_track_detail_response(oversized.as_bytes(), &identity).is_err());
    }

    #[test]
    fn lyrics_keep_word_sync_primary_and_derive_plain_without_overwriting_it() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let raw = "[3150,1000]<0,400,0>你<400,600,0>好\n[5000,500]<0,500,7>！";
        let mut response: serde_json::Value =
            serde_json::from_str(TRACK_DETAIL_RESPONSE).expect("detail fixture JSON");
        response["lyric"]["content"] = json!(raw);
        let body = serde_json::to_vec(&response).expect("serialize lyric fixture");
        let lyrics = parse_lyrics_response(&body, &identity).expect("parse Soda lyrics");
        assert_eq!(lyrics.track_ref.to_string(), "soda:7304719759323564095");
        assert_eq!(lyrics.format, "krc");
        assert_eq!(lyrics.word_synced.as_deref(), Some(raw));
        assert_eq!(
            lyrics.plain.as_deref(),
            Some("[00:03.150]你好\n[00:05.000]！")
        );
        assert_eq!(lyrics.translated, None);
        assert_eq!(lyrics.romanized, None);
        assert_eq!(lyrics.extensions["line_count"], 2);
        assert_eq!(lyrics.extensions["word_count"], 3);
        assert_eq!(lyrics.extensions["plain_derived_from_word_synced"], true);
        assert_eq!(lyrics.contributors[0].role, "lyricist");
        assert_eq!(lyrics.contributors[0].name, "堇临|刘涛");
    }

    #[test]
    fn lyrics_map_pc_original_contributor_and_keep_android_and_unproven_pc_translation_credits_out()
    {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let mut response: serde_json::Value =
            serde_json::from_str(TRACK_DETAIL_RESPONSE).expect("detail fixture JSON");
        response["lyric"] = json!({
            "type": "lrc",
            "content": "[00:00.00]PC original",
            "lyric_contributor": {"user": {"nickname": "PC author"}},
            "translation_contributor": {},
            "translations": {"cn": "[00:00.00]PC translation"}
        });
        response["track"]["lyric"] = json!({
            "type": "lrc",
            "content": "[00:00.00]Android original",
            "lyric_contributor": {"user": {"nickname": "Android author"}},
            "lang_translations": {
                "CHINESE": {
                    "content": "[00:00.00]Android translation",
                    "lyric_contributor": {"user": {"nickname": "Android translator"}}
                }
            }
        });
        let body = serde_json::to_vec(&response).expect("serialize lyric fixture");

        let lyrics = parse_lyrics_response(&body, &identity).expect("parse PC lyrics");

        assert_eq!(lyrics.plain.as_deref(), Some("[00:00.00]PC original"));
        assert_eq!(
            lyrics.translated.as_deref(),
            Some("[00:00.00]PC translation")
        );
        assert!(lyrics.contributors.iter().any(|contributor| {
            contributor.role == "lyric_contributor" && contributor.name == "PC author"
        }));
        assert!(!lyrics.contributors.iter().any(|contributor| {
            contributor.role == "lyric_contributor" && contributor.name == "Android author"
        }));
        assert!(
            !lyrics
                .contributors
                .iter()
                .any(|contributor| { contributor.role == "translation_contributor" })
        );

        for pc_author in [
            None,
            Some(json!({})),
            Some(json!({"user": {}})),
            Some(json!({"user": {"nickname": " "}})),
        ] {
            let mut response_without_author = response.clone();
            if let Some(pc_author) = pc_author {
                response_without_author["lyric"]["lyric_contributor"] = pc_author;
            } else {
                response_without_author["lyric"]
                    .as_object_mut()
                    .expect("PC lyric object")
                    .remove("lyric_contributor");
            }
            let body = serde_json::to_vec(&response_without_author)
                .expect("serialize missing-author fixture");
            let lyrics =
                parse_lyrics_response(&body, &identity).expect("parse missing PC contributor");
            assert!(!lyrics.contributors.iter().any(|contributor| {
                matches!(
                    contributor.role.as_str(),
                    "lyric_contributor" | "translation_contributor"
                )
            }));
        }
    }

    #[test]
    fn lyrics_map_android_original_and_chinese_translation_contributors_and_ignore_empty_users() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let mut response: serde_json::Value =
            serde_json::from_str(TRACK_DETAIL_RESPONSE).expect("detail fixture JSON");
        response["lyric"] = json!({});
        response["track"]["lyric"] = json!({
            "type": "lrc",
            "content": "[00:00.00]Android original",
            "lyric_contributor": {"user": {"nickname": "Android author"}},
            "lang_translations": {
                "CHINESE": {
                    "content": "[00:00.00]Android translation",
                    "lyric_contributor": {"user": {"nickname": "Android translator"}}
                }
            }
        });
        let body = serde_json::to_vec(&response).expect("serialize Android lyric fixture");

        let lyrics = parse_lyrics_response(&body, &identity).expect("parse Android lyrics");

        assert_eq!(lyrics.plain.as_deref(), Some("[00:00.00]Android original"));
        assert_eq!(
            lyrics.translated.as_deref(),
            Some("[00:00.00]Android translation")
        );
        assert!(lyrics.contributors.iter().any(|contributor| {
            contributor.role == "lyric_contributor" && contributor.name == "Android author"
        }));
        assert!(lyrics.contributors.iter().any(|contributor| {
            contributor.role == "translation_contributor"
                && contributor.name == "Android translator"
        }));

        response["track"]["lyric"]["lyric_contributor"] = json!({"user": {"nickname": " "}});
        response["track"]["lyric"]["lang_translations"]["CHINESE"]["lyric_contributor"] = json!({});
        let body = serde_json::to_vec(&response).expect("serialize empty-contributor fixture");
        let lyrics = parse_lyrics_response(&body, &identity).expect("parse empty contributors");
        assert!(!lyrics.contributors.iter().any(|contributor| {
            matches!(
                contributor.role.as_str(),
                "lyric_contributor" | "translation_contributor"
            )
        }));
    }

    #[test]
    fn lyrics_reject_malformed_or_lossy_word_timing_instead_of_downgrading() {
        for raw in [
            "plain text only",
            "[0,1000]text without tag",
            "[0,1000]<900,200,0>past line end",
            "[0,1000]<0,500,0>",
            "[0,1000]<0,500>missing field",
            "[0,1000]<500,200,0>后<100,200,0>前",
        ] {
            assert!(parse_word_synced_lyrics(raw).is_err(), "{raw}");
        }
        assert!(parse_word_synced_lyrics("[0,1000]<0,500,0>好\0").is_err());
    }

    pub(super) fn availability_fixture(preview: bool) -> Vec<u8> {
        let mut response: serde_json::Value =
            serde_json::from_str(TRACK_DETAIL_RESPONSE).expect("detail fixture JSON");
        let full_vid = "v03ad6g10000cli4pgjc77u93k8r7pbg";
        let preview_vid = "v10ad6g50000d6po467og65ocf8m2mcg";
        response["track"]["vid"] = json!(full_vid);
        response["track"]["preview"] = json!({
            "vid": preview_vid,
            "start": 107_904,
            "duration": 60_001,
            "bit_rates": []
        });
        response["track"]["audition_info"] = json!({
            "vid": preview_vid,
            "start_time_ms": 107_904,
            "duration_ms": 60_001
        });
        let media_id = if preview { preview_vid } else { full_vid };
        let duration = if preview { 60.001 } else { 180.822 };
        let variants = [
            ("highest", 260_477_u64, 1_953_579_u64),
            ("higher", 132_424_u64, 993_185_u64),
            ("medium", 68_413_u64, 513_101_u64),
        ]
        .into_iter()
        .map(|(quality, bitrate, size)| {
            json!({
                "main_url": format!("https://v1-test-luna.douyinvod.com/media/{quality}?a=1"),
                "backup_url": [format!("https://v2-test-luna.douyinvod.com/media/{quality}?a=1")],
                "video_meta": {
                    "quality": quality,
                    "vtype": "m4a",
                    "bitrate": bitrate,
                    "real_bitrate": bitrate,
                    "size": size,
                    "codec_type": "aac",
                    "audio_sample_rate": "44100",
                    "file_id": "not-exported",
                    "file_hash": "not-exported"
                },
                "encrypt_info": {
                    "encrypt": true,
                    "kid": "42424242424242424242424242424242",
                    "spade_a": "cHJpdmF0ZS1zcGFkZQ==",
                    "encryption_method": "cenc-aes-ctr"
                }
            })
        })
        .collect::<Vec<_>>();
        let model = json!({
            "status": 10,
            "message": "success",
            "video_id": media_id,
            "enable_ssl": true,
            "video_duration": duration,
            "media_type": "audio",
            "url_expire": 1_785_423_262_u64,
            "video_list": variants
        });
        response["track_player"] = json!({
            "expire_at": 1_785_423_262_u64,
            "media_id": media_id,
            "video_model": serde_json::to_string(&model).expect("serialize video model"),
            "url_player_info": "https://vod-luna.douyin.com/?token=private"
        });
        serde_json::to_vec(&response).expect("serialize availability fixture")
    }

    fn mutate_availability_fixture(mutator: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
        let mut response: serde_json::Value =
            serde_json::from_slice(&availability_fixture(false)).expect("availability JSON");
        let model_text = response["track_player"]["video_model"]
            .as_str()
            .expect("video model");
        let mut model: serde_json::Value =
            serde_json::from_str(model_text).expect("video model JSON");
        mutator(&mut model);
        response["track_player"]["video_model"] =
            json!(serde_json::to_string(&model).expect("serialize changed model"));
        serde_json::to_vec(&response).expect("serialize changed availability")
    }

    pub(super) fn playlist_fixture(has_more: bool) -> Vec<u8> {
        let detail: serde_json::Value =
            serde_json::from_str(TRACK_DETAIL_RESPONSE).expect("detail fixture JSON");
        let track = detail["track"].clone();
        serde_json::to_vec(&json!({
            "status_info": {
                "log_id": "playlist-log",
                "now": 1_785_333_200_u64,
                "now_ts_ms": 1_785_333_200_123_u64
            },
            "has_more": has_more,
            "next_cursor": if has_more { "100" } else { "2" },
            "playlist": {
                "id": "7200303561195061287",
                "title": "公开歌单",
                "public_title": "公开歌单",
                "desc": "保持顺序和重复项",
                "url_cover": track["album"]["url_cover"].clone(),
                "count_tracks": 2,
                "owner": {
                    "id": "2186250840705864",
                    "nickname": "创建者",
                    "public_name": "公开创建者"
                },
                "stats": {
                    "count_collected": 100,
                    "count_shared": 20,
                    "count_commented": 3
                },
                "resource_cnt": { "track_cnt": 3 },
                "create_time": 1_676_561_486,
                "update_time": 1_785_333_243,
                "review_status": "Accept",
                "type": 2,
                "current_sort_type": 1,
                "all_sort_types": [1, 4, 5]
            },
            "media_resources": [
                {
                    "id": track["id"].clone(),
                    "type": "track",
                    "entity": { "track_wrapper": { "track": track.clone() } }
                },
                {
                    "id": track["id"].clone(),
                    "type": "track",
                    "entity": { "track_wrapper": { "track": track } }
                }
            ]
        }))
        .expect("serialize playlist fixture")
    }

    fn album_fixture(has_error: bool) -> Vec<u8> {
        let detail: serde_json::Value =
            serde_json::from_str(TRACK_DETAIL_RESPONSE).expect("detail fixture JSON");
        let mut track = detail["track"].clone();
        track["album"]["id"] = json!("7528799183039825936");
        track["album"]["name"] = json!("通俗说唱");
        track["album"]["release_date"] = json!(1_752_969_600_u64);
        let router = json!({
            "loaderData": {
                "album_page": {
                    "albumInfo": {
                        "id": "7528799183039825936",
                        "name": "通俗说唱",
                        "artists": [{
                            "id": "6795393014723250177",
                            "name": "专辑艺人"
                        }],
                        "company": "发行公司",
                        "count_tracks": 2,
                        "url_cover": track["album"]["url_cover"].clone(),
                        "release_date": 1_752_969_600_u64,
                        "pclines": ["第一行包含 } 和引号 \"", "第二行"],
                        "hasError": has_error
                    },
                    "trackList": [track.clone(), track]
                }
            }
        });
        format!(
            "<!doctype html><script>const before = {{safe: true}}; _ROUTER_DATA = {}; const after = 1;</script>",
            serde_json::to_string(&router).expect("serialize album router fixture")
        )
        .into_bytes()
    }

    #[test]
    fn availability_distinguishes_full_media_from_preview_and_hides_crypto_material() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let request = TrackAvailabilityRequest::new(200_000);
        let full =
            parse_track_availability_response(&availability_fixture(false), &identity, &request)
                .expect("parse full Soda media");
        assert!(full.playable);
        assert_eq!(full.actual_bitrate, Some(132_424));
        assert_eq!(full.extensions["preview_available"], false);
        assert_eq!(full.extensions["encrypted"], true);
        assert_eq!(full.extensions["requires_local_decryption"], true);

        let preview =
            parse_track_availability_response(&availability_fixture(true), &identity, &request)
                .expect("parse Soda preview media");
        assert!(!preview.playable);
        assert_eq!(preview.actual_bitrate, None);
        assert_eq!(preview.extensions["preview_available"], true);
        assert_eq!(preview.extensions["preview_start_ms"], 107_904);
        assert_eq!(preview.extensions["preview_duration_ms"], 60_001);
        assert_eq!(preview.extensions["preview_actual_bitrate"], 132_424);
        let serialized = serde_json::to_string(&preview).expect("serialize Soda availability");
        for secret in [
            "42424242424242424242424242424242",
            "cHJpdmF0ZS1zcGFkZQ==",
            "url_player_info",
            "token=private",
            "file_id",
            "file_hash",
        ] {
            assert!(!serialized.contains(secret), "must hide {secret}");
        }
    }

    #[test]
    fn playlist_page_preserves_metadata_order_duplicates_and_opaque_cursor() {
        let page = parse_playlist_response(&playlist_fixture(true), "7200303561195061287", 0, 100)
            .expect("parse Soda playlist page");
        assert_eq!(
            page.playlist.resource_ref.to_string(),
            "soda:7200303561195061287"
        );
        assert_eq!(page.playlist.name, "公开歌单");
        assert_eq!(page.playlist.track_count, Some(2));
        assert_eq!(
            page.playlist
                .creator
                .as_ref()
                .map(|value| value.name.as_str()),
            Some("公开创建者")
        );
        assert_eq!(page.playlist.extensions["raw_resource_count"], 3);
        assert_eq!(page.tracks.len(), 2);
        assert_eq!(page.tracks[0].resource_ref, page.tracks[1].resource_ref);
        assert_eq!(page.next_cursor, Some(100));
        assert!(page.has_more);
        assert!(
            parse_playlist_response(
                &playlist_fixture(false),
                "7200303561195061287",
                0,
                UPSTREAM_PLAYLIST_PAGE_SIZE,
            )
            .is_ok()
        );
        assert!(
            parse_playlist_response(
                &playlist_fixture(false),
                "7200303561195061287",
                0,
                UPSTREAM_PLAYLIST_PAGE_SIZE + 1,
            )
            .is_err()
        );
    }

    #[test]
    fn playlist_page_rejects_identity_cursor_page_and_platform_error_drift() {
        assert!(parse_playlist_response(&playlist_fixture(true), "1", 0, 100).is_err());

        let mut cursor: serde_json::Value =
            serde_json::from_slice(&playlist_fixture(true)).expect("playlist fixture JSON");
        cursor["next_cursor"] = json!("0");
        assert!(
            parse_playlist_response(
                &serde_json::to_vec(&cursor).expect("cursor fixture"),
                "7200303561195061287",
                0,
                100,
            )
            .is_err()
        );

        let mut item: serde_json::Value =
            serde_json::from_slice(&playlist_fixture(false)).expect("playlist fixture JSON");
        item["media_resources"][0]["id"] = json!("1");
        assert!(
            parse_playlist_response(
                &serde_json::to_vec(&item).expect("item fixture"),
                "7200303561195061287",
                0,
                100,
            )
            .is_err()
        );

        let missing = br#"{
            "status_code":1000005,
            "status_info":{"log_id":"missing","now":1,"now_ts_ms":1000}
        }"#;
        let error =
            parse_playlist_response(missing, "1", 0, 100).expect_err("missing Soda playlist");
        assert_eq!(error.code, ErrorCode::ResourceNotFound);
        assert_eq!(error.details["platform_code"], 1_000_005);
    }

    #[test]
    fn business_rejections_expose_sanitized_soda_diagnostics() {
        let error = parse_track_envelope(
            r#"{
            "status_code":403,
            "status_info":{"status_msg":"播放受限 https://cdn.example/link?token=very-private"}
        }"#
            .as_bytes(),
        )
        .err()
        .expect("upstream track rejection");
        assert_eq!(error.code, ErrorCode::UpstreamError);
        assert!(!error.retryable);
        assert_eq!(error.details["platform_code"], 403);
        assert!(error.message.contains("播放受限"));
        assert!(error.message.contains("403"));
        assert!(!format!("{error:?}").contains("very-private"));

        let search_error = parse_search_response(
            br#"{"status_info":{"status_code":99,"status_msg":"try again later"},"extra":{"empty_search":1}}"#,
            0,
        )
        .expect_err("a search rejection is not an empty search");
        assert_eq!(search_error.code, ErrorCode::UpstreamError);
        assert_eq!(search_error.details["platform_code"], 99);
        assert_eq!(search_error.details["upstream_message"], "try again later");
    }

    #[test]
    fn album_page_maps_complete_ordered_snapshot_without_leaking_page_metadata() {
        let page = parse_album_share_page(&album_fixture(false), "7528799183039825936")
            .expect("parse Soda album share page");
        assert_eq!(
            page.album.resource_ref.to_string(),
            "soda:7528799183039825936"
        );
        assert_eq!(page.album.name, "通俗说唱");
        assert_eq!(page.album.description, "第一行包含 } 和引号 \"\n第二行");
        assert_eq!(page.album.company.as_deref(), Some("发行公司"));
        assert_eq!(
            page.album.published_at.as_deref(),
            Some("2025-07-20T00:00:00Z")
        );
        assert_eq!(page.album.track_count, Some(2));
        assert_eq!(page.album.artists[0].name, "专辑艺人");
        assert_eq!(page.tracks.len(), 2);
        assert_eq!(page.tracks[0].resource_ref, page.tracks[1].resource_ref);
        assert_eq!(page.tracks[0].extensions["album_position"], 0);
        assert_eq!(page.tracks[1].extensions["album_position"], 1);
        assert_eq!(
            page.tracks[0]
                .album
                .as_ref()
                .and_then(|album| album.resource_ref.as_ref())
                .map(ToString::to_string)
                .as_deref(),
            Some("soda:7528799183039825936")
        );
        let serialized = serde_json::to_string(&page.album).expect("serialize Soda album");
        assert!(!serialized.contains("loaderData"));
        assert!(!serialized.contains("const before"));
    }

    #[test]
    fn album_page_rejects_missing_identity_count_track_and_router_drift() {
        assert!(parse_album_share_page(&album_fixture(false), "1").is_err());

        let source = String::from_utf8(album_fixture(false)).expect("album fixture UTF-8");
        let count_drift = source.replacen("\"count_tracks\":2", "\"count_tracks\":3", 1);
        assert!(parse_album_share_page(count_drift.as_bytes(), "7528799183039825936").is_err());
        let track_drift = source.replace(
            "\"album\":{\"id\":\"7528799183039825936\"",
            "\"album\":{\"id\":\"7528799183039825937\"",
        );
        assert!(parse_album_share_page(track_drift.as_bytes(), "7528799183039825936").is_err());

        let missing = parse_album_share_page(&album_fixture(true), "7528799183039825936")
            .expect_err("missing Soda album");
        assert_eq!(missing.code, ErrorCode::ResourceNotFound);
        assert!(parse_album_share_page(b"<html>no router data</html>", "1").is_err());
        assert!(extract_router_json(b"_ROUTER_DATA = {\"open\":true").is_err());
    }

    #[test]
    fn availability_rejects_untrusted_media_identity_encryption_and_expiry() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let request = TrackAvailabilityRequest::default();
        let evil = mutate_availability_fixture(|model| {
            model["video_list"][0]["main_url"] = json!("https://evil.example/media");
        });
        assert!(parse_track_availability_response(&evil, &identity, &request).is_err());
        let wrong_id = mutate_availability_fixture(|model| {
            model["video_id"] = json!("unexpected-media");
        });
        assert!(parse_track_availability_response(&wrong_id, &identity, &request).is_err());
        let method = mutate_availability_fixture(|model| {
            model["video_list"][0]["encrypt_info"]["encryption_method"] = json!("unknown");
        });
        assert!(parse_track_availability_response(&method, &identity, &request).is_err());
        let expiry = mutate_availability_fixture(|model| {
            model["url_expire"] = json!(1_785_336_000_u64);
        });
        assert!(parse_track_availability_response(&expiry, &identity, &request).is_err());
    }

    #[test]
    fn explicit_empty_search_is_a_stable_empty_page() {
        let page = parse_search_response(
            br#"{"status_info":{"log_id":"x","now":1,"now_ts_ms":1000},"result_groups":[],"extra":{"empty_search":1}}"#,
            0,
        )
        .expect("parse empty Soda search");
        assert!(page.tracks.is_empty());
        assert!(!page.has_more);
        assert_eq!(page.next_cursor, None);
    }

    #[test]
    fn images_accept_only_fixed_https_luna_image_nodes_and_paths() {
        let valid = SodaImage {
            template_prefix: String::new(),
            uri: "tos-cn-v-2774c002/a_b-c.jpg".to_owned(),
            urls: vec!["https://p3-luna.douyinpic.com/img/".to_owned()],
        };
        assert_eq!(
            normalize_image(&valid).as_deref(),
            Some("https://p3-luna.douyinpic.com/img/tos-cn-v-2774c002/a_b-c.jpg")
        );
        for (base, uri) in [
            ("http://p3-luna.douyinpic.com/img/", "safe"),
            ("https://p3-luna.douyinpic.com:444/img/", "safe"),
            ("https://user@p3-luna.douyinpic.com/img/", "safe"),
            ("https://p3-luna.douyinpic.com/other/", "safe"),
            ("https://evil.example/img/", "safe"),
            ("https://p3-luna.douyinpic.com/img/", "../secret"),
            ("https://p3-luna.douyinpic.com/img/", "safe?token=x"),
        ] {
            assert!(
                normalize_image(&SodaImage {
                    template_prefix: String::new(),
                    uri: uri.to_owned(),
                    urls: vec![base.to_owned()],
                })
                .is_none(),
                "{base} {uri} must fail"
            );
        }
    }

    #[test]
    fn public_search_uses_a_fixed_https_endpoint_and_redacted_configuration() {
        let endpoint = Url::parse(SEARCH_ENDPOINT).expect("fixed Soda endpoint");
        assert_eq!(endpoint.scheme(), "https");
        assert_eq!(endpoint.host_str(), Some("api.qishui.com"));
        assert!(endpoint.username().is_empty());
        assert!(endpoint.password().is_none());
        assert!(matches!(endpoint.port(), None | Some(443)));
        assert!(endpoint.query().is_none());
        assert!(endpoint.fragment().is_none());
        let album_endpoint = Url::parse(ALBUM_SHARE_ENDPOINT).expect("fixed Soda album endpoint");
        assert_eq!(album_endpoint.scheme(), "https");
        assert_eq!(album_endpoint.host_str(), Some("www.qishui.com"));
        assert_eq!(album_endpoint.path(), "/share/album");
        assert!(matches!(album_endpoint.port(), None | Some(443)));
        assert!(album_endpoint.query().is_none());
        assert!(album_endpoint.fragment().is_none());
        assert_eq!(MAX_API_RESPONSE_BYTES, 8 * 1024 * 1024);

        let config = SodaConfig {
            proxy_url: Some("http://user:secret@example.test:8080".to_owned()),
            ..SodaConfig::default()
        };
        let debug = format!("{config:?}");
        assert!(debug.contains("[configured]"));
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("example.test"));
        let client_debug = format!("{:?}", SodaClient::test_client());
        assert!(client_debug.contains("bdms_signer_configured: false"));
        assert!(!client_debug.contains("secret"));
    }

    #[tokio::test]
    async fn qishui_login_requests_fail_closed_when_the_official_signer_is_unavailable() {
        let client = SodaClient::test_client();
        let anonymous = client
            .login_request(
                reqwest::Method::GET,
                Url::parse("https://api.qishui.com/luna/pc/me?aid=386088")
                    .expect("fixed public Qishui URL"),
            )
            .build()
            .expect("anonymous Qishui request");
        assert!(!request_requires_soda_signer(&anonymous));

        for url in [
            "https://api.qishui.com/passport/web/get_qrcode/?aid=386088",
            "https://api.qishui.com/luna/pc/me?aid=386088",
        ] {
            let mut request = client.login_request(
                reqwest::Method::GET,
                Url::parse(url).expect("fixed Qishui URL"),
            );
            if url.contains("/luna/") {
                request = request.header(COOKIE, "sessionid_ss=synthetic");
            }
            let error = client
                .send_login_request(request)
                .await
                .expect_err("unsigned Qishui request must not reach the network");
            assert_eq!(error.code, ErrorCode::CapabilityNotSupported);
        }
    }

    #[test]
    fn login_device_is_initialized_lazily_through_the_client() {
        let root = std::env::temp_dir().join(format!(
            "tuneweave-soda-client-device-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
        let path = root.join("soda-device.json");
        let client = SodaClient::new(&SodaConfig {
            proxy_url: None,
            device_path: Some(path.clone()),
            credential_store: None,
        })
        .expect("build Soda client");
        assert!(!path.exists());
        client
            .initialize_login_device()
            .expect("initialize login device");
        assert!(path.exists());
        std::fs::remove_dir_all(root).expect("remove test directory");
    }

    #[test]
    fn http_statuses_keep_rate_limits_and_retryable_failures_distinct() {
        let limited = soda_http_error(StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(limited.code, ErrorCode::RateLimited);
        assert!(limited.retryable);
        assert_eq!(limited.platform, Some(Platform::Soda));
        assert_eq!(limited.details["http_status"], 429);
        assert!(soda_http_error(StatusCode::SERVICE_UNAVAILABLE).retryable);
        assert!(!soda_http_error(StatusCode::BAD_REQUEST).retryable);
    }

    #[tokio::test]
    async fn anonymous_track_search_distinguishes_empty_http_from_no_results() {
        let empty =
            raw_test_response(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                .await;
        let error = read_anonymous_track_search_response(empty, 0, "official_android_track_search")
            .await
            .expect_err("an empty upstream body is not an empty result page");
        assert_eq!(error.code, ErrorCode::UpstreamError);
        assert_eq!(error.platform, Some(Platform::Soda));
        assert_eq!(error.details["upstream_http_status"], 200);
        assert_eq!(error.details["upstream_response_empty"], true);

        let no_results = raw_test_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 28\r\nConnection: close\r\n\r\n{\"extra\":{\"empty_search\":1}}",
        )
        .await;
        let page =
            read_anonymous_track_search_response(no_results, 0, "official_android_track_search")
                .await
                .expect("explicit upstream no-results response");
        assert!(page.tracks.is_empty());
        assert!(!page.has_more);
        assert_eq!(page.next_cursor, None);
    }

    #[tokio::test]
    async fn response_reader_enforces_declared_and_streamed_size_limits() {
        let declared = raw_test_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 9000000\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(
            read_bounded_response(declared, "declared test")
                .await
                .is_err()
        );

        let bounded = raw_test_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nsafe",
        )
        .await;
        assert_eq!(
            read_bounded_response(bounded, "bounded test")
                .await
                .expect("bounded response"),
            b"safe"
        );

        let exact = raw_test_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nsafe",
        )
        .await;
        assert_eq!(
            read_bounded_media_response(exact, 4)
                .await
                .expect("exact media response"),
            b"safe"
        );
        let wrong_length = raw_test_response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nsafe",
        )
        .await;
        assert!(read_bounded_media_response(wrong_length, 5).await.is_err());
        let redirect = raw_test_response(
            b"HTTP/1.1 302 Found\r\nLocation: https://evil.example/media\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(read_bounded_media_response(redirect, 1).await.is_err());
    }

    #[test]
    fn plaintext_media_rejects_encrypted_content_even_without_authorization_fields() {
        let spec = SodaPublicMediaSpec {
            quality: "higher".into(),
            format: "m4a".into(),
            codec: "aac".into(),
            bitrate: 128000,
            real_bitrate: 128000,
            size: player_info::encrypted_tests::AUDIO.len() as u64,
            sample_rate_hz: Some(44100),
            encrypted: false,
            encryption_method: None,
        };
        assert!(
            validate_unencrypted_audio(player_info::encrypted_tests::AUDIO.to_vec(), &spec)
                .is_err(),
            "CENC bytes must not be delivered as plaintext just because the metadata says so"
        );
    }

    #[test]
    fn unencrypted_audio_must_match_its_declared_codec_and_container() {
        let spec = SodaPublicMediaSpec {
            quality: "medium".to_owned(),
            format: "m4a".to_owned(),
            codec: "aac".to_owned(),
            bitrate: 128_000,
            real_bitrate: 128_000,
            size: crate::media::plaintext::tests::AAC.len() as u64,
            sample_rate_hz: Some(44_100),
            encrypted: false,
            encryption_method: None,
        };
        let audio = validate_unencrypted_audio(crate::media::plaintext::tests::AAC.to_vec(), &spec)
            .expect("plain ISO audio");
        validate_decrypted_codec(&audio, "aac").expect("AAC container");
        assert!(validate_decrypted_codec(&audio, "flac").is_err());
        assert!(validate_unencrypted_audio(b"not audio".to_vec(), &spec).is_err());
    }

    #[tokio::test]
    async fn soda_audio_content_preserves_validated_preview_window_after_delivery() {
        let bytes = crate::media::plaintext::tests::AAC;
        for preview in [false, true] {
            let identity = SodaTrackIdentity::parse("7304719759323564095").unwrap();
            let mut body: serde_json::Value =
                serde_json::from_slice(&availability_fixture(preview)).unwrap();
            let mut model: serde_json::Value =
                serde_json::from_str(body["track_player"]["video_model"].as_str().unwrap())
                    .unwrap();
            for row in model["video_list"].as_array_mut().unwrap() {
                row["encrypt_info"] = json!({"encrypt":false});
                row["video_meta"]["size"] = json!(bytes.len());
            }
            body["track_player"]["video_model"] = json!(serde_json::to_string(&model).unwrap());
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
                .await
                .unwrap();
            let origin =
                Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
            let task = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0_u8; 4096];
                let len = socket.read(&mut request).await.unwrap();
                assert!(
                    !String::from_utf8_lossy(&request[..len])
                        .to_ascii_lowercase()
                        .contains("cookie:")
                );
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).as_bytes()).await.unwrap();
                socket.write_all(bytes).await.unwrap();
                socket.shutdown().await.unwrap();
            });
            let client = SodaClient::test_client().with_auth_test_origin(origin);
            let media = parse_authorized_media(
                &client,
                &serde_json::to_vec(&body).unwrap(),
                &identity,
                200_000,
                "Soda audio content",
            )
            .await
            .unwrap();
            let content = client
                .deliver_audio_content(&identity, media)
                .await
                .unwrap();
            assert_eq!(content.bytes, bytes);
            assert_eq!(
                content.trial,
                preview.then_some(tuneweave_core::TrialWindow {
                    start_ms: 107_904,
                    end_ms: 167_905
                })
            );
            task.await.unwrap();
        }
        let mut body: serde_json::Value =
            serde_json::from_slice(&availability_fixture(true)).unwrap();
        body["track"]["duration"] = json!(u64::MAX);
        body["track"]["preview"]["start"] = json!(u64::MAX - 1000);
        body["track"]["audition_info"]["start_time_ms"] = json!(u64::MAX - 1000);
        let identity = SodaTrackIdentity::parse("7304719759323564095").unwrap();
        assert!(
            parse_authorized_media(
                &SodaClient::test_client(),
                &serde_json::to_vec(&body).unwrap(),
                &identity,
                200_000,
                "Soda audio content"
            )
            .await
            .is_err()
        );
    }

    async fn raw_test_response(raw: &'static [u8]) -> reqwest::Response {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("bind test HTTP listener");
        let address = listener.local_addr().expect("test listener address");
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept test request");
            let mut request = [0_u8; 1_024];
            let _ = socket.read(&mut request).await.expect("read test request");
            socket.write_all(raw).await.expect("write test response");
            socket.shutdown().await.expect("close test response");
        });
        let response = reqwest::Client::builder()
            .redirect(Policy::none())
            .build()
            .expect("build test HTTP client")
            .get(format!("http://{address}/"))
            .send()
            .await
            .expect("receive test response");
        server.await.expect("test HTTP server");
        response
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_anonymous_search_uses_the_public_aid_without_device_or_signatures() {
        let page = SodaClient::test_client()
            .search_tracks_page("落了白", 0)
            .await
            .expect("live Soda search");
        assert_eq!(page.tracks.len(), 20);
        assert_eq!(page.next_cursor, Some(20));
        assert!(page.has_more);
        assert!(page.tracks.iter().all(|track| {
            track.platform == Platform::Soda
                && track.resource_ref.platform() == Platform::Soda
                && canonical_positive_decimal(track.resource_ref.id()).is_some()
                && !track.name.is_empty()
        }));
        assert!(
            page.tracks
                .iter()
                .any(|track| track.resource_ref.id() == "7304719759323564095")
        );
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_official_short_link_resolves_without_following_arbitrary_redirects() {
        let identity = SodaClient::test_client()
            .resolve_track_identity("https://qishui.douyin.com/s/iQeFw9cE/")
            .await
            .expect("resolve official Soda short link");
        assert_eq!(identity.id(), "7304719759323564095");
        assert_eq!(
            identity.resource_ref().expect("Soda reference").to_string(),
            "soda:7304719759323564095"
        );
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_anonymous_track_detail_preserves_identity_and_hides_player_tokens() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let track = SodaClient::test_client()
            .track_detail(&identity)
            .await
            .expect("live Soda track detail");
        assert_eq!(track.resource_ref.to_string(), "soda:7304719759323564095");
        assert_eq!(track.name, "落了白");
        assert_eq!(track.duration_ms, Some(180_822));
        assert_eq!(track.extensions["backend"], "official_seo_track");
        let serialized = serde_json::to_string(&track).expect("serialize live Soda track");
        assert!(!serialized.contains("url_player_info"));
        assert!(!serialized.contains("video_model"));
        assert!(!serialized.contains("vod-luna.douyin.com"));
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_anonymous_lyrics_keep_word_and_plain_tracks_separate() {
        let identity =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid Soda track identity");
        let lyrics = SodaClient::test_client()
            .lyrics(&identity)
            .await
            .expect("live Soda lyrics");
        let plain = lyrics.plain.expect("derived plain Soda lyrics");
        let word_synced = lyrics.word_synced.expect("word-synchronized Soda lyrics");
        assert_eq!(lyrics.format, "krc");
        assert!(plain.contains("[00:"));
        assert!(!plain.contains('<'));
        assert!(word_synced.contains('<'));
        assert!(word_synced.len() > plain.len());
        assert!(
            lyrics.extensions["line_count"]
                .as_u64()
                .is_some_and(|count| count > 0)
        );
        assert!(
            lyrics.extensions["word_count"]
                .as_u64()
                .is_some_and(|count| count > 0)
        );
        assert_eq!(lyrics.translated, None);
        assert_eq!(lyrics.romanized, None);
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_anonymous_availability_distinguishes_full_and_preview_media() {
        let client = SodaClient::test_client();
        let request = TrackAvailabilityRequest::new(200_000);
        let free =
            SodaTrackIdentity::parse("6911353635137914887").expect("valid free Soda identity");
        let free = client
            .track_availability(&free, &request)
            .await
            .expect("live free Soda availability");
        assert!(free.playable);
        assert!(free.actual_bitrate.is_some());
        assert_eq!(free.extensions["preview_available"], false);
        assert_eq!(free.extensions["encrypted"], false);

        let paid =
            SodaTrackIdentity::parse("7304719759323564095").expect("valid paid Soda identity");
        let paid = client
            .track_availability(&paid, &request)
            .await
            .expect("live preview Soda availability");
        assert!(!paid.playable);
        assert_eq!(paid.actual_bitrate, None);
        assert_eq!(paid.extensions["preview_available"], true);
        assert_eq!(paid.extensions["preview_start_ms"], 107_904);
        assert_eq!(paid.extensions["preview_duration_ms"], 60_001);
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access and downloads authorized audio"]
    async fn live_anonymous_audio_content_decrypts_full_and_preview_media() {
        let client = SodaClient::test_client();
        for id in ["6911353635137914887", "7304719759323564095"] {
            let identity = SodaTrackIdentity::parse(id).expect("valid Soda identity");
            let content = client
                .audio_content(&identity, 200_000)
                .await
                .expect("live Soda audio content");
            assert_eq!(content.track_ref.id(), id);
            assert_eq!(content.content_type, "audio/mp4");
            assert_eq!(content.bytes.get(4..8), Some(b"ftyp".as_slice()));
            assert!(content.bytes.len() > 100_000);
            assert!(content.filename.ends_with(".m4a"));
        }
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_public_album_returns_a_complete_ordered_snapshot() {
        let page = SodaClient::test_client()
            .album_page("6696408018612914177")
            .await
            .expect("live Soda album page");
        assert_eq!(page.album.id, "6696408018612914177");
        assert_eq!(page.album.track_count, Some(38));
        assert_eq!(page.tracks.len(), 38);
        assert!(page.tracks.iter().enumerate().all(|(position, track)| {
            track.platform == Platform::Soda
                && track.extensions["album_position"]
                    == json!(u64::try_from(position).unwrap_or(u64::MAX))
                && track.album.as_ref().is_some_and(|album| {
                    album.resource_ref.as_ref().is_some_and(|reference| {
                        reference.platform() == Platform::Soda
                            && reference.id() == "6696408018612914177"
                    })
                })
        }));
    }

    #[tokio::test]
    #[ignore = "requires live Soda network access"]
    async fn live_public_playlist_traverses_sparse_raw_pages_without_losing_visible_tracks() {
        let client = SodaClient::test_client();
        let playlist_id = "7200303561195061287";
        let mut cursor = 0_u64;
        let mut visible = 0_u64;
        let mut expected = None;
        for page_number in 0..8 {
            let page = client
                .playlist_page(playlist_id, cursor, 100)
                .await
                .expect("live Soda playlist page");
            let snapshot = (page.total, page.raw_total, page.updated_at);
            assert!(expected.is_none_or(|value| value == snapshot));
            expected = Some(snapshot);
            visible = visible
                .checked_add(u64::try_from(page.tracks.len()).expect("track count"))
                .expect("visible count");
            if !page.has_more {
                assert_eq!(visible, page.total);
                assert!(page.raw_total.is_some_and(|raw| raw >= page.total));
                assert!(page_number >= 3);
                return;
            }
            cursor = page.next_cursor.expect("live continuation cursor");
        }
        panic!("live Soda playlist exceeded the expected page count");
    }
}
