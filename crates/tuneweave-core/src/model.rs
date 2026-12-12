use std::{collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Capability, Platform, ResourceRef};

pub type Extensions = BTreeMap<String, Value>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    #[default]
    Track,
    Album,
    Artist,
    Playlist,
    User,
    Mv,
    Lyric,
    RadioStation,
    Podcast,
    Video,
    Mixed,
    Voice,
    Ringtone,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchVariant {
    #[default]
    Default,
    Legacy,
    Cloud,
    Modern,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoSearchOrder {
    #[default]
    Relevance,
    MostPlayed,
    Newest,
    MostDanmaku,
    MostFavorited,
    MostCommented,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoSearchDuration {
    #[default]
    Any,
    UnderTenMinutes,
    TenToThirtyMinutes,
    ThirtyToSixtyMinutes,
    OverSixtyMinutes,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoSearchFilters {
    #[serde(default)]
    pub order: VideoSearchOrder,
    #[serde(default)]
    pub duration: VideoSearchDuration,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    #[default]
    Auto,
    Low,
    Standard,
    Higher,
    High,
    Lossless,
    Hires,
    /// Kuwo's DTS:X audio tier; not a generic surround or spatial quality.
    Dtsx,
    Surround,
    Spatial,
    Dolby,
    Master,
    Vivid,
    /// An independently offered vinyl edition, not a generic lossless tier.
    Vinyl,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    pub query: String,
    pub kind: SearchKind,
    #[serde(default)]
    pub variant: SearchVariant,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_id: Option<String>,
    #[serde(default)]
    pub highlight: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selectors: Vec<SearchSelector>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_filters: Option<VideoSearchFilters>,
}

impl SearchQuery {
    pub fn tracks(query: impl Into<String>, limit: u32, offset: u32) -> Self {
        Self {
            query: query.into(),
            kind: SearchKind::Track,
            variant: SearchVariant::Default,
            limit,
            offset,
            account: None,
            search_id: None,
            highlight: false,
            selectors: Vec::new(),
            video_filters: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SearchSelector {
    pub id: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub selector_type: i64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SearchDefaultKeywordRequest {
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchDefaultKeyword {
    pub keyword: String,
    pub display_text: String,
    pub kind: Option<SearchKind>,
    pub image_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchTrendingDetail {
    Brief,
    #[default]
    Full,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SearchTrendingRequest {
    pub detail: SearchTrendingDetail,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchTrendingEntry {
    pub rank: u32,
    pub keyword: String,
    pub description: Option<String>,
    pub score: Option<u64>,
    pub icon_type: Option<i64>,
    pub icon_url: Option<String>,
    pub target_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchTrendingList {
    pub detail: SearchTrendingDetail,
    pub entries: Vec<SearchTrendingEntry>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchSuggestionClient {
    #[default]
    Web,
    Mobile,
    Pc,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SearchSuggestionRequest {
    pub query: String,
    pub client: SearchSuggestionClient,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchSuggestion {
    pub keyword: String,
    pub kind: Option<SearchKind>,
    pub display_text: Option<String>,
    pub icon_url: Option<String>,
    pub resource: Option<SearchItem>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchSuggestionList {
    pub query: String,
    pub client: SearchSuggestionClient,
    pub suggestions: Vec<SearchSuggestion>,
    pub recommendations: Vec<SearchSuggestion>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SearchMultiMatchRequest {
    pub query: String,
    pub kind: SearchKind,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchMultiMatchSection {
    pub section: String,
    pub kind: Option<SearchKind>,
    pub items: Vec<SearchItem>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchMultiMatch {
    pub query: String,
    pub requested_kind: SearchKind,
    pub sections: Vec<SearchMultiMatchSection>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneralSearchRequest {
    pub query: String,
    pub page: u32,
    pub limit: u32,
    pub search_id: Option<String>,
    pub page_start: Option<Extensions>,
    pub highlight: bool,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneralSearchSection {
    pub section: String,
    pub kind: SearchKind,
    pub estimated_total: u64,
    pub total: u64,
    pub items: Vec<SearchItem>,
    pub more_info: Extensions,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneralSearchRelatedTerm {
    pub display_text: String,
    pub query: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneralSearchRelated {
    pub estimated_total: u64,
    pub total: u64,
    pub terms: Vec<GeneralSearchRelatedTerm>,
    pub more_info: Extensions,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeneralSearchResult {
    pub query: String,
    pub search_id: String,
    pub page: u32,
    pub per_page: u32,
    pub next_page: Option<u32>,
    pub next_page_start: Extensions,
    pub sections: Vec<GeneralSearchSection>,
    pub direct: Vec<SearchOpaqueItem>,
    pub related: GeneralSearchRelated,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LocalTrackMatchRequest {
    pub title: String,
    pub album: String,
    pub artist: String,
    pub duration_ms: u64,
    pub md5: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalTrackMatchResult {
    pub md5: String,
    pub matches: Vec<Track>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MembershipSummary {
    pub user_ref: Option<ResourceRef>,
    pub level: Option<u32>,
    pub active: Option<bool>,
    pub annual_count: Option<i64>,
    pub expires_at: Option<String>,
    pub icon_url: Option<String>,
    pub extensions: Extensions,
}

/// A provider-managed anonymous session used for public requests.
///
/// The cookie is returned for compatibility with platform registration APIs, but providers own
/// its lifecycle and callers cannot inject it into subsequent unified requests.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct AnonymousSession {
    pub device_id: String,
    pub cookie: String,
    pub registered: bool,
    pub refreshed: bool,
    pub extensions: Extensions,
}

impl fmt::Debug for AnonymousSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AnonymousSession")
            .field("device_id", &self.device_id)
            .field("cookie", &"[REDACTED]")
            .field("registered", &self.registered)
            .field("refreshed", &self.refreshed)
            .field("extensions", &self.extensions)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AntiCheatTokenVersion {
    V2,
    #[default]
    V3,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct AntiCheatToken {
    pub version: AntiCheatTokenVersion,
    pub token: String,
    pub registered: bool,
    pub refreshed: bool,
    pub extensions: Extensions,
}

impl fmt::Debug for AntiCheatToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AntiCheatToken")
            .field("version", &self.version)
            .field("token", &"[REDACTED]")
            .field("registered", &self.registered)
            .field("refreshed", &self.refreshed)
            .field("extensions", &self.extensions)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsAdRequest {
    pub type_ids: Vec<String>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsAd {
    pub id: String,
    pub request_uid: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsAdCatalog {
    pub request_uid: Option<String>,
    pub ads: Vec<ListeningRightsAd>,
    pub message: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ListeningRightsTimestamp {
    Milliseconds(u64),
    Reference(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsGainRequest {
    pub request_uid: Option<String>,
    pub creative_type: i64,
    pub exposure_time: Option<ListeningRightsTimestamp>,
    pub click_time: Option<ListeningRightsTimestamp>,
    pub rights_gain_method: i64,
    pub rights_gain_duration: Option<i64>,
    pub extra_rights_gain_method: Option<i64>,
    pub extra_rights_gain_duration: Option<i64>,
    pub next_rights_gain_duration: Option<i64>,
    pub source: Option<String>,
    pub rights_ext_json: Option<String>,
    pub app_info: Option<Value>,
    pub installed: Option<i64>,
    pub type_ids: Vec<String>,
    pub account: Option<String>,
}

impl Default for ListeningRightsGainRequest {
    fn default() -> Self {
        Self {
            request_uid: None,
            creative_type: 2,
            exposure_time: None,
            click_time: None,
            rights_gain_method: 2,
            rights_gain_duration: None,
            extra_rights_gain_method: None,
            extra_rights_gain_duration: None,
            next_rights_gain_duration: None,
            source: None,
            rights_ext_json: None,
            app_info: None,
            installed: None,
            type_ids: vec!["400002_0".to_owned()],
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsGainResult {
    pub request_uid: Option<String>,
    pub granted: Option<bool>,
    pub platform_code: Option<i64>,
    pub message: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsStatusRequest {
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsAction {
    pub title: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsOffer {
    pub amount: Option<i64>,
    pub unit: Option<String>,
    pub top_left_title: Option<String>,
    pub top_right_description: Option<String>,
    pub action: Option<ListeningRightsAction>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsMembershipPreview {
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub content: Option<String>,
    pub expiry_description: Option<String>,
    pub vip_icon_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ListeningRightsMembershipContent {
    Profile(ListeningRightsMembershipPreview),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsRewardEntry {
    pub title: Option<String>,
    pub amount: Option<i64>,
    pub action: Option<ListeningRightsAction>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListeningRightsStatus {
    pub status: String,
    pub remaining_ms: u64,
    pub ends_at_ms: Option<u64>,
    pub covers_today: bool,
    pub upper_limit_reached: bool,
    pub card_type: Option<i64>,
    pub title: Option<String>,
    pub action: Option<ListeningRightsAction>,
    pub rule: Option<ListeningRightsAction>,
    pub offer: Option<ListeningRightsOffer>,
    pub membership: Option<ListeningRightsMembershipContent>,
    pub reward: Option<ListeningRightsRewardEntry>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum SearchItem {
    Track(Track),
    Album(Album),
    DigitalAlbum(DigitalAlbum),
    Artist(Artist),
    Playlist(Playlist),
    User(User),
    Video(Video),
    RadioStation(RadioStation),
    Podcast(Podcast),
    PodcastEpisode(Box<PodcastEpisode>),
    Opaque(SearchOpaqueItem),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchOpaqueItem {
    pub platform: Platform,
    pub kind: String,
    pub id: Option<String>,
    pub title: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AudioRecognitionRequest {
    pub fingerprint: String,
    pub duration_seconds: u32,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioRecognitionMatch {
    pub track: Track,
    pub start_time_ms: Option<u64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioRecognition {
    pub matches: Vec<AudioRecognitionMatch>,
    pub query_id: Option<String>,
    pub no_match_reason: Option<i64>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BannerClient {
    #[default]
    Pc,
    Android,
    Iphone,
    Ipad,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BannerCatalog {
    #[default]
    Music,
    Podcast,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BannerListRequest {
    pub catalog: BannerCatalog,
    pub client: BannerClient,
    pub account: Option<String>,
}

impl BannerListRequest {
    #[must_use]
    pub fn new(client: BannerClient) -> Self {
        Self {
            catalog: BannerCatalog::Music,
            client,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BannerTargetKind {
    Track,
    Album,
    Artist,
    Playlist,
    Video,
    PodcastEpisode,
    Web,
    #[default]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Banner {
    pub id: Option<String>,
    pub title: Option<String>,
    pub image_url: String,
    pub target_ref: Option<ResourceRef>,
    pub target_kind: BannerTargetKind,
    pub url: Option<String>,
    pub exclusive: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Eq, PartialEq)]
pub struct ImageUploadRequest {
    pub filename: String,
    pub content_type: String,
    pub data: Vec<u8>,
    pub image_size: Option<u32>,
    pub crop_x: Option<u32>,
    pub crop_y: Option<u32>,
    pub account: Option<String>,
}

impl fmt::Debug for ImageUploadRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ImageUploadRequest")
            .field("filename", &self.filename)
            .field("content_type", &self.content_type)
            .field("data_len", &self.data.len())
            .field("image_size", &self.image_size)
            .field("crop_x", &self.crop_x)
            .field("crop_y", &self.crop_y)
            .field("account", &self.account)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageUploadResult {
    pub url: Option<String>,
    pub image_id: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Eq, PartialEq)]
pub struct CloudUploadRequest {
    pub filename: String,
    pub content_type: String,
    pub data: Vec<u8>,
    pub bitrate: u64,
    pub song_name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub account: Option<String>,
}

impl CloudUploadRequest {
    pub const DEFAULT_BITRATE: u64 = 999_000;
}

impl fmt::Debug for CloudUploadRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CloudUploadRequest")
            .field("filename", &self.filename)
            .field("content_type", &self.content_type)
            .field("data_len", &self.data.len())
            .field("bitrate", &self.bitrate)
            .field("song_name", &self.song_name)
            .field("artist", &self.artist)
            .field("album", &self.album)
            .field("account", &self.account)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudUploadTicketRequest {
    pub md5: String,
    pub file_size: u64,
    pub filename: String,
    pub bitrate: u64,
    pub content_type: Option<String>,
    pub account: Option<String>,
}

impl CloudUploadTicketRequest {
    #[must_use]
    pub fn new(md5: impl Into<String>, file_size: u64, filename: impl Into<String>) -> Self {
        Self {
            md5: md5.into(),
            file_size,
            filename: filename.into(),
            bitrate: CloudUploadRequest::DEFAULT_BITRATE,
            content_type: None,
            account: None,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudUploadTicket {
    pub upload_required: bool,
    pub provisional_track_id: Option<String>,
    pub resource_id: String,
    pub upload_method: String,
    pub upload_url: String,
    pub upload_headers: BTreeMap<String, String>,
    pub extensions: Extensions,
}

impl fmt::Debug for CloudUploadTicket {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CloudUploadTicket")
            .field("upload_required", &self.upload_required)
            .field("provisional_track_id", &self.provisional_track_id)
            .field("resource_id", &self.resource_id)
            .field("upload_method", &self.upload_method)
            .field("upload_url", &self.upload_url)
            .field(
                "upload_header_names",
                &self.upload_headers.keys().collect::<Vec<_>>(),
            )
            .field("extensions", &self.extensions)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudUploadCompleteRequest {
    pub provisional_track_id: String,
    pub resource_id: String,
    pub md5: String,
    pub filename: String,
    pub song_name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub bitrate: u64,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudUploadResult {
    pub track_ref: Option<ResourceRef>,
    pub upload_required: Option<bool>,
    pub uploaded: Option<bool>,
    pub published: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudImportRequest {
    pub md5: String,
    pub source_track_id: Option<String>,
    pub bitrate: u64,
    pub file_size: u64,
    pub file_type: String,
    pub song_name: String,
    pub artist: String,
    pub album: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudImportResult {
    pub track_ref: Option<ResourceRef>,
    pub imported: bool,
    pub already_present: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudLyricsRequest {
    pub user_id: String,
    pub track_id: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudMatchRequest {
    pub user_id: String,
    pub cloud_track_id: String,
    pub target_track_id: Option<String>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudMatchResult {
    pub cloud_track_ref: ResourceRef,
    pub target_track_ref: Option<ResourceRef>,
    pub matched: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudTrack {
    #[serde(rename = "ref")]
    pub cloud_track_ref: ResourceRef,
    pub track: Track,
    pub filename: Option<String>,
    pub file_size: Option<u64>,
    pub file_type: Option<String>,
    pub bitrate: Option<u64>,
    pub md5: Option<String>,
    pub added_at: Option<String>,
    pub matched_track_ref: Option<ResourceRef>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudTrackDetailRequest {
    pub track_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

impl CloudTrackDetailRequest {
    #[must_use]
    pub fn new(track_refs: Vec<ResourceRef>) -> Self {
        Self {
            track_refs,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CloudTrackDeleteRequest {
    pub track_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

impl CloudTrackDeleteRequest {
    #[must_use]
    pub fn new(track_refs: Vec<ResourceRef>) -> Self {
        Self {
            track_refs,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudTrackDeleteResult {
    pub track_refs: Vec<ResourceRef>,
    pub deleted: bool,
    pub extensions: Extensions,
}

/// A provider-specific API request exposed below a platform extension route.
///
/// `protocol` is intentionally opaque to the core crate. Each provider owns
/// the accepted values and must constrain the upstream destination itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlatformApiRequest {
    pub uri: String,
    pub data: Value,
    pub protocol: Option<String>,
    pub account: Option<String>,
}

/// Read-only QQ sound-power sections; native response fields remain provider-owned.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "section", rename_all = "snake_case", deny_unknown_fields)]
pub enum SoundPowerQuery {
    Detail,
    HugevipRule,
    FriendRank {
        offset: u32,
        limit: u32,
        last_uin: String,
        rankno: u64,
    },
    MedalEntry {
        encrypted_uin: String,
    },
    Tasks {
        activity_id: String,
        module_ids: Vec<String>,
    },
}

impl PlatformApiRequest {
    #[must_use]
    pub fn new(uri: impl Into<String>, data: Value) -> Self {
        Self {
            uri: uri.into(),
            data,
            protocol: None,
            account: None,
        }
    }
}

/// A provider-specific collection of API calls executed as one upstream batch.
///
/// Request keys and values remain provider-owned. Providers must validate every
/// target and keep transport credentials outside this payload.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlatformBatchRequest {
    pub requests: BTreeMap<String, Value>,
    pub protocol: Option<String>,
    pub encrypted_response: bool,
    pub account: Option<String>,
}

impl PlatformBatchRequest {
    #[must_use]
    pub fn new(requests: BTreeMap<String, Value>) -> Self {
        Self {
            requests,
            protocol: None,
            encrypted_response: false,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioCatalogOption {
    pub id: String,
    pub name: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioTaxonomy {
    pub categories: Vec<RadioCatalogOption>,
    pub regions: Vec<RadioCatalogOption>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RadioTaxonomyRequest {
    pub account: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RadioStyleCatalogRequest {
    pub sources: Vec<u32>,
    pub account: Option<String>,
}

impl Default for RadioStyleCatalogRequest {
    fn default() -> Self {
        Self {
            sources: vec![0],
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioStyle {
    pub id: String,
    pub name: String,
    pub localized_name: Option<String>,
    pub description: String,
    pub channels: Vec<RadioStation>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioStyleSource {
    pub id: u32,
    pub styles: Vec<RadioStyle>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioStyleCatalog {
    pub sources: Vec<RadioStyleSource>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RadioPlaybackQueueRequest {
    pub limit: u32,
    pub account: Option<String>,
}

impl RadioPlaybackQueueRequest {
    #[must_use]
    pub const fn new(limit: u32) -> Self {
        Self {
            limit,
            account: None,
        }
    }
}

impl Default for RadioPlaybackQueueRequest {
    fn default() -> Self {
        Self::new(5)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioPlaybackItem {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub station_ref: ResourceRef,
    pub title: String,
    pub artist: Option<String>,
    pub cover_url: Option<String>,
    pub blur_cover_url: Option<String>,
    pub stream_url: Option<String>,
    pub duration_ms: Option<u64>,
    pub waveform: Vec<f64>,
    pub extensions: Extensions,
}

impl RadioPlaybackItem {
    #[must_use]
    pub fn new(
        resource_ref: ResourceRef,
        station_ref: ResourceRef,
        title: impl Into<String>,
    ) -> Self {
        Self {
            platform: resource_ref.platform(),
            id: resource_ref.id().to_owned(),
            resource_ref,
            station_ref,
            title: title.into(),
            artist: None,
            cover_url: None,
            blur_cover_url: None,
            stream_url: None,
            duration_ms: None,
            waveform: Vec::new(),
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioPlaybackQueue {
    pub station_ref: ResourceRef,
    pub items: Vec<RadioPlaybackItem>,
    pub total: Option<u64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct StyledRadioStationLibraryRequest {
    pub sources: Vec<u32>,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl StyledRadioStationLibraryRequest {
    #[must_use]
    pub fn new(sources: Vec<u32>, limit: u32) -> Self {
        Self {
            sources,
            limit,
            offset: 0,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioStation {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub category: Option<String>,
    pub region: Option<String>,
    pub stream_url: Option<String>,
    pub current_program: Option<String>,
    pub subscribed: Option<bool>,
    pub extensions: Extensions,
}

impl RadioStation {
    #[must_use]
    pub fn new(resource_ref: ResourceRef, name: impl Into<String>) -> Self {
        Self {
            platform: resource_ref.platform(),
            id: resource_ref.id().to_owned(),
            resource_ref,
            name: name.into(),
            description: String::new(),
            cover_url: None,
            category: None,
            region: None,
            stream_url: None,
            current_program: None,
            subscribed: None,
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RadioStationCursor {
    pub id: String,
    pub score: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RadioStationListRequest {
    pub limit: u32,
    pub offset: u32,
    pub category_id: Option<String>,
    pub region_id: Option<String>,
    pub cursor: Option<RadioStationCursor>,
    pub account: Option<String>,
}

impl RadioStationListRequest {
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            offset: 0,
            category_id: None,
            region_id: None,
            cursor: None,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastCategory {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastTaxonomy {
    pub categories: Vec<PodcastCategory>,
    pub extensions: Extensions,
}

/// Hierarchical navigation from the platform's current podcast catalog.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastCategoryTree {
    pub categories: Vec<PodcastCategoryBranch>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastCategoryBranch {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub cover_url: Option<String>,
    pub children: Vec<PodcastSubcategory>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastSubcategory {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CollectedPodcastFeedRequest {
    pub account: Option<String>,
    pub cursor: Option<String>,
    pub limit: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollectedPodcastFeedPage {
    pub items: Vec<CollectedPodcastFeedItem>,
    /// Native time cursor for the next page, only present when `has_more` is true.
    pub next_cursor: Option<String>,
    pub has_more: bool,
    pub total: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollectedPodcastFeedItem {
    /// Activity identifier, distinct from a station or episode ID.
    pub feed_id: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastTaxonomyKind {
    #[default]
    All,
    NonHot,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastTaxonomyRequest {
    pub kind: PodcastTaxonomyKind,
    pub account: Option<String>,
}

impl PodcastTaxonomyRequest {
    #[must_use]
    pub const fn new(kind: PodcastTaxonomyKind) -> Self {
        Self {
            kind,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastCategoryRecommendation {
    pub category: PodcastCategory,
    pub podcasts: Vec<Podcast>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastCategoryRecommendations {
    pub sections: Vec<PodcastCategoryRecommendation>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastCatalog {
    #[default]
    Featured,
    Hot,
    CategoryFeatured,
    CategoryHot,
    CategoryNewest,
    Personalized,
    TodayPreferred,
    Paid,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastListRequest {
    pub catalog: PodcastCatalog,
    pub category_id: Option<String>,
    pub limit: u32,
    pub offset: u32,
    pub page: Option<u32>,
    pub account: Option<String>,
}

impl PodcastListRequest {
    #[must_use]
    pub const fn new(catalog: PodcastCatalog, limit: u32, offset: u32) -> Self {
        Self {
            catalog,
            category_id: None,
            limit,
            offset,
            page: None,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastChartKind {
    #[default]
    New,
    Hot,
    Paid,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastChartRequest {
    pub kind: PodcastChartKind,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PodcastChartRequest {
    #[must_use]
    pub const fn new(kind: PodcastChartKind, limit: u32, offset: u32) -> Self {
        Self {
            kind,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastChartEntry {
    pub rank: u32,
    pub previous_rank: Option<i64>,
    pub score: Option<u64>,
    pub podcast: Podcast,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastCreatorChartKind {
    #[default]
    Newcomer,
    Popular,
    Trending24Hours,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastCreatorChartRequest {
    pub kind: PodcastCreatorChartKind,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PodcastCreatorChartRequest {
    #[must_use]
    pub const fn new(kind: PodcastCreatorChartKind, limit: u32, offset: u32) -> Self {
        Self {
            kind,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastCreatorChartEntry {
    pub rank: u32,
    pub previous_rank: Option<i64>,
    pub score: Option<u64>,
    pub follower_count: Option<u64>,
    pub creator: User,
    pub extensions: Extensions,
}

/// An on-demand spoken-audio show. This is intentionally separate from a live radio station.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Podcast {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub creator: Option<CreatorSummary>,
    pub category: Option<String>,
    pub secondary_category: Option<String>,
    pub episode_count: Option<u64>,
    pub subscriber_count: Option<u64>,
    pub play_count: Option<u64>,
    pub subscribed: Option<bool>,
    pub paid: Option<bool>,
    pub purchased: Option<bool>,
    pub price: Option<Money>,
    pub created_at: Option<String>,
    pub extensions: Extensions,
}

impl Podcast {
    #[must_use]
    pub fn new(resource_ref: ResourceRef, name: impl Into<String>) -> Self {
        Self {
            platform: resource_ref.platform(),
            id: resource_ref.id().to_owned(),
            resource_ref,
            name: name.into(),
            description: String::new(),
            cover_url: None,
            creator: None,
            category: None,
            secondary_category: None,
            episode_count: None,
            subscriber_count: None,
            play_count: None,
            subscribed: None,
            paid: None,
            purchased: None,
            price: None,
            created_at: None,
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisode {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub podcast_ref: Option<ResourceRef>,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub creator: Option<CreatorSummary>,
    pub audio: Option<Track>,
    pub duration_ms: Option<u64>,
    pub published_at: Option<String>,
    pub serial_number: Option<u64>,
    pub listener_count: Option<u64>,
    pub liked_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub share_count: Option<u64>,
    pub subscribed: Option<bool>,
    pub has_lyrics: Option<bool>,
    pub paid: Option<bool>,
    pub purchased: Option<bool>,
    pub extensions: Extensions,
}

impl PodcastEpisode {
    #[must_use]
    pub fn new(resource_ref: ResourceRef, name: impl Into<String>) -> Self {
        Self {
            platform: resource_ref.platform(),
            id: resource_ref.id().to_owned(),
            resource_ref,
            podcast_ref: None,
            name: name.into(),
            description: String::new(),
            cover_url: None,
            creator: None,
            audio: None,
            duration_ms: None,
            published_at: None,
            serial_number: None,
            listener_count: None,
            liked_count: None,
            comment_count: None,
            share_count: None,
            subscribed: None,
            has_lyrics: None,
            paid: None,
            purchased: None,
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeListRequest {
    pub limit: u32,
    pub offset: u32,
    pub ascending: bool,
    pub account: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeOrderRequest {
    pub episode_ref: ResourceRef,
    pub position: u32,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeOrderResult {
    pub podcast_ref: ResourceRef,
    pub episode_ref: ResourceRef,
    pub position: u32,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeDeleteRequest {
    pub episode_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

impl PodcastEpisodeDeleteRequest {
    #[must_use]
    pub fn new(episode_refs: Vec<ResourceRef>) -> Self {
        Self {
            episode_refs,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeDeleteResult {
    pub episode_refs: Vec<ResourceRef>,
    pub deleted: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PodcastEpisodeCover {
    ImageId(String),
    Upload(ImageUploadRequest),
}

#[derive(Clone, Eq, PartialEq)]
pub struct PodcastEpisodeUploadRequest {
    pub filename: String,
    pub content_type: String,
    pub data: Vec<u8>,
    pub name: Option<String>,
    pub cover: PodcastEpisodeCover,
    pub category_id: String,
    pub second_category_id: String,
    pub description: String,
    pub privacy: bool,
    pub publish_time_ms: u64,
    pub auto_publish: bool,
    pub auto_publish_text: String,
    pub order_no: u32,
    pub composed_track_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

impl fmt::Debug for PodcastEpisodeUploadRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PodcastEpisodeUploadRequest")
            .field("filename", &self.filename)
            .field("content_type", &self.content_type)
            .field("data_len", &self.data.len())
            .field("name", &self.name)
            .field("cover", &self.cover)
            .field("category_id", &self.category_id)
            .field("second_category_id", &self.second_category_id)
            .field("description", &self.description)
            .field("privacy", &self.privacy)
            .field("publish_time_ms", &self.publish_time_ms)
            .field("auto_publish", &self.auto_publish)
            .field("auto_publish_text", &self.auto_publish_text)
            .field("order_no", &self.order_no)
            .field("composed_track_refs", &self.composed_track_refs)
            .field("account", &self.account)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeUploadResult {
    pub podcast_ref: ResourceRef,
    pub episode_refs: Vec<ResourceRef>,
    pub name: String,
    pub uploaded: bool,
    pub publish_time_ms: u64,
    pub extensions: Extensions,
}

impl PodcastEpisodeListRequest {
    #[must_use]
    pub const fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            ascending: false,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastEpisodeDisplayStatus {
    Auditing,
    OnlySelfSee,
    Online,
    SchedulePublish,
    TranscodeFailed,
    Publishing,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastEpisodeVisibility {
    Public,
    Private,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastEpisodeFeeFilter {
    #[default]
    All,
    Free,
    Paid,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeWorkbenchSearchRequest {
    pub query: Option<String>,
    pub display_status: Option<PodcastEpisodeDisplayStatus>,
    pub visibility: Option<PodcastEpisodeVisibility>,
    pub fee_type: Option<PodcastEpisodeFeeFilter>,
    pub podcast_id: Option<String>,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PodcastEpisodeWorkbenchSearchRequest {
    #[must_use]
    pub const fn new(limit: u32, offset: u32) -> Self {
        Self {
            query: None,
            display_status: None,
            visibility: None,
            fee_type: None,
            podcast_id: None,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastEpisodeChartKind {
    #[default]
    Popular,
    Trending24Hours,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeChartRequest {
    pub kind: PodcastEpisodeChartKind,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PodcastEpisodeChartRequest {
    #[must_use]
    pub const fn new(kind: PodcastEpisodeChartKind, limit: u32, offset: u32) -> Self {
        Self {
            kind,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeChartEntry {
    pub rank: u32,
    pub previous_rank: Option<i64>,
    pub score: Option<u64>,
    pub episode: PodcastEpisode,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PodcastEpisodeRecommendationSource {
    #[default]
    Personalized,
    Category,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeRecommendationRequest {
    #[serde(default)]
    pub source: PodcastEpisodeRecommendationSource,
    pub category_id: Option<String>,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PodcastEpisodeRecommendationRequest {
    #[must_use]
    pub const fn new(source: PodcastEpisodeRecommendationSource, limit: u32, offset: u32) -> Self {
        Self {
            source,
            category_id: None,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeStream {
    #[serde(rename = "ref")]
    pub episode_ref: ResourceRef,
    pub audio_ref: ResourceRef,
    pub stream: MediaStream,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodeLyrics {
    #[serde(rename = "ref")]
    pub episode_ref: ResourceRef,
    pub audio_ref: Option<ResourceRef>,
    pub lyrics: Lyrics,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaybackDevice {
    pub operating_system: Option<String>,
    pub name: Option<String>,
    pub icon_url: Option<String>,
    pub extensions: Extensions,
}

/// A provider's recent listening record, distinct from aggregate listening statistics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentTrackHistoryEntry {
    pub track: Track,
    pub played_at: Option<String>,
    pub device: Option<PlaybackDevice>,
    pub extensions: Extensions,
}

/// A provider's recent listening record, distinct from aggregate listening statistics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentAlbumHistoryEntry {
    pub album: Album,
    pub played_at: Option<String>,
    pub device: Option<PlaybackDevice>,
    pub extensions: Extensions,
}

/// A provider's recent listening record, distinct from aggregate listening statistics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentPlaylistHistoryEntry {
    pub playlist: Playlist,
    pub played_at: Option<String>,
    pub device: Option<PlaybackDevice>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PodcastEpisodePlaybackHistoryEntry {
    pub episode: PodcastEpisode,
    pub played_at: Option<String>,
    pub device: Option<PlaybackDevice>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PageMeta {
    pub limit: u32,
    pub offset: u32,
    pub total: Option<u64>,
    pub next_offset: Option<u32>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub pagination: PageMeta,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PageRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PageRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
        }
    }
}

/// The media or social resource whose comment thread is being addressed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentTargetKind {
    Track,
    Mv,
    Playlist,
    Album,
    RadioEpisode,
    Video,
    Event,
    RadioStation,
}

/// A platform-qualified comment thread target.
///
/// Event-like targets use their complete platform thread id as the resource reference id.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentTarget {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub kind: CommentTargetKind,
}

impl CommentTarget {
    #[must_use]
    pub const fn new(resource_ref: ResourceRef, kind: CommentTargetKind) -> Self {
        Self { resource_ref, kind }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentWriteRequest {
    pub target: CommentTarget,
    pub content: String,
    pub reply_to: Option<String>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentDeleteRequest {
    pub target: CommentTarget,
    pub comment_id: String,
    pub account: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentMutationAction {
    Create,
    Reply,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentMutationResult {
    pub target: CommentTarget,
    pub comment_id: Option<String>,
    pub action: CommentMutationAction,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentReportRequest {
    pub target: CommentTarget,
    pub comment_id: String,
    pub reason: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentReportResult {
    pub target: CommentTarget,
    pub comment_id: String,
    pub reason: String,
    pub submitted: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CountryCallingCodeListRequest {
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CountryCallingCode {
    pub calling_code: String,
    pub region_code: String,
    pub name: String,
    pub english_name: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CountryCallingCodeGroup {
    pub label: String,
    pub entries: Vec<CountryCallingCode>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentListView {
    #[default]
    All,
    Hot,
    Replies,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentSort {
    Recommended,
    Hot,
    Time,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentListRequest {
    pub target: CommentTarget,
    pub view: CommentListView,
    pub sort: Option<CommentSort>,
    pub limit: u32,
    pub offset: u32,
    pub page: Option<u32>,
    pub cursor: Option<String>,
    pub before_time_ms: Option<u64>,
    pub parent_comment_id: Option<String>,
    pub include_replies: bool,
    pub account: Option<String>,
}

impl CommentListRequest {
    #[must_use]
    pub const fn new(target: CommentTarget, limit: u32) -> Self {
        Self {
            target,
            view: CommentListView::All,
            sort: None,
            limit,
            offset: 0,
            page: None,
            cursor: None,
            before_time_ms: None,
            parent_comment_id: None,
            include_replies: true,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentReplyReference {
    pub comment_id: Option<String>,
    pub content: String,
    pub author: Option<User>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    pub platform: Platform,
    pub id: String,
    pub content: String,
    pub author: Option<User>,
    pub created_at_ms: Option<u64>,
    pub created_at_text: Option<String>,
    pub liked: Option<bool>,
    pub like_count: Option<u64>,
    pub parent_comment_id: Option<String>,
    pub reply_count: Option<u64>,
    pub replied_to: Vec<CommentReplyReference>,
    pub ip_location: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentPage {
    pub target: CommentTarget,
    pub comments: Vec<Comment>,
    pub hot_comments: Vec<Comment>,
    pub top_comments: Vec<Comment>,
    pub current_comment: Option<Comment>,
    pub pagination: PageMeta,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentReactionKind {
    Like,
    Hug,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentReactionListRequest {
    pub target: CommentTarget,
    pub comment_id: String,
    pub target_user_ref: ResourceRef,
    pub kind: CommentReactionKind,
    pub limit: u32,
    pub page: u32,
    pub cursor: Option<String>,
    pub id_cursor: Option<String>,
    pub account: Option<String>,
}

impl CommentReactionListRequest {
    #[must_use]
    pub const fn new(
        target: CommentTarget,
        comment_id: String,
        target_user_ref: ResourceRef,
        kind: CommentReactionKind,
        limit: u32,
    ) -> Self {
        Self {
            target,
            comment_id,
            target_user_ref,
            kind,
            limit,
            page: 1,
            cursor: None,
            id_cursor: None,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentReaction {
    pub kind: CommentReactionKind,
    pub user: User,
    pub content: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentReactionPage {
    pub target: CommentTarget,
    pub comment_id: String,
    pub target_user_ref: ResourceRef,
    pub kind: CommentReactionKind,
    pub reactions: Vec<CommentReaction>,
    pub current_comment: Option<Comment>,
    pub pagination: PageMeta,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentReactionMutationRequest {
    pub target: CommentTarget,
    pub comment_id: String,
    pub kind: CommentReactionKind,
    pub active: bool,
    pub target_user_ref: Option<ResourceRef>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentReactionMutationResult {
    pub target: CommentTarget,
    pub comment_id: String,
    pub kind: CommentReactionKind,
    pub active: bool,
    pub target_user_ref: Option<ResourceRef>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommentThreadStatsRequest {
    pub kind: CommentTargetKind,
    pub resource_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentThreadStats {
    pub target: CommentTarget,
    pub requested_ref: Option<ResourceRef>,
    pub liked: Option<bool>,
    pub like_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub comment_count_text: Option<String>,
    pub share_count: Option<u64>,
    pub comment_upgraded: Option<bool>,
    pub musician_comment_count: Option<u64>,
    pub latest_liked_users: Vec<User>,
    pub comments: Vec<Comment>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommentThreadStatsBatch {
    pub kind: CommentTargetKind,
    pub requested_refs: Vec<ResourceRef>,
    pub stats: Vec<CommentThreadStats>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AlbumListRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    pub area: Option<String>,
    pub catalog: Option<String>,
}

impl AlbumListRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
            area: None,
            catalog: None,
        }
    }
}

/// A platform's curated public playlist listing, separate from account recommendations.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistCatalogKind {
    Latest,
    Hot,
    Tag,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaylistCatalogRequest {
    pub catalog: PlaylistCatalogKind,
    pub tag_id: Option<String>,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PlaylistCatalogRequest {
    #[must_use]
    pub fn new(catalog: PlaylistCatalogKind, limit: u32, offset: u32) -> Self {
        Self {
            catalog,
            tag_id: None,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaylistCatalogTaxonomyRequest {
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistCatalogTag {
    pub id: String,
    pub name: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistCatalogTagGroup {
    pub id: String,
    pub name: String,
    pub tags: Vec<PlaylistCatalogTag>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistCatalogTaxonomy {
    pub platform: Platform,
    pub groups: Vec<PlaylistCatalogTagGroup>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DigitalAlbumListRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    pub area: Option<String>,
    pub kind: Option<String>,
    pub catalog: Option<String>,
}

impl DigitalAlbumListRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
            area: None,
            kind: None,
            catalog: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DigitalAlbumChartPeriod {
    #[default]
    Daily,
    Week,
    Year,
    Total,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DigitalAlbumChartKind {
    #[default]
    Album,
    Single,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DigitalAlbumChartRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    pub period: DigitalAlbumChartPeriod,
    pub kind: DigitalAlbumChartKind,
    pub year: Option<u16>,
}

impl DigitalAlbumChartRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
            period: DigitalAlbumChartPeriod::Daily,
            kind: DigitalAlbumChartKind::Album,
            year: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackHistoryPeriod {
    #[default]
    AllTime,
    Week,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaybackHistoryRequest {
    pub period: PlaybackHistoryPeriod,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl PlaybackHistoryRequest {
    #[must_use]
    pub fn new(period: PlaybackHistoryPeriod, limit: u32, offset: u32) -> Self {
        Self {
            period,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MiguSongIdentifiers {
    pub song_id: String,
    pub content_id: String,
    pub copyright_id: String,
    pub track_ref: ResourceRef,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationStyleTag {
    pub id: u64,
    pub name: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationStyleCategory {
    pub id: u64,
    pub name: String,
    pub tags: Vec<RecommendationStyleTag>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationStyleSelection {
    pub category_id: u64,
    pub tag_ids: Vec<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    pub refresh: bool,
    #[serde(default)]
    pub source: RecommendationSource,
    pub area_id: Option<u64>,
}

impl RecommendationRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
            refresh: false,
            source: RecommendationSource::Daily,
            area_id: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationSource {
    #[default]
    Daily,
    Personalized,
    NewReleases,
    Radar,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationFeedDirection {
    #[default]
    Initial,
    Forward,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeedRequest {
    pub page: u32,
    pub direction: RecommendationFeedDirection,
    pub loaded_count: u32,
    pub seen_ids: Vec<String>,
    pub account: Option<String>,
}

impl Default for RecommendationFeedRequest {
    fn default() -> Self {
        Self {
            page: 1,
            direction: RecommendationFeedDirection::Initial,
            loaded_count: 0,
            seen_ids: Vec::new(),
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeedCursor {
    pub page: u32,
    pub direction: RecommendationFeedDirection,
    pub loaded_count: u32,
    pub seen_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeedAction {
    pub id: Option<String>,
    pub title: Option<String>,
    pub scheme: Option<String>,
    pub jump_type: Option<i64>,
    pub button_type: Option<i64>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecommendationFeedCardKind {
    Track,
    Album,
    Playlist,
    Chart,
    Feature,
    #[default]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeedCard {
    pub id: Option<String>,
    pub kind: RecommendationFeedCardKind,
    #[serde(rename = "ref")]
    pub resource_ref: Option<ResourceRef>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub cover_url: Option<String>,
    pub count: Option<u64>,
    pub type_code: i64,
    pub subtype: i64,
    pub style: i64,
    pub action: Option<RecommendationFeedAction>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeedNiche {
    pub id: u64,
    pub title_template: String,
    pub title: String,
    pub style: i64,
    pub sub_style: i64,
    pub action: Option<RecommendationFeedAction>,
    pub cards: Vec<RecommendationFeedCard>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeedShelf {
    pub id: u64,
    pub title_template: String,
    pub title: String,
    pub style: i64,
    pub expires_in_seconds: Option<u64>,
    pub action: Option<RecommendationFeedAction>,
    pub niches: Vec<RecommendationFeedNiche>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecommendationFeed {
    pub page: u32,
    pub direction: RecommendationFeedDirection,
    pub loaded_count: u32,
    pub prompt: String,
    pub message: String,
    pub batch_count: i64,
    pub load_mark: i64,
    pub shelves: Vec<RecommendationFeedShelf>,
    pub next: Option<RecommendationFeedCursor>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoRecommendationKind {
    #[default]
    Mv,
    Exclusive,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoRecommendationView {
    #[default]
    Featured,
    Catalog,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoRecommendationRequest {
    pub kind: VideoRecommendationKind,
    pub view: VideoRecommendationView,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl Default for VideoRecommendationRequest {
    fn default() -> Self {
        Self {
            kind: VideoRecommendationKind::Mv,
            view: VideoRecommendationView::Featured,
            limit: 30,
            offset: 0,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonalFmVariant {
    #[default]
    Classic,
    Mode,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PersonalFmRequest {
    pub variant: PersonalFmVariant,
    pub mode: Option<String>,
    pub sub_mode: Option<String>,
    pub limit: u32,
    pub account: Option<String>,
}

impl Default for PersonalFmRequest {
    fn default() -> Self {
        Self {
            variant: PersonalFmVariant::Classic,
            mode: None,
            sub_mode: None,
            limit: 3,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FavoriteIntelligenceRequest {
    pub seed_track_ref: ResourceRef,
    pub start_track_ref: Option<ResourceRef>,
    pub count: u32,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FavoriteIntelligenceItem {
    pub track: Track,
    pub recommended: Option<bool>,
    pub algorithm: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FavoriteIntelligenceQueue {
    pub playlist: Playlist,
    pub seed_track_ref: ResourceRef,
    pub start_track_ref: ResourceRef,
    pub items: Vec<FavoriteIntelligenceItem>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationDislikeRequest {
    pub track_ref: ResourceRef,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecommendationDislikeResult {
    pub track_ref: ResourceRef,
    pub applied: bool,
    pub extensions: Extensions,
}

/// Account-visible dates for archived daily track recommendations.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationHistoryDates {
    pub dates: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationHistoryRequest {
    pub date: String,
    pub account: Option<String>,
    pub limit: u32,
    pub offset: u32,
}

impl RecommendationHistoryRequest {
    pub fn validate(&self) -> crate::Result<()> {
        Self::validate_date(&self.date)?;
        if !(1..=100).contains(&self.limit) || self.offset.checked_add(self.limit).is_none() {
            return Err(crate::TuneWeaveError::invalid_request(
                "Historical recommendations require limit 1 to 100 and a valid offset",
            ));
        }
        Ok(())
    }

    pub fn validate_date(date: &str) -> crate::Result<()> {
        let bytes = date.as_bytes();
        let valid_shape = bytes.len() == 10
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes
                .iter()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
        if valid_shape {
            let year: u32 = date[..4].parse().unwrap_or(0);
            let month: u32 = date[5..7].parse().unwrap_or(0);
            let day: u32 = date[8..].parse().unwrap_or(0);
            let days = match month {
                4 | 6 | 9 | 11 => 30,
                2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
                2 => 28,
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                _ => 0,
            };
            if year > 0 && day > 0 && day <= days {
                return Ok(());
            }
        }
        Err(crate::TuneWeaveError::invalid_request(
            "date must be a valid YYYY-MM-DD calendar date",
        ))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecommendationDislikeList {
    pub song_ids: Vec<String>,
    pub artist_ids: Vec<String>,
    pub podcast_ids: Vec<String>,
    pub checkpoint: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountDislikeKind {
    #[default]
    Track,
    Artist,
    Style,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountDislikeEntry {
    pub platform: Platform,
    pub kind: AccountDislikeKind,
    pub id: String,
    pub name: String,
    pub image_url: Option<String>,
    pub added_at: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AccountDislikeListRequest {
    pub kind: AccountDislikeKind,
    pub page: u32,
    pub cursor: Option<u64>,
    pub account: Option<String>,
}

impl Default for AccountDislikeListRequest {
    fn default() -> Self {
        Self {
            kind: AccountDislikeKind::Track,
            page: 1,
            cursor: None,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountDislikeList {
    pub platform: Platform,
    pub kind: AccountDislikeKind,
    pub items: Vec<AccountDislikeEntry>,
    pub page: u32,
    pub next_page: Option<u32>,
    pub next_cursor: Option<u64>,
    pub token: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountDislikeMutationAction {
    Add,
    Remove,
    Clear,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AccountDislikeMutationRequest {
    pub kind: AccountDislikeKind,
    pub ids: Vec<String>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountDislikeMutationResult {
    pub platform: Platform,
    pub kind: AccountDislikeKind,
    pub action: AccountDislikeMutationAction,
    pub ids: Vec<String>,
    pub applied: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistCategory {
    #[default]
    All,
    Male,
    Female,
    Group,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistArea {
    #[default]
    All,
    Chinese,
    HongKongTaiwan,
    Western,
    Japanese,
    Korean,
    JapaneseKorean,
    Other,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistGenre {
    #[default]
    All,
    Pop,
    Rap,
    ChineseStyle,
    Rock,
    Electronic,
    Folk,
    RAndB,
    Ethnic,
    LightMusic,
    Jazz,
    Classical,
    Country,
    Blues,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistCatalogRequest {
    pub account: Option<String>,
    pub category: ArtistCategory,
    pub area: ArtistArea,
    pub genre: ArtistGenre,
}

impl ArtistCatalogRequest {
    #[must_use]
    pub fn new() -> Self {
        Self {
            account: None,
            category: ArtistCategory::All,
            area: ArtistArea::All,
            genre: ArtistGenre::All,
        }
    }
}

impl Default for ArtistCatalogRequest {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistCatalogFilterOption {
    pub id: String,
    pub name: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistCatalogFilters {
    pub areas: Vec<ArtistCatalogFilterOption>,
    pub categories: Vec<ArtistCatalogFilterOption>,
    pub genres: Vec<ArtistCatalogFilterOption>,
    pub initials: Vec<ArtistCatalogFilterOption>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistCatalog {
    pub platform: Platform,
    pub area: ArtistArea,
    pub category: ArtistCategory,
    pub genre: ArtistGenre,
    pub featured_artists: Vec<Artist>,
    pub artists: Vec<Artist>,
    pub filters: ArtistCatalogFilters,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistListRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    pub category: ArtistCategory,
    pub area: ArtistArea,
    pub genre: ArtistGenre,
    pub initial: Option<String>,
}

impl ArtistListRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
            category: ArtistCategory::All,
            area: ArtistArea::All,
            genre: ArtistGenre::All,
            initial: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoKind {
    #[default]
    All,
    Mv,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistVideoListRequest {
    pub limit: u32,
    pub offset: u32,
    pub cursor: Option<String>,
    pub account: Option<String>,
    pub kind: VideoKind,
    pub order: Option<String>,
}

impl ArtistVideoListRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            cursor: None,
            account: None,
            kind: VideoKind::All,
            order: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtistTrackOrder {
    #[default]
    Hot,
    Time,
    /// Uses the provider's native catalogue order without promising a ranking.
    #[serde(rename = "platform_default")]
    PlatformDefault,
}

/// Optional native filters for artist albums, videos and homepage tabs.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistCatalogFilter {
    pub order: Option<ArtistTrackOrder>,
    pub album_type: Option<u32>,
    pub video_tag_id: Option<u64>,
    pub include_categories: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistVideoTag {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistTrackListRequest {
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
    pub order: ArtistTrackOrder,
}

impl ArtistTrackListRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            account: None,
            order: ArtistTrackOrder::Hot,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistUpdatesRequest {
    pub limit: u32,
    pub before_ms: Option<u64>,
    pub account: Option<String>,
}

impl ArtistUpdatesRequest {
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            before_ms: None,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistWorksRequest {
    pub limit: u32,
    pub before_ms: Option<u64>,
    pub source_type: u32,
    pub first_request: bool,
    pub account: Option<String>,
}

impl ArtistWorksRequest {
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            before_ms: None,
            source_type: 1,
            first_request: true,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistWorkKind {
    Track,
    Video,
    Mixed,
    #[default]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistWorkUpdate {
    pub source_type: u32,
    pub kind: ArtistWorkKind,
    pub published_at: Option<String>,
    pub artist: Option<ArtistSummary>,
    pub title: Option<String>,
    pub cover_url: Option<String>,
    pub tracks: Vec<Track>,
    pub videos: Vec<Video>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistSummary {
    #[serde(rename = "ref")]
    pub resource_ref: Option<ResourceRef>,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistBiographySection {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistDescriptionRequest {
    pub include_extra: bool,
    pub include_wiki: bool,
    pub include_group_members: bool,
    pub include_picture: bool,
    pub include_photos: bool,
    pub account: Option<String>,
}

impl Default for ArtistDescriptionRequest {
    fn default() -> Self {
        Self {
            include_extra: true,
            include_wiki: true,
            include_group_members: true,
            include_picture: true,
            include_photos: true,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artist {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub biography_sections: Vec<ArtistBiographySection>,
    pub avatar_url: Option<String>,
    pub cover_url: Option<String>,
    pub album_count: Option<u64>,
    pub track_count: Option<u64>,
    pub mv_count: Option<u64>,
    pub video_count: Option<u64>,
    pub identities: Vec<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistOverview {
    pub artist: Artist,
    pub featured_tracks: Vec<Track>,
    pub has_more_tracks: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistHomepageTabKind {
    #[default]
    Wiki,
    Album,
    Composer,
    Lyricist,
    Producer,
    Arranger,
    Musician,
    Song,
    Video,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistHomepageTabRequest {
    pub kind: ArtistHomepageTabKind,
    pub page: u32,
    pub limit: u32,
    pub account: Option<String>,
}

impl ArtistHomepageTabRequest {
    #[must_use]
    pub fn new(kind: ArtistHomepageTabKind, page: u32, limit: u32) -> Self {
        Self {
            kind,
            page,
            limit,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistHomepageTabMetadata {
    pub id: String,
    pub name: String,
    pub title: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistHomepageIntroduction {
    pub item_type: i64,
    pub titles: Vec<String>,
    pub texts: Vec<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistHomepageTab {
    pub artist_ref: ResourceRef,
    pub kind: ArtistHomepageTabKind,
    pub tab_id: String,
    pub page: u32,
    pub limit: u32,
    pub has_more: bool,
    pub next_page: Option<u32>,
    pub need_show: Option<bool>,
    pub order: i64,
    pub tabs: Vec<ArtistHomepageTabMetadata>,
    pub introduction: Vec<ArtistHomepageIntroduction>,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub videos: Vec<Video>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SimilarArtistRequest {
    pub limit: u32,
    pub account: Option<String>,
}

impl SimilarArtistRequest {
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimilarArtistList {
    pub artist_ref: ResourceRef,
    pub requested_limit: u32,
    pub artists: Vec<Artist>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimilarTrackSectionKind {
    Direct,
    Audience,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SimilarTrackRequest {
    pub limit_per_section: u32,
    pub account: Option<String>,
}

impl SimilarTrackRequest {
    #[must_use]
    pub fn new(limit_per_section: u32) -> Self {
        Self {
            limit_per_section,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimilarTrackSection {
    pub kind: SimilarTrackSectionKind,
    pub title_template: Option<String>,
    pub title_content: Option<String>,
    pub tracks: Vec<Track>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimilarTrackList {
    pub track_ref: ResourceRef,
    pub requested_limit_per_section: u32,
    pub sections: Vec<SimilarTrackSection>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackLabel {
    pub id: String,
    pub text: Option<String>,
    pub icon_url: Option<String>,
    pub action_url: Option<String>,
    pub platform_type: Option<String>,
    pub platform_category: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackLabelList {
    pub track_ref: ResourceRef,
    pub labels: Vec<TrackLabel>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelatedPlaylistSectionKind {
    Direct,
    Audience,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelatedPlaylistRequest {
    pub previous_ids: Vec<String>,
    pub account: Option<String>,
}

impl RelatedPlaylistRequest {
    #[must_use]
    pub fn new() -> Self {
        Self {
            previous_ids: Vec::new(),
            account: None,
        }
    }
}

impl Default for RelatedPlaylistRequest {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RelatedPlaylistSection {
    pub kind: RelatedPlaylistSectionKind,
    pub title_template: Option<String>,
    pub title_content: Option<String>,
    pub playlists: Vec<Playlist>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RelatedPlaylistList {
    pub track_ref: ResourceRef,
    pub sections: Vec<RelatedPlaylistSection>,
    pub next_ids: Option<Vec<String>>,
    pub has_more: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelatedVideoRequest {
    pub previous_id: Option<String>,
    pub account: Option<String>,
}

impl RelatedVideoRequest {
    #[must_use]
    pub fn new() -> Self {
        Self {
            previous_id: None,
            account: None,
        }
    }
}

impl Default for RelatedVideoRequest {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RelatedVideoList {
    pub track_ref: ResourceRef,
    pub videos: Vec<Video>,
    pub next_id: Option<String>,
    pub has_more: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackVersionList {
    pub track_ref: ResourceRef,
    pub tracks: Vec<Track>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackFavoriteCount {
    pub track_ref: ResourceRef,
    pub count: u64,
    pub display_text: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackCredit {
    pub name: String,
    pub artist_ref: Option<ResourceRef>,
    pub avatar_url: Option<String>,
    pub action_url: Option<String>,
    pub followed: Option<bool>,
    pub platform_type: i64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackCreditGroup {
    pub title: String,
    pub platform_type: i64,
    pub credits: Vec<TrackCredit>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackCredits {
    pub track_ref: ResourceRef,
    pub groups: Vec<TrackCreditGroup>,
    pub summary: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SheetMusicSource {
    #[default]
    #[serde(alias = "user_uploaded", alias = "0")]
    User,
    #[serde(alias = "engine", alias = "generated", alias = "1")]
    Ai,
    #[serde(alias = "chongchong", alias = "third_party", alias = "2")]
    External,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetMusic {
    pub sheet_ref: ResourceRef,
    pub track_ref: ResourceRef,
    pub source: SheetMusicSource,
    pub name: String,
    pub image_urls: Vec<String>,
    pub version: Option<String>,
    pub tonality: i64,
    pub alternate_tonality: i64,
    pub score_type: i64,
    pub score_type_text: Option<String>,
    pub uploader: Option<String>,
    pub view_count: u64,
    pub author: Option<String>,
    pub composer: Option<String>,
    pub lyricist: Option<String>,
    pub singer: Option<String>,
    pub performer: Option<String>,
    pub subtitle: Option<String>,
    pub detail_url: Option<String>,
    pub album_url: Option<String>,
    pub instrument_type: i64,
    pub instrument_text: Option<String>,
    pub cover_url: Option<String>,
    pub difficulty: Option<String>,
    pub file_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetMusicList {
    pub track_ref: ResourceRef,
    pub source: SheetMusicSource,
    pub sheets: Vec<SheetMusic>,
    pub totals: BTreeMap<String, u64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetMusicAvailability {
    pub track_ref: ResourceRef,
    pub available: bool,
    pub ai_generated: bool,
    pub additional_catalog: bool,
    pub tablature: bool,
    pub standard_notation: bool,
    pub external_catalog: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistContentCount {
    pub category: Option<String>,
    pub count: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistStats {
    pub artist_ref: ResourceRef,
    pub followed: Option<bool>,
    pub follower_count: Option<u64>,
    pub video_counts: Vec<ArtistContentCount>,
    pub online_concert_count: Option<u64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct User {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub signature: Option<String>,
    pub followed: Option<bool>,
    pub mutual: Option<bool>,
    pub extensions: Extensions,
}

/// A platform-neutral public user profile.
///
/// Platform-specific identity, privacy, binding, badge, and social fields remain available in
/// `extensions`; the stable fields below cover the profile data shared by music platforms.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub user: User,
    pub level: Option<u32>,
    pub listened_track_count: Option<u64>,
    pub playlist_count: Option<u64>,
    pub playlist_subscriber_count: Option<u64>,
    pub following_count: Option<u64>,
    pub follower_count: Option<u64>,
    pub event_count: Option<u64>,
    pub birthday: Option<String>,
    pub created_at: Option<String>,
    pub background_url: Option<String>,
    pub description: Option<String>,
    pub public_listening_history: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneAttribute {
    pub id: Option<String>,
    pub title: Option<String>,
    pub english_name: Option<String>,
    pub keyword: Option<String>,
    pub image_url: Option<String>,
    pub slogan: Option<String>,
    pub display_type: i64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneAge {
    pub attribute: MusicGeneAttribute,
    pub change: i64,
    pub change_label: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneTempo {
    pub attribute: MusicGeneAttribute,
    pub minimum_score: i64,
    pub maximum_score: i64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneGroove {
    pub attribute: MusicGeneAttribute,
    pub level: i64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGenePersonality {
    pub attribute: MusicGeneAttribute,
    pub actual_type: MusicGeneAttribute,
    pub guide_text: Option<String>,
    pub guide_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneListeningPeriod {
    pub month: i64,
    pub count: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneListeningReport {
    pub current_month: i64,
    pub display_type: i64,
    pub periods: Vec<MusicGeneListeningPeriod>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneStatusEntry {
    pub title: String,
    pub english_name: Option<String>,
    pub image_url: Option<String>,
    pub display_type: i64,
    pub count: u64,
    pub change: i64,
    pub period_label: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneStatus {
    pub display_type: i64,
    pub entries: Vec<MusicGeneStatusEntry>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneMainDescription {
    pub description: Option<String>,
    pub title: Option<String>,
    pub jump_title: Option<String>,
    pub logo_name: Option<String>,
    pub action_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGenePreferences {
    pub action_url: Option<String>,
    pub detail_action_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicGeneAiInterpretation {
    pub blocked: bool,
    pub block_page: i64,
    pub report_field: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserMusicGene {
    pub user: User,
    pub is_visit_account: bool,
    pub preferences: MusicGenePreferences,
    pub listening_report: MusicGeneListeningReport,
    pub ages: Vec<MusicGeneAge>,
    pub tempo: Option<MusicGeneTempo>,
    pub character_color: Option<MusicGeneAttribute>,
    pub genres: Vec<MusicGeneAttribute>,
    pub groove: Option<MusicGeneGroove>,
    pub music_tastes: Vec<MusicGeneAttribute>,
    pub personality: Option<MusicGenePersonality>,
    pub favorite_singers: Vec<MusicGeneAttribute>,
    pub slowness: Option<MusicGeneAttribute>,
    pub time_preference: Option<MusicGeneAttribute>,
    pub status: Option<MusicGeneStatus>,
    pub main_description: Option<MusicGeneMainDescription>,
    pub ai_interpretation: Option<MusicGeneAiInterpretation>,
    pub sort_order: Vec<i64>,
    pub card_order: Vec<i64>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserProfileBackend {
    Legacy,
    #[default]
    Modern,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CreatorSummary {
    #[serde(rename = "ref")]
    pub resource_ref: Option<ResourceRef>,
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Video {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub title: String,
    pub creators: Vec<CreatorSummary>,
    pub description: String,
    pub cover_url: Option<String>,
    pub duration_ms: Option<u64>,
    pub published_at: Option<String>,
    pub play_count: Option<u64>,
    pub subscribed: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicVideoCatalog {
    #[default]
    All,
    Latest,
    Exclusive,
    TimelineAll,
    TimelineRecommended,
    Group,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicVideoArea {
    #[default]
    All,
    MainlandChina,
    HongKongTaiwan,
    Western,
    Japan,
    Korea,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicVideoType {
    #[default]
    All,
    Mv,
    Official,
    Original,
    Live,
    Cover,
    Dance,
    Film,
    Variety,
    Children,
    Netease,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicVideoOrder {
    #[default]
    Rising,
    Hot,
    New,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MusicVideoListRequest {
    pub catalog: MusicVideoCatalog,
    pub limit: u32,
    pub offset: u32,
    pub area: Option<MusicVideoArea>,
    pub video_type: Option<MusicVideoType>,
    pub order: Option<MusicVideoOrder>,
    pub group_id: Option<String>,
    pub account: Option<String>,
}

impl MusicVideoListRequest {
    #[must_use]
    pub fn new(catalog: MusicVideoCatalog, limit: u32, offset: u32) -> Self {
        Self {
            catalog,
            limit,
            offset,
            area: None,
            video_type: None,
            order: None,
            group_id: None,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoTaxonomyKind {
    #[default]
    Categories,
    Groups,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoTaxonomyRequest {
    pub kind: VideoTaxonomyKind,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl VideoTaxonomyRequest {
    #[must_use]
    pub fn new(kind: VideoTaxonomyKind, limit: u32, offset: u32) -> Self {
        Self {
            kind,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoCatalogOption {
    pub id: String,
    pub name: String,
    pub url: Option<String>,
    pub selected: Option<bool>,
    pub related_video_type: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoResourceKind {
    #[default]
    Mv,
    Video,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoDetailRequest {
    pub kind: VideoResourceKind,
    pub account: Option<String>,
}

impl VideoDetailRequest {
    #[must_use]
    pub fn new(kind: VideoResourceKind) -> Self {
        Self {
            kind,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPartListRequest {
    pub kind: VideoResourceKind,
    pub limit: u32,
    pub offset: u32,
    pub account: Option<String>,
}

impl VideoPartListRequest {
    #[must_use]
    pub const fn new(kind: VideoResourceKind, limit: u32, offset: u32) -> Self {
        Self {
            kind,
            limit,
            offset,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoPart {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub video_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    /// One-based position within the parent video.
    pub page: u32,
    pub title: String,
    pub duration_ms: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoSubtitleRequest {
    pub kind: VideoResourceKind,
    pub part_id: String,
    pub account: Option<String>,
}

impl VideoSubtitleRequest {
    #[must_use]
    pub fn new(kind: VideoResourceKind, part_id: impl Into<String>) -> Self {
        Self {
            kind,
            part_id: part_id.into(),
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoSubtitle {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub video_ref: ResourceRef,
    pub part_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub language: String,
    pub label: String,
    pub format: String,
    pub locked: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoSubtitleList {
    pub video_ref: ResourceRef,
    pub part_ref: ResourceRef,
    pub platform: Platform,
    pub requires_login: bool,
    pub can_submit: Option<bool>,
    pub default_language: Option<String>,
    pub default_language_label: Option<String>,
    pub items: Vec<VideoSubtitle>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoSubtitleStyle {
    pub font_size: Option<f64>,
    pub font_color: Option<String>,
    pub background_alpha: Option<f64>,
    pub background_color: Option<String>,
    pub stroke: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoSubtitleCue {
    pub index: u32,
    pub id: Option<String>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub position: Option<u32>,
    pub music_confidence: Option<f64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoSubtitleDocument {
    pub subtitle: VideoSubtitle,
    pub source_language: Option<String>,
    pub source_type: Option<String>,
    pub source_version: Option<String>,
    pub style: VideoSubtitleStyle,
    pub cues: Vec<VideoSubtitleCue>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackRequest {
    pub kind: VideoResourceKind,
    pub part_id: String,
    pub audio_language: Option<String>,
    pub account: Option<String>,
}

impl VideoPlaybackRequest {
    #[must_use]
    pub fn new(kind: VideoResourceKind, part_id: impl Into<String>) -> Self {
        Self {
            kind,
            part_id: part_id.into(),
            audio_language: None,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoPlaybackTrackKind {
    Video,
    Audio,
    DolbyAudio,
    LosslessAudio,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackSegmentBase {
    pub initialization: String,
    pub index_range: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackTrack {
    pub kind: VideoPlaybackTrackKind,
    pub id: u32,
    pub url: String,
    pub backup_urls: Vec<String>,
    pub bandwidth: u64,
    pub mime_type: String,
    pub codecs: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<String>,
    pub sample_aspect_ratio: Option<String>,
    pub start_with_sap: Option<u32>,
    pub segment_base: Option<VideoPlaybackSegmentBase>,
    pub codec_id: Option<i64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackProgressiveSegment {
    pub order: u32,
    pub duration_ms: u64,
    pub size: u64,
    pub url: String,
    pub backup_urls: Vec<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackFormat {
    pub quality: u32,
    pub format: String,
    pub description: String,
    pub display_description: String,
    pub superscript: Option<String>,
    pub codecs: Vec<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackLanguage {
    pub language: String,
    pub title: String,
    pub subtitle_language: Option<String>,
    pub video_detected: Option<bool>,
    pub mouth_shape_changed: Option<bool>,
    pub production_type: Option<u32>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackLanguageCatalog {
    pub supported: bool,
    pub items: Vec<VideoPlaybackLanguage>,
    pub open_message: Option<String>,
    pub close_message: Option<String>,
    pub default_title: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackManifest {
    pub video_ref: ResourceRef,
    pub part_ref: ResourceRef,
    pub platform: Platform,
    pub duration_ms: u64,
    pub current_quality: u32,
    pub format: String,
    pub accepted_formats: Vec<String>,
    pub accepted_qualities: Vec<u32>,
    pub formats: Vec<VideoPlaybackFormat>,
    pub video_codec_id: Option<i64>,
    pub seek_parameter: Option<String>,
    pub seek_type: Option<String>,
    pub minimum_buffer_time: Option<f64>,
    pub video_tracks: Vec<VideoPlaybackTrack>,
    pub audio_tracks: Vec<VideoPlaybackTrack>,
    pub dolby_audio_tracks: Vec<VideoPlaybackTrack>,
    pub lossless_audio_tracks: Vec<VideoPlaybackTrack>,
    pub dolby_type: Option<u32>,
    pub lossless_display: Option<bool>,
    pub progressive_segments: Vec<VideoPlaybackProgressiveSegment>,
    pub selected_audio_language: Option<String>,
    pub selected_production_type: Option<u32>,
    pub languages: Option<VideoPlaybackLanguageCatalog>,
    pub last_play_time_ms: Option<u64>,
    pub last_play_part_ref: Option<ResourceRef>,
    pub expires_at_epoch_seconds: Option<u64>,
    pub headers: BTreeMap<String, String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoAudioStreamRequest {
    pub kind: VideoResourceKind,
    pub part_id: Option<String>,
    pub quality: Quality,
    pub codec: Option<String>,
    pub audio_language: Option<String>,
    pub account: Option<String>,
}

impl VideoAudioStreamRequest {
    #[must_use]
    pub fn new(kind: VideoResourceKind, quality: Quality) -> Self {
        Self {
            kind,
            part_id: None,
            quality,
            codec: None,
            audio_language: None,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoAudioTier {
    Normal,
    Dolby,
    Lossless,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoAudioStream {
    pub video_ref: ResourceRef,
    pub part_ref: ResourceRef,
    pub platform: Platform,
    pub available: bool,
    pub url: Option<String>,
    pub backup_urls: Vec<String>,
    pub headers: BTreeMap<String, String>,
    pub expires_at_epoch_seconds: Option<u64>,
    pub mime_type: Option<String>,
    pub codec: Option<String>,
    pub bandwidth: Option<u64>,
    pub duration_ms: Option<u64>,
    pub requested_quality: Quality,
    pub actual_quality: Option<Quality>,
    pub tier: Option<VideoAudioTier>,
    pub platform_quality_id: Option<u32>,
    pub downgraded: bool,
    pub message: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoTrackQuality {
    #[default]
    Auto,
    P144,
    P240,
    P360,
    P480,
    P720,
    P720HighFrameRate,
    P1080,
    P1080HighBitrate,
    P1080HighFrameRate,
    P4k,
    P8k,
    AiEnhanced,
    Hdr,
    DolbyVision,
    HdrVivid,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodecFamily {
    Avc,
    Hevc,
    Av1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoDynamicRange {
    Sdr,
    Hdr,
    DolbyVision,
    HdrVivid,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoTrackStreamRequest {
    pub kind: VideoResourceKind,
    pub part_id: Option<String>,
    pub quality: VideoTrackQuality,
    pub codec: Option<VideoCodecFamily>,
    pub account: Option<String>,
}

impl VideoTrackStreamRequest {
    #[must_use]
    pub fn new(kind: VideoResourceKind, quality: VideoTrackQuality) -> Self {
        Self {
            kind,
            part_id: None,
            quality,
            codec: None,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoTrackStream {
    pub video_ref: ResourceRef,
    pub part_ref: ResourceRef,
    pub platform: Platform,
    pub available: bool,
    pub url: Option<String>,
    pub backup_urls: Vec<String>,
    pub headers: BTreeMap<String, String>,
    pub expires_at_epoch_seconds: Option<u64>,
    pub mime_type: Option<String>,
    pub codec: Option<String>,
    pub codec_family: Option<VideoCodecFamily>,
    pub bandwidth: Option<u64>,
    pub duration_ms: Option<u64>,
    pub requested_quality: VideoTrackQuality,
    pub actual_quality: Option<VideoTrackQuality>,
    pub requested_codec: Option<VideoCodecFamily>,
    pub dynamic_range: Option<VideoDynamicRange>,
    pub platform_quality_id: Option<u32>,
    pub quality_format: Option<VideoPlaybackFormat>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<String>,
    pub sample_aspect_ratio: Option<String>,
    pub start_with_sap: Option<u32>,
    pub segment_base: Option<VideoPlaybackSegmentBase>,
    pub downgraded: bool,
    pub message: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoResolution {
    pub resolution: u32,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: Option<u64>,
    pub format: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoDetail {
    pub kind: VideoResourceKind,
    pub video: Video,
    pub resolutions: Vec<VideoResolution>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoStats {
    pub video_ref: ResourceRef,
    pub kind: VideoResourceKind,
    pub liked: Option<bool>,
    pub favorited: Option<bool>,
    pub coins_contributed: Option<u64>,
    pub view_count: Option<u64>,
    pub danmaku_count: Option<u64>,
    pub like_count: Option<u64>,
    pub coin_count: Option<u64>,
    pub favorite_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub share_count: Option<u64>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoStreamRequest {
    pub kind: VideoResourceKind,
    pub resolution: u32,
    pub account: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MiguNativeMvFormat {
    #[default]
    Auto,
    Pq,
    Hq,
    Sq,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MiguNativeMvStreamRequest {
    #[serde(default)]
    pub format: MiguNativeMvFormat,
    #[serde(default)]
    pub account: Option<String>,
}

impl Default for MiguNativeMvStreamRequest {
    fn default() -> Self {
        Self {
            format: MiguNativeMvFormat::Auto,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VideoSourceRange {
    /// Start position in the original source time line, inclusive.
    pub start_ms: u64,
    /// End position in the original source time line, exclusive.
    pub end_ms: u64,
}

impl VideoStreamRequest {
    pub const DEFAULT_RESOLUTION: u32 = 1080;

    #[must_use]
    pub fn new(kind: VideoResourceKind, resolution: u32) -> Self {
        Self {
            kind,
            resolution,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoStream {
    pub video_ref: ResourceRef,
    pub platform: Platform,
    pub available: bool,
    pub url: Option<String>,
    pub backup_urls: Vec<String>,
    pub headers: BTreeMap<String, String>,
    pub expires_at: Option<String>,
    pub format: Option<String>,
    pub codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: Option<u64>,
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_range: Option<VideoSourceRange>,
    pub requested_resolution: u32,
    pub actual_resolution: Option<u32>,
    pub platform_code: Option<i64>,
    pub fee: Option<i64>,
    pub message: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AlbumSummary {
    #[serde(rename = "ref")]
    pub resource_ref: Option<ResourceRef>,
    pub name: String,
    pub cover_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Album {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub artists: Vec<ArtistSummary>,
    pub description: String,
    pub cover_url: Option<String>,
    pub published_at: Option<String>,
    pub track_count: Option<u64>,
    pub company: Option<String>,
    pub kind: Option<String>,
    pub extensions: Extensions,
}

/// The moderation status of a playlist submission, independent of publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistSubmissionStatus {
    Pending,
    Approved,
    Rejected,
    Unknown,
}

/// An account's submission record, not a public playlist or a playback grant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistSubmission {
    pub playlist_ref: ResourceRef,
    pub owner_id: String,
    pub name: Option<String>,
    pub cover_url: Option<String>,
    pub track_count: Option<u64>,
    pub play_count: Option<u64>,
    pub review_status: PlaylistSubmissionStatus,
    /// Approval alone does not establish whether the playlist is currently online.
    pub published: Option<bool>,
    pub extensions: Extensions,
}

/// Submit the saved playlist, optionally saving these metadata changes first.
/// This never implicitly changes visibility, uploads a cover, or retries a write.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaylistSubmissionRequest {
    /// Optional nonempty recommendation text. Supported providers validate their
    /// corresponding submission form and save protocol before submitting it.
    pub recommendation: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub account: Option<String>,
}

/// A submission acknowledgement and independently observed playlist/record state.
/// Records cannot be attributed to this request without an upstream submission ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistSubmissionResult {
    pub playlist_ref: ResourceRef,
    pub accepted: bool,
    pub metadata_updated: bool,
    pub published: Option<bool>,
    pub playlist: Playlist,
    pub records: Vec<PlaylistSubmission>,
    pub extensions: Extensions,
}

/// Removes submission-history records for one playlist; it does not request
/// ordinary playlist deletion or assert withdrawal from publication.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaylistSubmissionRecordDeleteRequest {
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistSubmissionRecordDeleteResult {
    pub playlist_ref: ResourceRef,
    pub confirmed: bool,
    pub changed: bool,
    pub removed_records: u64,
    /// Absence is scoped to this account's ordinary created directory, not proof
    /// that the playlist was globally deleted or unpublished.
    pub owned_playlist_present: bool,
    pub playlist: Option<Playlist>,
    pub published: Option<bool>,
    pub extensions: Extensions,
}

/// A purchase-library entry. Catalogue identity can be unresolved independently of
/// the purchase record; this does not establish current playback/download rights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PurchasedTrack {
    pub track: Option<Track>,
    pub name: Option<String>,
    pub artists: Vec<ArtistSummary>,
    pub cover_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PurchasedAlbum {
    pub album: Option<Album>,
    /// A distinct digital-album resource. Providers populate at most one of
    /// `album` and `digital_album`; both may be absent for unresolved records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digital_album: Option<Box<DigitalAlbum>>,
    pub name: Option<String>,
    pub artists: Vec<ArtistSummary>,
    pub cover_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlbumStats {
    pub album_ref: ResourceRef,
    pub subscribed: Option<bool>,
    pub subscriber_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub share_count: Option<u64>,
    pub like_count: Option<u64>,
    pub on_sale: Option<bool>,
    pub subscribed_at: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionResult {
    pub resource_ref: ResourceRef,
    pub subscribed: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackEntitlement {
    pub track_ref: ResourceRef,
    pub playable: Option<bool>,
    pub downloadable: Option<bool>,
    pub play_bitrate: Option<u64>,
    pub download_bitrate: Option<u64>,
    pub max_play_bitrate: Option<u64>,
    pub max_download_bitrate: Option<u64>,
    pub play_quality: Option<Quality>,
    pub download_quality: Option<Quality>,
    pub available_qualities: Vec<Quality>,
    pub fee: Option<i64>,
    pub paid: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackAvailabilityRequest {
    pub bitrate: u64,
    pub account: Option<String>,
}

impl TrackAvailabilityRequest {
    pub const DEFAULT_BITRATE: u64 = 999_000;

    #[must_use]
    pub fn new(bitrate: u64) -> Self {
        Self {
            bitrate,
            account: None,
        }
    }
}

impl Default for TrackAvailabilityRequest {
    fn default() -> Self {
        Self::new(Self::DEFAULT_BITRATE)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackAvailability {
    pub track_ref: ResourceRef,
    pub playable: bool,
    pub requested_bitrate: u64,
    pub actual_bitrate: Option<u64>,
    pub platform_code: Option<i64>,
    pub message: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Money {
    pub amount: f64,
    pub currency: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DigitalAlbum {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub artists: Vec<ArtistSummary>,
    pub description: String,
    pub cover_url: Option<String>,
    pub published_at: Option<String>,
    pub price: Option<Money>,
    pub is_free: Option<bool>,
    pub purchasable: Option<bool>,
    pub purchased: Option<bool>,
    pub sale_count: Option<u64>,
    pub track_count: Option<u64>,
    pub tags: Vec<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DigitalAlbumChartEntry {
    pub rank: u32,
    pub rank_change: Option<i64>,
    pub product: DigitalAlbum,
    pub extensions: Extensions,
}

/// Selects one provider-native presentation of the general music chart catalog.
///
/// Providers that expose fewer variants may map every value to their richest catalog while
/// preserving the requested value and native response in `extensions`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartCatalogView {
    Overview,
    #[default]
    Summary,
    Modern,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChartCatalogRequest {
    pub view: ChartCatalogView,
    pub account: Option<String>,
}

impl ChartCatalogRequest {
    #[must_use]
    pub fn new(view: ChartCatalogView) -> Self {
        Self {
            view,
            account: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ChartTrackListRequest {
    pub limit: u32,
    pub offset: u32,
    pub include_tags: bool,
    pub account: Option<String>,
    #[serde(default)]
    pub period: crate::ChartPeriod,
}

impl ChartTrackListRequest {
    #[must_use]
    pub fn new(limit: u32, offset: u32) -> Self {
        Self {
            limit,
            offset,
            include_tags: true,
            account: None,
            period: crate::ChartPeriod::Current,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartTrackPreview {
    pub rank: Option<u32>,
    pub previous_rank: Option<u32>,
    pub rank_change: Option<i64>,
    pub track_ref: Option<ResourceRef>,
    pub name: String,
    pub byline: Option<String>,
    pub cover_url: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chart {
    #[serde(rename = "ref")]
    pub resource_ref: Option<ResourceRef>,
    pub platform: Platform,
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub update_frequency: Option<String>,
    pub updated_at_ms: Option<u64>,
    pub track_count: Option<u64>,
    pub play_count: Option<u64>,
    pub subscribed: Option<bool>,
    pub playable: Option<bool>,
    pub target_kind: Option<String>,
    pub target_url: Option<String>,
    pub previews: Vec<ChartTrackPreview>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartGroup {
    pub code: Option<String>,
    pub name: String,
    pub display_type: Option<String>,
    pub target_url: Option<String>,
    pub charts: Vec<Chart>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartCatalog {
    pub platform: Platform,
    pub view: ChartCatalogView,
    pub groups: Vec<ChartGroup>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistChartArea {
    #[default]
    Chinese,
    Western,
    Korean,
    Japanese,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArtistChartRequest {
    pub area: ArtistChartArea,
    pub account: Option<String>,
}

impl ArtistChartRequest {
    #[must_use]
    pub fn new(area: ArtistChartArea) -> Self {
        Self {
            area,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistChartEntry {
    pub rank: u32,
    pub previous_rank: Option<u32>,
    pub rank_change: Option<i64>,
    pub score: Option<u64>,
    pub artist: Artist,
    pub extensions: Extensions,
}

/// A complete provider-native artist chart snapshot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtistChart {
    pub platform: Platform,
    pub area: ArtistChartArea,
    pub updated_at_ms: Option<u64>,
    pub entries: Vec<ArtistChartEntry>,
    pub extensions: Extensions,
}

/// Identifies one platform-defined chart dimension, such as a city or style.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DimensionChartRequest {
    pub chart_code: String,
    pub target_id: String,
    pub target_type: String,
    pub account: Option<String>,
}

impl DimensionChartRequest {
    #[must_use]
    pub fn new(
        chart_code: impl Into<String>,
        target_id: impl Into<String>,
        target_type: impl Into<String>,
    ) -> Self {
        Self {
            chart_code: chart_code.into(),
            target_id: target_id.into(),
            target_type: target_type.into(),
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DimensionChart {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub chart_code: String,
    pub target_id: String,
    pub target_type: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub updated_at_ms: Option<u64>,
    pub play_count: Option<u64>,
    pub share_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub supports_comments: Option<bool>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DimensionChartTrackEntry {
    pub rank: u32,
    pub previous_rank: Option<u32>,
    pub rank_change: Option<i64>,
    pub track: Track,
    pub reason: Option<String>,
    pub reason_id: Option<String>,
    pub score: Option<f64>,
    pub ratio: Option<f64>,
    pub collected: Option<bool>,
    pub extensions: Extensions,
}

/// A complete, non-paginated snapshot returned by a dimension chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DimensionChartTrackSnapshot {
    pub chart_ref: ResourceRef,
    pub chart_code: String,
    pub target_id: String,
    pub target_type: String,
    pub entries: Vec<DimensionChartTrackEntry>,
    pub period_label: Option<String>,
    pub groups: BTreeMap<String, String>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackIdentifierKind {
    #[default]
    Auto,
    NumericId,
    Mid,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackDetailRequestItem {
    #[serde(rename = "ref")]
    pub track_ref: ResourceRef,
    #[serde(default)]
    pub identifier_kind: TrackIdentifierKind,
    pub song_type: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrackDetailBatchRequest {
    pub items: Vec<TrackDetailRequestItem>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub artists: Vec<ArtistSummary>,
    pub album: Option<AlbumSummary>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub mv_ref: Option<ResourceRef>,
    pub playable: Option<bool>,
    pub available_qualities: Vec<Quality>,
    pub extensions: Extensions,
}

impl Track {
    pub fn new(resource_ref: ResourceRef, name: impl Into<String>) -> Self {
        Self {
            platform: resource_ref.platform(),
            id: resource_ref.id().to_owned(),
            resource_ref,
            name: name.into(),
            aliases: Vec::new(),
            artists: Vec::new(),
            album: None,
            duration_ms: None,
            isrc: None,
            mv_ref: None,
            playable: None,
            available_qualities: Vec::new(),
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaybackHistoryEntry {
    pub track: Track,
    pub play_count: Option<u64>,
    pub score: Option<u64>,
    pub last_played_at: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub creator: Option<ArtistSummary>,
    pub track_count: Option<u64>,
    pub tags: Vec<String>,
    pub subscribed: Option<bool>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub extensions: Extensions,
}

/// A typed playable entry exposed by a platform playlist implementation.
///
/// Providers may override the default track-only bridge when their playlists contain videos,
/// podcast episodes, radio stations, or another supported playable resource category.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "resource", rename_all = "snake_case")]
pub enum PlaylistPlayableItem {
    Track(Track),
    Video(VideoDetail),
    PodcastEpisode(Box<PodcastEpisode>),
    RadioStation(RadioStation),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistPlayableEntry {
    pub item_id: Option<String>,
    pub position: u64,
    pub kind: UniPlaylistItemKind,
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub snapshot: UniPlaylistItemSnapshot,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistCreateRequest {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistUpdateRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistImportSourceRequest {
    #[serde(rename = "ref")]
    pub playlist_ref: ResourceRef,
    #[serde(rename = "type")]
    pub source_type: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistImportRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub sources: Vec<UniPlaylistImportSourceRequest>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistImportSourceResult {
    #[serde(rename = "ref")]
    pub playlist_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    #[serde(rename = "type")]
    pub source_type: String,
    pub name: String,
    pub cover_url: Option<String>,
    pub item_count: u64,
    pub account: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistImportResult {
    pub playlist: UniPlaylist,
    pub sources: Vec<UniPlaylistImportSourceResult>,
    pub extensions: Extensions,
}

impl UniPlaylistCreateRequest {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylist {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub platform: Platform,
    pub id: String,
    pub name: String,
    pub description: String,
    pub item_count: u64,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub extensions: Extensions,
}

impl UniPlaylist {
    #[must_use]
    pub fn new(
        resource_ref: ResourceRef,
        name: impl Into<String>,
        description: impl Into<String>,
        created_at_ms: u64,
    ) -> Self {
        let platform = resource_ref.platform();
        let id = resource_ref.id().to_owned();
        Self {
            resource_ref,
            platform,
            id,
            name: name.into(),
            description: description.into(),
            item_count: 0,
            created_at_ms,
            updated_at_ms: created_at_ms,
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum UniPlaylistDocumentFormat {
    #[default]
    #[serde(rename = "tuneweave_uni_playlist_v1")]
    V1,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniPlaylistDocumentExtensions {
    pub duplicates_preserved: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniPlaylistDocumentItemExtensions {
    pub import_source_index: Option<u64>,
    pub import_source_ref: Option<ResourceRef>,
    pub import_source_type: Option<String>,
    pub imported_from_item_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniPlaylistDocumentSnapshotExtensions {
    pub canonical_ref: Option<ResourceRef>,
    pub playable: Option<bool>,
    pub available_qualities: Vec<Quality>,
    pub mv_ref: Option<ResourceRef>,
    pub video_kind: Option<VideoResourceKind>,
    pub published_at: Option<String>,
    pub podcast_ref: Option<ResourceRef>,
    pub audio_ref: Option<ResourceRef>,
    pub serial_number: Option<u64>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub region: Option<String>,
    pub current_program: Option<String>,
    pub has_direct_stream: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniPlaylistDocumentSnapshot {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub cover_url: Option<String>,
    pub version_tags: Vec<String>,
    pub extensions: UniPlaylistDocumentSnapshotExtensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniPlaylistDocumentItem {
    pub id: String,
    pub position: u64,
    pub kind: UniPlaylistItemKind,
    pub source_ref: ResourceRef,
    pub snapshot: UniPlaylistDocumentSnapshot,
    pub added_at_ms: u64,
    pub extensions: UniPlaylistDocumentItemExtensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniPlaylistDocument {
    pub format: UniPlaylistDocumentFormat,
    pub id: String,
    pub name: String,
    pub description: String,
    pub item_count: u64,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub items: Vec<UniPlaylistDocumentItem>,
    pub extensions: UniPlaylistDocumentExtensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistDocumentImportResult {
    pub playlist: UniPlaylist,
    pub source_document_id: String,
    pub playlist_id_preserved: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistMaterializeItemsResult {
    pub items: Vec<UniPlaylistDocumentItem>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistMaterializeImportsResult {
    pub name: String,
    pub description: String,
    pub item_count: u64,
    pub sources: Vec<UniPlaylistImportSourceResult>,
    pub items: Vec<UniPlaylistDocumentItem>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistClientItemStream {
    pub item_id: String,
    pub source_ref: ResourceRef,
    pub kind: UniPlaylistItemKind,
    pub stream: MediaStream,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UniPlaylistItemKind {
    Track,
    Mv,
    Video,
    PodcastEpisode,
    RadioStation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemSnapshot {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    pub cover_url: Option<String>,
    pub version_tags: Vec<String>,
    pub extensions: Extensions,
}

impl UniPlaylistItemSnapshot {
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            artists: Vec::new(),
            album: None,
            duration_ms: None,
            isrc: None,
            cover_url: None,
            version_tags: Vec::new(),
            extensions: Extensions::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItem {
    pub id: String,
    pub position: u64,
    pub kind: UniPlaylistItemKind,
    pub source_ref: ResourceRef,
    pub snapshot: UniPlaylistItemSnapshot,
    pub added_at_ms: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemStream {
    pub playlist_ref: ResourceRef,
    pub item_id: String,
    pub source_ref: ResourceRef,
    pub kind: UniPlaylistItemKind,
    pub stream: MediaStream,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemInput {
    #[serde(rename = "ref")]
    pub resource_ref: ResourceRef,
    pub kind: UniPlaylistItemKind,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemAddRequest {
    pub items: Vec<UniPlaylistItemInput>,
    pub accounts: BTreeMap<Platform, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemAddResult {
    pub playlist: UniPlaylist,
    pub items: Vec<UniPlaylistItem>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemDeleteResult {
    pub playlist: UniPlaylist,
    pub item: UniPlaylistItem,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistDeleteResult {
    pub playlist: UniPlaylist,
    pub removed_item_count: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemOrderRequest {
    pub item_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UniPlaylistItemOrderResult {
    pub playlist: UniPlaylist,
    pub items: Vec<UniPlaylistItem>,
    pub changed: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistVisibility {
    #[default]
    Public,
    Private,
    /// Let the platform choose visibility, without promising public or private access.
    PlatformDefault,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistKind {
    #[default]
    Normal,
    Video,
    Shared,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistCreateRequest {
    pub name: String,
    pub visibility: PlaylistVisibility,
    pub kind: PlaylistKind,
    pub account: Option<String>,
}

impl PlaylistCreateRequest {
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            visibility: PlaylistVisibility::Public,
            kind: PlaylistKind::Normal,
            account: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistMetadataUpdateVariant {
    #[default]
    Default,
    Batch,
    Individual,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistUpdateRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub variant: PlaylistMetadataUpdateVariant,
    pub account: Option<String>,
}

impl PlaylistUpdateRequest {
    #[must_use]
    pub fn new() -> Self {
        Self {
            name: None,
            description: None,
            tags: None,
            variant: PlaylistMetadataUpdateVariant::Default,
            account: None,
        }
    }
}

impl Default for PlaylistUpdateRequest {
    fn default() -> Self {
        Self::new()
    }
}

/// An explicit visibility change; `PlatformDefault` is not a mutation target.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaylistVisibilityUpdateRequest {
    pub visibility: PlaylistVisibility,
    pub account: Option<String>,
}

impl PlaylistVisibilityUpdateRequest {
    #[must_use]
    pub fn new(visibility: PlaylistVisibility) -> Self {
        Self {
            visibility,
            account: None,
        }
    }

    pub fn validate(&self) -> crate::Result<()> {
        if self.visibility == PlaylistVisibility::PlatformDefault {
            return Err(crate::TuneWeaveError::invalid_request(
                "visibility changes require public or private",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistMutationAction {
    Create,
    Update,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistMutationResult {
    pub playlist_ref: ResourceRef,
    pub action: PlaylistMutationAction,
    pub playlist: Option<Playlist>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistDeleteRequest {
    pub playlist_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistDeleteResult {
    pub playlist_refs: Vec<ResourceRef>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistItemMutationAction {
    Add,
    Remove,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistItemKind {
    #[default]
    Track,
    Video,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistItemMutationRequest {
    pub item_refs: Vec<ResourceRef>,
    pub kind: PlaylistItemKind,
    pub account: Option<String>,
}

impl PlaylistItemMutationRequest {
    #[must_use]
    pub fn new(item_refs: Vec<ResourceRef>, kind: PlaylistItemKind) -> Self {
        Self {
            item_refs,
            kind,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistItemMutationResult {
    pub playlist_ref: ResourceRef,
    pub item_refs: Vec<ResourceRef>,
    pub kind: PlaylistItemKind,
    pub action: PlaylistItemMutationAction,
    pub snapshot_id: Option<String>,
    pub cloud_track_count: Option<u64>,
    pub extensions: Extensions,
}

/// A playlist-local occurrence. The catalogue track may be unavailable, but the
/// occurrence identity and position remain usable for lossless list management.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistTrackOccurrence {
    pub id: String,
    pub position: u64,
    pub track: Option<Track>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistOccurrenceOrderRequest {
    pub occurrence_ids: Vec<String>,
    pub snapshot_id: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistOccurrenceOrderResult {
    pub playlist_ref: ResourceRef,
    pub occurrence_ids: Vec<String>,
    pub snapshot_id: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistTrackOrderRequest {
    pub track_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistTrackOrderResult {
    pub playlist_ref: ResourceRef,
    pub track_refs: Vec<ResourceRef>,
    pub snapshot_id: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PlaylistOrderRequest {
    pub playlist_refs: Vec<ResourceRef>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistOrderResult {
    pub playlist_refs: Vec<ResourceRef>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistCoverUpdateResult {
    pub playlist_ref: ResourceRef,
    pub image: ImageUploadResult,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LyricContributor {
    pub role: String,
    #[serde(rename = "ref")]
    pub resource_ref: Option<ResourceRef>,
    pub name: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct LyricsRequest {
    #[serde(default)]
    pub word_synced: bool,
    #[serde(default)]
    pub translated: bool,
    #[serde(default)]
    pub romanized: bool,
    #[serde(default)]
    pub singing_annotations: bool,
    pub song_type: Option<i64>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lyrics {
    pub track_ref: ResourceRef,
    pub plain: Option<String>,
    pub translated: Option<String>,
    pub romanized: Option<String>,
    pub word_synced: Option<String>,
    pub singing_annotations: Option<String>,
    pub singing_annotations_timestamp: Option<u64>,
    pub format: String,
    pub contributors: Vec<LyricContributor>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SingingAnnotationsAvailability {
    pub track_ref: ResourceRef,
    pub available: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiStyleLyricTranslation {
    pub style: u64,
    pub style_name: String,
    pub lyric: String,
    pub timestamp: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiStyleLyricTranslations {
    pub track_ref: ResourceRef,
    pub lyrics: Vec<MultiStyleLyricTranslation>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiLyricDictionaryAvailability {
    pub track_ref: ResourceRef,
    pub available: bool,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiLyricDictionaryEntry {
    pub phrase: String,
    pub explanation: String,
    pub lyric_text: String,
    pub translated_lyric_text: String,
    pub lyric_timestamp: String,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AiLyricDictionary {
    pub track_ref: ResourceRef,
    pub entries: Vec<AiLyricDictionaryEntry>,
    pub extensions: Extensions,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamVariant {
    #[default]
    Default,
    Legacy,
    Modern,
    /// An explicitly selected sing-along mix. Retains guide vocals; it does not
    /// mean a purely instrumental track or a higher-fidelity recording.
    SingAlong,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImmersiveAudioType {
    C51,
    C512,
    Ste2,
    Aac2,
    Ste,
    Aac,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct StreamRequest {
    pub quality: Quality,
    #[serde(default)]
    pub variant: StreamVariant,
    #[serde(default)]
    pub bitrate: Option<u64>,
    #[serde(default)]
    pub immersive_type: Option<ImmersiveAudioType>,
    pub account: Option<String>,
}

impl Default for StreamRequest {
    fn default() -> Self {
        Self {
            quality: Quality::Auto,
            variant: StreamVariant::Default,
            bitrate: None,
            immersive_type: None,
            account: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolveRequest {
    pub quality: Quality,
    #[serde(default)]
    pub variant: StreamVariant,
    #[serde(default)]
    pub bitrate: Option<u64>,
    #[serde(default)]
    pub immersive_type: Option<ImmersiveAudioType>,
    pub playback_platforms: Vec<Platform>,
    pub fallback: bool,
    pub accounts: BTreeMap<Platform, String>,
    pub strict_match: bool,
}

impl Default for ResolveRequest {
    fn default() -> Self {
        Self {
            quality: Quality::Auto,
            variant: StreamVariant::Default,
            bitrate: None,
            immersive_type: None,
            playback_platforms: Vec::new(),
            fallback: true,
            accounts: BTreeMap::new(),
            strict_match: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TrialWindow {
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionStatus {
    Success,
    NoMatch,
    Unavailable,
    AuthenticationRequired,
    PermissionDenied,
    UpstreamError,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamOutcome {
    pub track_ref: ResourceRef,
    pub status: ResolutionStatus,
    pub stream: Option<MediaStream>,
    pub error_code: Option<crate::ErrorCode>,
    pub error: Option<String>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamBatch {
    pub outcomes: Vec<StreamOutcome>,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolutionAttempt {
    pub platform: Platform,
    pub account: Option<String>,
    pub candidate: Option<ResourceRef>,
    pub match_score: Option<f64>,
    pub status: ResolutionStatus,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioCdnNode {
    pub url: String,
    pub quic: u64,
    pub ip_stack: u64,
    pub quic_host: Option<String>,
    pub plaintext_quic: u64,
    pub encrypted_quic: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioCdnDispatch {
    pub roots: Vec<String>,
    pub nodes: Vec<AudioCdnNode>,
    pub test_file: String,
    pub expires_in_seconds: u64,
    pub refresh_after_seconds: u64,
    pub cache_for_seconds: u64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AudioFileRequestItem {
    #[serde(rename = "ref")]
    pub track_ref: ResourceRef,
    pub spec: Option<String>,
    pub song_type: Option<i64>,
    pub media_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AudioFileRequest {
    pub items: Vec<AudioFileRequestItem>,
    pub default_spec: Option<String>,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioFileAccess {
    #[serde(rename = "ref")]
    pub track_ref: ResourceRef,
    pub spec: String,
    pub filename: String,
    pub relative_url: Option<String>,
    pub access_token: Option<String>,
    pub decryption_key: Option<String>,
    pub available: bool,
    pub encrypted: bool,
    pub format: String,
    pub codec: String,
    pub bitrate: Option<u64>,
    pub quality: Option<Quality>,
    pub platform_code: i64,
    pub extensions: Extensions,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioFileBatch {
    pub expires_in_seconds: u64,
    pub files: Vec<AudioFileAccess>,
    pub extensions: Extensions,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaStream {
    pub url: String,
    pub backup_urls: Vec<String>,
    pub headers: BTreeMap<String, String>,
    pub expires_at: Option<String>,
    pub format: Option<String>,
    pub codec: Option<String>,
    pub bitrate: Option<u64>,
    pub size: Option<u64>,
    pub duration_ms: Option<u64>,
    pub requested_quality: Quality,
    pub actual_quality: Quality,
    pub trial: Option<TrialWindow>,
    pub origin_track: Option<ResourceRef>,
    pub resolved_track: ResourceRef,
    pub resolved_platform: Platform,
    pub match_score: Option<f64>,
    pub attempts: Vec<ResolutionAttempt>,
}

impl fmt::Debug for MediaStream {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MediaStream")
            .field("resolved_track", &self.resolved_track)
            .field("resolved_platform", &self.resolved_platform)
            .field("url", &"[redacted]")
            .field("backup_url_count", &self.backup_urls.len())
            .field("headers", &"[redacted]")
            .field("format", &self.format)
            .field("codec", &self.codec)
            .field("bitrate", &self.bitrate)
            .field("actual_quality", &self.actual_quality)
            .field("trial", &self.trial)
            .finish_non_exhaustive()
    }
}

pub struct AudioContent {
    pub track_ref: ResourceRef,
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub filename: String,
    /// The delivered bytes are a preview at this position on the original
    /// track's timeline. `None` denotes full audio, never an unknown preview.
    pub trial: Option<TrialWindow>,
}

impl fmt::Debug for AudioContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AudioContent")
            .field("track_ref", &self.track_ref)
            .field("bytes", &format_args!("[{} bytes]", self.bytes.len()))
            .field("content_type", &self.content_type)
            .field("filename", &self.filename)
            .field("trial", &self.trial)
            .finish()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaDownload {
    #[serde(rename = "ref")]
    pub track_ref: ResourceRef,
    pub platform: Platform,
    pub available: bool,
    pub url: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub expires_at: Option<String>,
    pub format: Option<String>,
    pub codec: Option<String>,
    pub bitrate: Option<u64>,
    pub size: Option<u64>,
    pub duration_ms: Option<u64>,
    pub requested_quality: Quality,
    pub actual_quality: Quality,
    pub platform_code: Option<i64>,
    pub fee: Option<i64>,
    pub message: Option<String>,
    pub extensions: Extensions,
}

impl fmt::Debug for MediaDownload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MediaDownload")
            .field("track_ref", &self.track_ref)
            .field("platform", &self.platform)
            .field("available", &self.available)
            .field("url", &self.url.as_ref().map(|_| "[redacted]"))
            .field("headers", &"[redacted]")
            .field("format", &self.format)
            .field("codec", &self.codec)
            .field("bitrate", &self.bitrate)
            .field("actual_quality", &self.actual_quality)
            .field("platform_code", &self.platform_code)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProviderDescriptor {
    pub platform: Platform,
    pub name: String,
    pub capabilities: Vec<Capability>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_catalogue_requires_an_explicit_kind_and_rejects_unknown_filters() {
        for (kind, wire) in [
            (PlaylistCatalogKind::Latest, "latest"),
            (PlaylistCatalogKind::Hot, "hot"),
            (PlaylistCatalogKind::Tag, "tag"),
        ] {
            let request = PlaylistCatalogRequest::new(kind, 20, 19);
            assert!(request.account.is_none());
            assert!(request.tag_id.is_none());
            let value = serde_json::to_value(&request).unwrap();
            assert_eq!(value["catalog"], wire);
            assert_eq!(
                serde_json::from_value::<PlaylistCatalogRequest>(value.clone()).unwrap(),
                request
            );
            let mut unknown = value.clone();
            unknown["tag"] = serde_json::json!("unverified");
            assert!(serde_json::from_value::<PlaylistCatalogRequest>(unknown).is_err());
            let mut missing = value;
            missing.as_object_mut().unwrap().remove("catalog");
            assert!(serde_json::from_value::<PlaylistCatalogRequest>(missing).is_err());
        }
        assert_eq!(
            serde_json::to_value(crate::Capability::PlaylistCatalog).unwrap(),
            "playlist_catalog"
        );

        let mut request = PlaylistCatalogRequest::new(PlaylistCatalogKind::Tag, 20, 0);
        request.tag_id = Some("2189".into());
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value["catalog"], "tag");
        assert_eq!(value["tag_id"], "2189");
        assert_eq!(
            serde_json::from_value::<PlaylistCatalogRequest>(value).unwrap(),
            request
        );

        let taxonomy = PlaylistCatalogTaxonomy {
            platform: Platform::Kuwo,
            groups: vec![PlaylistCatalogTagGroup {
                id: "5".into(),
                name: "主题".into(),
                tags: vec![PlaylistCatalogTag {
                    id: "2189".into(),
                    name: "短视频".into(),
                    extensions: Extensions::new(),
                }],
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(&taxonomy).unwrap();
        assert_eq!(value["platform"], "kuwo");
        assert_eq!(value["groups"][0]["tags"][0]["id"], "2189");
        assert_eq!(
            serde_json::from_value::<PlaylistCatalogTaxonomy>(value).unwrap(),
            taxonomy
        );
    }

    #[test]
    fn purchased_album_old_json_remains_compatible_with_distinct_digital_resources() {
        let legacy = serde_json::json!({"album":null,"name":"Unresolved record","artists":[],"cover_url":null,"extensions":{"goods_id":"99"}});
        let mut record: PurchasedAlbum = serde_json::from_value(legacy.clone()).unwrap();
        assert!(record.digital_album.is_none());
        assert_eq!(serde_json::to_value(&record).unwrap(), legacy);
        record.digital_album = Some(Box::new(DigitalAlbum {
            resource_ref: ResourceRef::new(Platform::Migu, "77").unwrap(),
            platform: Platform::Migu,
            id: "77".into(),
            name: "Digital album".into(),
            artists: vec![],
            description: String::new(),
            cover_url: None,
            published_at: None,
            price: None,
            is_free: None,
            purchasable: None,
            purchased: None,
            sale_count: None,
            track_count: None,
            tags: vec![],
            extensions: Extensions::new(),
        }));
        let value = serde_json::to_value(&record).unwrap();
        assert!(value["album"].is_null());
        assert_eq!(value["digital_album"]["ref"], "migu:77");
        assert_eq!(
            serde_json::from_value::<PurchasedAlbum>(value).unwrap(),
            record
        );
    }

    #[test]
    fn playlist_visibility_update_requires_an_explicit_target_and_strict_fields() {
        for visibility in [PlaylistVisibility::Public, PlaylistVisibility::Private] {
            let r = PlaylistVisibilityUpdateRequest::new(visibility);
            r.validate().unwrap();
            assert_eq!(
                serde_json::from_value::<PlaylistVisibilityUpdateRequest>(
                    serde_json::to_value(&r).unwrap()
                )
                .unwrap(),
                r
            );
        }
        assert!(
            PlaylistVisibilityUpdateRequest::new(PlaylistVisibility::PlatformDefault)
                .validate()
                .is_err()
        );
        for body in [
            serde_json::json!({}),
            serde_json::json!({"visibility":null}),
            serde_json::json!({"visibility":10}),
            serde_json::json!({"visibility":"private","name":"ignored"}),
        ] {
            assert!(serde_json::from_value::<PlaylistVisibilityUpdateRequest>(body).is_err());
        }
        assert_eq!(
            serde_json::to_value(crate::Capability::PlaylistVisibilityWrite).unwrap(),
            "playlist_visibility_write"
        );
    }

    #[test]
    fn track_constructor_keeps_reference_fields_consistent() {
        let reference = ResourceRef::new(Platform::Netease, "123").expect("valid reference");
        let track = Track::new(reference.clone(), "Example");

        assert_eq!(track.resource_ref, reference);
        assert_eq!(track.platform, Platform::Netease);
        assert_eq!(track.id, "123");
    }

    #[test]
    fn audio_content_debug_never_dumps_media_bytes() {
        let content = AudioContent {
            track_ref: ResourceRef::new(Platform::Soda, "123").expect("valid reference"),
            bytes: b"private-decrypted-media".to_vec(),
            content_type: "audio/mp4".to_owned(),
            filename: "soda-123.m4a".to_owned(),
            trial: None,
        };

        let debug = format!("{content:?}");
        assert!(debug.contains("[23 bytes]"));
        assert!(!debug.contains("private-decrypted-media"));
    }

    #[test]
    fn typed_track_detail_requests_keep_identifier_kind_and_song_type_explicit() {
        let request = TrackDetailBatchRequest {
            items: vec![
                TrackDetailRequestItem {
                    track_ref: ResourceRef::new(Platform::Qq, "2314161").expect("numeric ref"),
                    identifier_kind: TrackIdentifierKind::NumericId,
                    song_type: Some(113),
                },
                TrackDetailRequestItem {
                    track_ref: ResourceRef::new(Platform::Qq, "003w2xz20QlUZt").expect("MID ref"),
                    identifier_kind: TrackIdentifierKind::Mid,
                    song_type: Some(1),
                },
            ],
            account: Some("catalog".to_owned()),
        };
        let value = serde_json::to_value(&request).expect("serialize typed track request");
        assert_eq!(value["items"][0]["ref"], "qq:2314161");
        assert_eq!(value["items"][0]["identifier_kind"], "numeric_id");
        assert_eq!(value["items"][0]["song_type"], 113);
        assert_eq!(value["items"][1]["identifier_kind"], "mid");
        assert_eq!(value["account"], "catalog");
    }

    #[test]
    fn singing_annotations_availability_keeps_track_identity_and_boolean_explicit() {
        let availability = SingingAnnotationsAvailability {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid QQ track reference"),
            available: true,
            extensions: Extensions::from([("numeric_id".to_owned(), serde_json::json!(97_773))]),
        };

        let value =
            serde_json::to_value(availability).expect("serialize singing annotations availability");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["available"], true);
        assert_eq!(value["extensions"]["numeric_id"], 97_773);
    }

    #[test]
    fn multi_style_lyric_translations_preserve_order_style_and_timestamp() {
        let translations = MultiStyleLyricTranslations {
            track_ref: ResourceRef::new(Platform::Qq, "496097762")
                .expect("valid QQ track reference"),
            lyrics: vec![
                MultiStyleLyricTranslation {
                    style: 0,
                    style_name: "诗意".to_owned(),
                    lyric: "[00:00.00]诗意翻译".to_owned(),
                    timestamp: 1_764_397_510,
                    extensions: Extensions::new(),
                },
                MultiStyleLyricTranslation {
                    style: 1,
                    style_name: "粤语".to_owned(),
                    lyric: "[00:00.00]粤语翻译".to_owned(),
                    timestamp: 1_764_397_510,
                    extensions: Extensions::new(),
                },
            ],
            extensions: Extensions::new(),
        };

        let value =
            serde_json::to_value(translations).expect("serialize multi-style lyric translations");
        assert_eq!(value["track_ref"], "qq:496097762");
        assert_eq!(value["lyrics"][0]["style"], 0);
        assert_eq!(value["lyrics"][0]["style_name"], "诗意");
        assert_eq!(value["lyrics"][1]["style"], 1);
        assert_eq!(value["lyrics"][1]["timestamp"], 1_764_397_510_u64);
    }

    #[test]
    fn ai_lyric_dictionary_availability_keeps_track_identity_and_boolean_explicit() {
        let availability = AiLyricDictionaryAvailability {
            track_ref: ResourceRef::new(Platform::Qq, "7137686").expect("valid QQ track reference"),
            available: true,
            extensions: Extensions::from([("numeric_id".to_owned(), serde_json::json!(7_137_686))]),
        };

        let value =
            serde_json::to_value(availability).expect("serialize AI lyric dictionary availability");
        assert_eq!(value["track_ref"], "qq:7137686");
        assert_eq!(value["available"], true);
        assert_eq!(value["extensions"]["numeric_id"], 7_137_686);
    }

    #[test]
    fn ai_lyric_dictionary_keeps_explanation_translation_and_timestamp_typed() {
        let dictionary = AiLyricDictionary {
            track_ref: ResourceRef::new(Platform::Qq, "7137686").expect("valid QQ track reference"),
            entries: vec![AiLyricDictionaryEntry {
                phrase: "示例短语".to_owned(),
                explanation: "结合语境的详细解释".to_owned(),
                lyric_text: "示例歌词原文".to_owned(),
                translated_lyric_text: "示例翻译".to_owned(),
                lyric_timestamp: "0000123456".to_owned(),
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(dictionary).expect("serialize AI lyric dictionary");
        assert_eq!(value["track_ref"], "qq:7137686");
        assert_eq!(value["entries"][0]["phrase"], "示例短语");
        assert_eq!(value["entries"][0]["explanation"], "结合语境的详细解释");
        assert_eq!(value["entries"][0]["translated_lyric_text"], "示例翻译");
        assert_eq!(value["entries"][0]["lyric_timestamp"], "0000123456");
    }

    #[test]
    fn money_keeps_decimal_amount_and_currency() {
        let money = Money {
            amount: 22.0,
            currency: "CNY".to_owned(),
        };

        let value = serde_json::to_value(money).expect("serialize money");
        assert_eq!(value["amount"], 22.0);
        assert_eq!(value["currency"], "CNY");
    }

    #[test]
    fn platform_api_request_keeps_protocol_and_account_provider_owned() {
        let mut request =
            PlatformApiRequest::new("/api/search/get", serde_json::json!({ "s": "TuneWeave" }));
        request.protocol = Some("eapi".to_owned());
        request.account = Some("default".to_owned());

        assert_eq!(request.uri, "/api/search/get");
        assert_eq!(request.data["s"], "TuneWeave");
        assert_eq!(request.protocol.as_deref(), Some("eapi"));
        assert_eq!(request.account.as_deref(), Some("default"));
    }

    #[test]
    fn platform_batch_request_keeps_dynamic_provider_calls() {
        let mut requests = BTreeMap::new();
        requests.insert(
            "/api/v2/banner/get".to_owned(),
            serde_json::json!({ "clientType": "pc" }),
        );
        let mut request = PlatformBatchRequest::new(requests);
        request.protocol = Some("eapi".to_owned());
        request.encrypted_response = true;
        request.account = Some("default".to_owned());

        assert_eq!(request.requests.len(), 1);
        assert_eq!(request.requests["/api/v2/banner/get"]["clientType"], "pc");
        assert_eq!(request.protocol.as_deref(), Some("eapi"));
        assert!(request.encrypted_response);
        assert_eq!(request.account.as_deref(), Some("default"));
    }

    #[test]
    fn radio_taxonomy_keeps_provider_ids_as_strings() {
        let taxonomy = RadioTaxonomy {
            categories: vec![RadioCatalogOption {
                id: "1".to_owned(),
                name: "音乐台".to_owned(),
                extensions: Extensions::new(),
            }],
            regions: vec![RadioCatalogOption {
                id: "407".to_owned(),
                name: "网络台".to_owned(),
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(taxonomy).expect("serialize radio taxonomy");
        assert_eq!(value["categories"][0]["id"], "1");
        assert_eq!(value["regions"][0]["id"], "407");
    }

    #[test]
    fn radio_style_catalog_preserves_hierarchy_and_source_qualified_channels() {
        let channel_ref =
            ResourceRef::new(Platform::Netease, "difm:0:10505").expect("valid channel reference");
        let channel = RadioStation::new(channel_ref, "Deep Progressive House");
        let catalog = RadioStyleCatalog {
            sources: vec![RadioStyleSource {
                id: 0,
                styles: vec![RadioStyle {
                    id: "difm:0:1020".to_owned(),
                    name: "New".to_owned(),
                    localized_name: Some("新晋".to_owned()),
                    description: "New electronic channels".to_owned(),
                    channels: vec![channel],
                    extensions: Extensions::new(),
                }],
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(catalog).expect("serialize radio style catalog");
        assert_eq!(value["sources"][0]["id"], 0);
        assert_eq!(value["sources"][0]["styles"][0]["id"], "difm:0:1020");
        assert_eq!(
            value["sources"][0]["styles"][0]["channels"][0]["ref"],
            "netease:difm:0:10505"
        );
        assert_eq!(
            value["sources"][0]["styles"][0]["channels"][0]["id"],
            "difm:0:10505"
        );
        assert_eq!(RadioStyleCatalogRequest::default().sources, vec![0]);
    }

    #[test]
    fn radio_playback_queue_keeps_station_item_and_direct_stream_distinct() {
        let station_ref =
            ResourceRef::new(Platform::Netease, "difm:0:10505").expect("valid station reference");
        let item_ref = ResourceRef::new(Platform::Netease, "difm-track:0:10505:199222851")
            .expect("valid playback item reference");
        let mut item = RadioPlaybackItem::new(
            item_ref,
            station_ref.clone(),
            "Green Forest (Dezza & Rylan Taggart Remix)",
        );
        item.artist = Some("Max Freegrant & Slow Fish".to_owned());
        item.stream_url = Some("https://example.test/difm.mp3".to_owned());
        item.duration_ms = Some(351_000);
        item.waveform = vec![0.0003, 0.2434];
        let queue = RadioPlaybackQueue {
            station_ref,
            items: vec![item],
            total: Some(1),
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(queue).expect("serialize radio playback queue");
        assert_eq!(value["station_ref"], "netease:difm:0:10505");
        assert_eq!(
            value["items"][0]["ref"],
            "netease:difm-track:0:10505:199222851"
        );
        assert_eq!(value["items"][0]["station_ref"], "netease:difm:0:10505");
        assert_eq!(value["items"][0]["duration_ms"], 351_000);
        assert_eq!(value["items"][0]["waveform"][1], 0.2434);
        assert_eq!(RadioPlaybackQueueRequest::default().limit, 5);
    }

    #[test]
    fn styled_radio_station_library_request_keeps_sources_and_account_explicit() {
        let mut request = StyledRadioStationLibraryRequest::new(vec![0, 1, 2], 25);
        request.account = Some("radio-user".to_owned());

        let value = serde_json::to_value(request).expect("serialize styled radio library request");
        assert_eq!(value["sources"][0], 0);
        assert_eq!(value["sources"][1], 1);
        assert_eq!(value["sources"][2], 2);
        assert_eq!(value["limit"], 25);
        assert_eq!(value["offset"], 0);
        assert_eq!(value["account"], "radio-user");
    }

    #[test]
    fn radio_station_constructor_keeps_reference_fields_consistent() {
        let reference = ResourceRef::new(Platform::Netease, "362").expect("valid reference");
        let mut station = RadioStation::new(reference.clone(), "金山区广播电视台综合广播");
        station.region = Some("上海".to_owned());
        station.subscribed = Some(false);

        assert_eq!(station.resource_ref, reference);
        assert_eq!(station.platform, Platform::Netease);
        assert_eq!(station.id, "362");
        assert_eq!(station.region.as_deref(), Some("上海"));
        assert_eq!(station.subscribed, Some(false));
    }

    #[test]
    fn radio_station_list_request_keeps_filter_and_cursor_ids_opaque() {
        let mut request = RadioStationListRequest::new(20);
        request.offset = 100;
        request.category_id = Some("music:featured".to_owned());
        request.region_id = Some("region:network".to_owned());
        request.cursor = Some(RadioStationCursor {
            id: "station:172".to_owned(),
            score: 1542,
        });
        request.account = Some("radio-user".to_owned());

        let value = serde_json::to_value(request).expect("serialize radio station list request");
        assert_eq!(value["limit"], 20);
        assert_eq!(value["offset"], 100);
        assert_eq!(value["category_id"], "music:featured");
        assert_eq!(value["region_id"], "region:network");
        assert_eq!(value["cursor"]["id"], "station:172");
        assert_eq!(value["cursor"]["score"], 1542);
        assert_eq!(value["account"], "radio-user");
    }

    #[test]
    fn podcast_and_episode_keep_show_audio_and_stream_identity_distinct() {
        let podcast_ref =
            ResourceRef::new(Platform::Netease, "336355127").expect("valid podcast reference");
        let episode_ref =
            ResourceRef::new(Platform::Netease, "1367665101").expect("valid episode reference");
        let audio_ref =
            ResourceRef::new(Platform::Netease, "478446370").expect("valid audio reference");
        let mut podcast = Podcast::new(podcast_ref.clone(), "代码时间");
        podcast.price = Some(Money {
            amount: 12.9,
            currency: "CNY".to_owned(),
        });
        let mut episode = PodcastEpisode::new(episode_ref.clone(), "一期节目");
        episode.podcast_ref = Some(podcast_ref.clone());
        episode.audio = Some(Track::new(audio_ref.clone(), "一期节目"));

        assert_eq!(podcast.resource_ref, podcast_ref);
        let podcast_value = serde_json::to_value(podcast).expect("serialize podcast");
        assert_eq!(podcast_value["price"]["amount"], 12.9);
        assert_eq!(podcast_value["price"]["currency"], "CNY");
        assert_eq!(episode.resource_ref, episode_ref);
        assert_eq!(
            episode.audio.as_ref().map(|audio| &audio.resource_ref),
            Some(&audio_ref)
        );
        let value = serde_json::to_value(episode).expect("serialize podcast episode");
        assert_eq!(value["ref"], "netease:1367665101");
        assert_eq!(value["podcast_ref"], "netease:336355127");
        assert_eq!(value["audio"]["ref"], "netease:478446370");
    }

    #[test]
    fn podcast_catalog_contract_keeps_discovery_modes_and_category_ids_explicit() {
        let category = PodcastCategory {
            id: "2001".to_owned(),
            name: "创作与翻唱".to_owned(),
            icon_url: Some("https://example.test/category.png".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(category).expect("serialize podcast category");
        assert_eq!(value["id"], "2001");
        assert_eq!(value["icon_url"], "https://example.test/category.png");

        let taxonomy = PodcastTaxonomy {
            categories: vec![serde_json::from_value(value).expect("deserialize category")],
            extensions: Extensions::new(),
        };
        assert_eq!(taxonomy.categories.len(), 1);

        let mut taxonomy_request = PodcastTaxonomyRequest::new(PodcastTaxonomyKind::NonHot);
        taxonomy_request.account = Some("spoken-word".to_owned());
        let value =
            serde_json::to_value(taxonomy_request).expect("serialize podcast taxonomy request");
        assert_eq!(value["kind"], "non_hot");
        assert_eq!(value["account"], "spoken-word");

        let recommendations = PodcastCategoryRecommendations {
            sections: vec![PodcastCategoryRecommendation {
                category: PodcastCategory {
                    id: "3".to_owned(),
                    name: "情感".to_owned(),
                    icon_url: None,
                    extensions: Extensions::new(),
                },
                podcasts: vec![Podcast::new(
                    ResourceRef::new(Platform::Netease, "526564706")
                        .expect("valid podcast reference"),
                    "伴听FM",
                )],
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(recommendations)
            .expect("serialize podcast category recommendations");
        assert_eq!(value["sections"][0]["category"]["id"], "3");
        assert_eq!(
            value["sections"][0]["podcasts"][0]["ref"],
            "netease:526564706"
        );

        let mut request = PodcastListRequest::new(PodcastCatalog::CategoryHot, 30, 60);
        request.category_id = Some("2001".to_owned());
        request.page = Some(2);
        request.account = Some("spoken-word".to_owned());
        let value = serde_json::to_value(request).expect("serialize podcast list request");
        assert_eq!(value["catalog"], "category_hot");
        assert_eq!(value["category_id"], "2001");
        assert_eq!(value["limit"], 30);
        assert_eq!(value["offset"], 60);
        assert_eq!(value["page"], 2);
        assert_eq!(value["account"], "spoken-word");

        let newest = PodcastListRequest::new(PodcastCatalog::CategoryNewest, 10, 20);
        let value = serde_json::to_value(newest).expect("serialize newest podcast request");
        assert_eq!(value["catalog"], "category_newest");
    }

    #[test]
    fn podcast_episode_list_defaults_to_newest_first_without_hiding_account() {
        let mut request = PodcastEpisodeListRequest::new(30, 60);
        request.account = Some("spoken-word".to_owned());

        assert_eq!(request.limit, 30);
        assert_eq!(request.offset, 60);
        assert!(!request.ascending);
        assert_eq!(request.account.as_deref(), Some("spoken-word"));
    }

    #[test]
    fn podcast_episode_order_keeps_list_episode_and_position_identity_distinct() {
        let podcast_ref =
            ResourceRef::new(Platform::Netease, "336355127").expect("podcast reference");
        let episode_ref =
            ResourceRef::new(Platform::Netease, "2058695201").expect("episode reference");
        let request = PodcastEpisodeOrderRequest {
            episode_ref: episode_ref.clone(),
            position: 4,
            limit: 20,
            offset: 40,
            account: Some("studio-user".to_owned()),
        };
        let value = serde_json::to_value(&request).expect("serialize podcast episode order");
        assert_eq!(value["episode_ref"], "netease:2058695201");
        assert_eq!(value["position"], 4);
        assert_eq!(value["limit"], 20);
        assert_eq!(value["offset"], 40);
        assert_eq!(value["account"], "studio-user");

        let result = PodcastEpisodeOrderResult {
            podcast_ref,
            episode_ref,
            position: request.position,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize podcast episode order result");
        assert_eq!(value["podcast_ref"], "netease:336355127");
        assert_eq!(value["episode_ref"], "netease:2058695201");
        assert_eq!(value["position"], 4);
    }

    #[test]
    fn podcast_episode_delete_keeps_ordered_cross_platform_identity_typed() {
        let refs = vec![
            ResourceRef::new(Platform::Netease, "2058695201").expect("first episode reference"),
            ResourceRef::new(Platform::Netease, "2058695202").expect("second episode reference"),
        ];
        let mut request = PodcastEpisodeDeleteRequest::new(refs.clone());
        request.account = Some("studio-user".to_owned());
        let value = serde_json::to_value(&request).expect("serialize podcast episode deletion");
        assert_eq!(
            value["episode_refs"],
            serde_json::json!(["netease:2058695201", "netease:2058695202"])
        );
        assert_eq!(value["account"], "studio-user");

        let result = PodcastEpisodeDeleteResult {
            episode_refs: refs,
            deleted: true,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize podcast episode delete result");
        assert_eq!(value["deleted"], true);
        assert_eq!(value["episode_refs"][0], "netease:2058695201");
    }

    #[test]
    fn podcast_episode_upload_redacts_audio_and_keeps_metadata_typed() {
        let request = PodcastEpisodeUploadRequest {
            filename: "一期节目.mp3".to_owned(),
            content_type: "audio/mpeg".to_owned(),
            data: b"private-audio-content".to_vec(),
            name: Some("第一期".to_owned()),
            cover: PodcastEpisodeCover::ImageId("109951168000000000".to_owned()),
            category_id: "3".to_owned(),
            second_category_id: "14".to_owned(),
            description: "节目介绍".to_owned(),
            privacy: true,
            publish_time_ms: 1_784_194_692_000,
            auto_publish: true,
            auto_publish_text: "新节目".to_owned(),
            order_no: 2,
            composed_track_refs: vec![
                ResourceRef::new(Platform::Netease, "1859245776")
                    .expect("composed track reference"),
            ],
            account: Some("studio-user".to_owned()),
        };
        let debug = format!("{request:?}");
        assert!(debug.contains("data_len: 21"));
        assert!(!debug.contains("private-audio-content"));

        let result = PodcastEpisodeUploadResult {
            podcast_ref: ResourceRef::new(Platform::Netease, "336355127")
                .expect("podcast reference"),
            episode_refs: vec![
                ResourceRef::new(Platform::Netease, "2058695201").expect("episode reference"),
            ],
            name: request.name.expect("upload name"),
            uploaded: true,
            publish_time_ms: request.publish_time_ms,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize podcast episode upload");
        assert_eq!(value["podcast_ref"], "netease:336355127");
        assert_eq!(value["episode_refs"][0], "netease:2058695201");
        assert_eq!(value["uploaded"], true);
        assert_eq!(value["publish_time_ms"], 1_784_194_692_000_u64);
    }

    #[test]
    fn podcast_workbench_search_keeps_every_filter_typed() {
        let mut request = PodcastEpisodeWorkbenchSearchRequest::new(200, 400);
        request.query = Some("一期".to_owned());
        request.display_status = Some(PodcastEpisodeDisplayStatus::SchedulePublish);
        request.visibility = Some(PodcastEpisodeVisibility::Private);
        request.fee_type = Some(PodcastEpisodeFeeFilter::Paid);
        request.podcast_id = Some("336355127".to_owned());
        request.account = Some("studio-user".to_owned());

        let value = serde_json::to_value(request).expect("serialize workbench search request");
        assert_eq!(value["query"], "一期");
        assert_eq!(value["display_status"], "schedule_publish");
        assert_eq!(value["visibility"], "private");
        assert_eq!(value["fee_type"], "paid");
        assert_eq!(value["podcast_id"], "336355127");
        assert_eq!(value["limit"], 200);
        assert_eq!(value["offset"], 400);
        assert_eq!(value["account"], "studio-user");
    }

    #[test]
    fn podcast_chart_keeps_rank_movement_and_podcast_identity_explicit() {
        let mut request = PodcastChartRequest::new(PodcastChartKind::Paid, 30, 0);
        request.account = Some("spoken-word".to_owned());
        let podcast = Podcast::new(
            ResourceRef::new(Platform::Netease, "1490425014").expect("valid podcast reference"),
            "猫平安逆袭传奇",
        );
        let entry = PodcastChartEntry {
            rank: 1,
            previous_rank: Some(-1),
            score: Some(193_200),
            podcast,
            extensions: Extensions::new(),
        };

        let request_value = serde_json::to_value(request).expect("serialize chart request");
        assert_eq!(request_value["kind"], "paid");
        assert_eq!(request_value["account"], "spoken-word");
        let entry_value = serde_json::to_value(entry).expect("serialize chart entry");
        assert_eq!(entry_value["rank"], 1);
        assert_eq!(entry_value["previous_rank"], -1);
        assert_eq!(entry_value["score"], 193_200);
        assert_eq!(entry_value["podcast"]["ref"], "netease:1490425014");
    }

    #[test]
    fn podcast_creator_chart_keeps_rank_followers_and_user_identity_explicit() {
        let mut request =
            PodcastCreatorChartRequest::new(PodcastCreatorChartKind::Trending24Hours, 30, 0);
        request.account = Some("spoken-word".to_owned());
        let creator_ref =
            ResourceRef::new(Platform::Netease, "287921940").expect("valid creator reference");
        let entry = PodcastCreatorChartEntry {
            rank: 1,
            previous_rank: Some(7),
            score: Some(1_339_233),
            follower_count: Some(76_488),
            creator: User {
                platform: Platform::Netease,
                id: "287921940".to_owned(),
                resource_ref: creator_ref,
                name: "开心锤锤".to_owned(),
                avatar_url: Some("https://example.test/avatar.jpg".to_owned()),
                signature: None,
                followed: None,
                mutual: None,
                extensions: Extensions::new(),
            },
            extensions: Extensions::new(),
        };

        let request_value = serde_json::to_value(request).expect("serialize chart request");
        assert_eq!(request_value["kind"], "trending24_hours");
        assert_eq!(request_value["account"], "spoken-word");
        let entry_value = serde_json::to_value(entry).expect("serialize chart entry");
        assert_eq!(entry_value["rank"], 1);
        assert_eq!(entry_value["previous_rank"], 7);
        assert_eq!(entry_value["score"], 1_339_233);
        assert_eq!(entry_value["follower_count"], 76_488);
        assert_eq!(entry_value["creator"]["ref"], "netease:287921940");
    }

    #[test]
    fn podcast_episode_chart_keeps_rank_movement_and_episode_identity_explicit() {
        let mut request =
            PodcastEpisodeChartRequest::new(PodcastEpisodeChartKind::Trending24Hours, 30, 0);
        request.account = Some("spoken-word".to_owned());
        let episode = PodcastEpisode::new(
            ResourceRef::new(Platform::Netease, "3724712156").expect("valid episode reference"),
            "贪生Pass",
        );
        let entry = PodcastEpisodeChartEntry {
            rank: 1,
            previous_rank: Some(-1),
            score: Some(302_820),
            episode,
            extensions: Extensions::new(),
        };

        let request_value = serde_json::to_value(request).expect("serialize chart request");
        assert_eq!(request_value["kind"], "trending24_hours");
        assert_eq!(request_value["account"], "spoken-word");
        let entry_value = serde_json::to_value(entry).expect("serialize chart entry");
        assert_eq!(entry_value["rank"], 1);
        assert_eq!(entry_value["previous_rank"], -1);
        assert_eq!(entry_value["score"], 302_820);
        assert_eq!(entry_value["episode"]["ref"], "netease:3724712156");
    }

    #[test]
    fn podcast_episode_recommendations_keep_source_category_and_page_controls_distinct() {
        let mut request = PodcastEpisodeRecommendationRequest::new(
            PodcastEpisodeRecommendationSource::Category,
            10,
            20,
        );
        request.category_id = Some("2".to_owned());
        request.account = Some("spoken-word".to_owned());

        let value = serde_json::to_value(request).expect("serialize episode recommendation");
        assert_eq!(value["source"], "category");
        assert_eq!(value["category_id"], "2");
        assert_eq!(value["limit"], 10);
        assert_eq!(value["offset"], 20);
        assert_eq!(value["account"], "spoken-word");
        assert_eq!(
            PodcastEpisodeRecommendationSource::default(),
            PodcastEpisodeRecommendationSource::Personalized
        );
    }

    #[test]
    fn podcast_episode_playback_history_keeps_episode_time_and_device_explicit() {
        let entry = PodcastEpisodePlaybackHistoryEntry {
            episode: PodcastEpisode::new(
                ResourceRef::new(Platform::Netease, "2059302984").expect("valid episode reference"),
                "叽叽 - 静悄悄",
            ),
            played_at: Some("2024-01-01T00:00:00Z".to_owned()),
            device: Some(PlaybackDevice {
                operating_system: Some("android".to_owned()),
                name: Some("Android".to_owned()),
                icon_url: Some("https://example.test/android.png".to_owned()),
                extensions: Extensions::new(),
            }),
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(entry).expect("serialize episode playback history");
        assert_eq!(value["episode"]["ref"], "netease:2059302984");
        assert_eq!(value["played_at"], "2024-01-01T00:00:00Z");
        assert_eq!(value["device"]["operating_system"], "android");
        assert_eq!(value["device"]["name"], "Android");
    }

    #[test]
    fn audio_recognition_keeps_track_and_match_offset_typed() {
        let request = AudioRecognitionRequest {
            fingerprint: "encoded-fingerprint".to_owned(),
            duration_seconds: 6,
            account: None,
        };
        assert_eq!(request.duration_seconds, 6);

        let recognition = AudioRecognition {
            matches: vec![AudioRecognitionMatch {
                track: Track::new(
                    ResourceRef::new(Platform::Netease, "185809").expect("valid track reference"),
                    "晴天",
                ),
                start_time_ms: Some(1_500),
                extensions: Extensions::new(),
            }],
            query_id: Some("query-1".to_owned()),
            no_match_reason: None,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(recognition).expect("serialize audio recognition");
        assert_eq!(value["matches"][0]["track"]["ref"], "netease:185809");
        assert_eq!(value["matches"][0]["start_time_ms"], 1_500);
        assert_eq!(value["query_id"], "query-1");
    }

    #[test]
    fn multi_match_preserves_section_order_and_resource_types() {
        let result = SearchMultiMatch {
            query: "海阔天空".to_owned(),
            requested_kind: SearchKind::Track,
            sections: vec![SearchMultiMatchSection {
                section: "artist".to_owned(),
                kind: Some(SearchKind::Artist),
                items: vec![SearchItem::Artist(Artist {
                    resource_ref: ResourceRef::new(Platform::Netease, "11127")
                        .expect("valid artist reference"),
                    platform: Platform::Netease,
                    id: "11127".to_owned(),
                    name: "Beyond".to_owned(),
                    aliases: Vec::new(),
                    description: String::new(),
                    biography_sections: Vec::new(),
                    avatar_url: None,
                    cover_url: None,
                    album_count: None,
                    track_count: None,
                    mv_count: None,
                    video_count: None,
                    identities: Vec::new(),
                    extensions: Extensions::new(),
                })],
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(result).expect("serialize multi-match search");
        assert_eq!(value["query"], "海阔天空");
        assert_eq!(value["requested_kind"], "track");
        assert_eq!(value["sections"][0]["section"], "artist");
        assert_eq!(value["sections"][0]["kind"], "artist");
        assert_eq!(value["sections"][0]["items"][0]["type"], "artist");
        assert_eq!(
            value["sections"][0]["items"][0]["data"]["ref"],
            "netease:11127"
        );
    }

    #[test]
    fn local_track_match_keeps_milliseconds_checksum_and_candidates_stable() {
        let request = LocalTrackMatchRequest {
            title: "富士山下".to_owned(),
            album: String::new(),
            artist: "陈奕迅".to_owned(),
            duration_ms: 259_210,
            md5: "bd708d006912a09d827f02e754cf8e56".to_owned(),
            account: Some("default".to_owned()),
        };
        assert_eq!(request.duration_ms, 259_210);

        let result = LocalTrackMatchResult {
            md5: request.md5,
            matches: vec![Track::new(
                ResourceRef::new(Platform::Netease, "65766").expect("valid track reference"),
                "富士山下",
            )],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize local track match");
        assert_eq!(value["md5"], "bd708d006912a09d827f02e754cf8e56");
        assert_eq!(value["matches"][0]["ref"], "netease:65766");
    }

    #[test]
    fn membership_summary_keeps_unknown_status_fields_nullable() {
        let summary = MembershipSummary {
            user_ref: Some(
                ResourceRef::new(Platform::Netease, "32953014").expect("valid user reference"),
            ),
            level: Some(7),
            active: None,
            annual_count: Some(-1),
            expires_at: None,
            icon_url: Some("https://example.test/vip.png".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(summary).expect("serialize membership summary");
        assert_eq!(value["user_ref"], "netease:32953014");
        assert_eq!(value["level"], 7);
        assert!(value["active"].is_null());
        assert_eq!(value["annual_count"], -1);
        assert!(value["expires_at"].is_null());
    }

    #[test]
    fn personal_fm_and_dislike_contracts_keep_mode_and_track_identity_explicit() {
        let recommendations = RecommendationRequest {
            limit: 10,
            offset: 0,
            account: Some("default".to_owned()),
            refresh: false,
            source: RecommendationSource::Personalized,
            area_id: Some(7),
        };
        let value =
            serde_json::to_value(recommendations).expect("serialize recommendation request");
        assert_eq!(value["source"], "personalized");
        assert_eq!(value["area_id"], 7);
        assert_eq!(
            serde_json::to_value(RecommendationSource::NewReleases)
                .expect("serialize new release recommendation source"),
            serde_json::json!("new_releases")
        );
        assert_eq!(
            serde_json::to_value(RecommendationSource::Radar)
                .expect("serialize radar recommendation source"),
            serde_json::json!("radar")
        );

        let videos = VideoRecommendationRequest {
            kind: VideoRecommendationKind::Exclusive,
            view: VideoRecommendationView::Catalog,
            limit: 60,
            offset: 120,
            account: Some("default".to_owned()),
        };
        let value = serde_json::to_value(videos).expect("serialize video recommendation request");
        assert_eq!(value["kind"], "exclusive");
        assert_eq!(value["view"], "catalog");
        assert_eq!(value["offset"], 120);

        let request = PersonalFmRequest {
            variant: PersonalFmVariant::Mode,
            mode: Some("SCENE_RCMD".to_owned()),
            sub_mode: Some("FOCUS".to_owned()),
            limit: 3,
            account: Some("default".to_owned()),
        };
        let value = serde_json::to_value(request).expect("serialize personal FM request");
        assert_eq!(value["variant"], "mode");
        assert_eq!(value["mode"], "SCENE_RCMD");
        assert_eq!(value["sub_mode"], "FOCUS");

        let result = RecommendationDislikeResult {
            track_ref: ResourceRef::new(Platform::Netease, "347230")
                .expect("valid track reference"),
            applied: true,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize dislike result");
        assert_eq!(value["track_ref"], "netease:347230");
        assert_eq!(value["applied"], true);

        let list = AccountDislikeList {
            platform: Platform::Qq,
            kind: AccountDislikeKind::Style,
            items: vec![AccountDislikeEntry {
                platform: Platform::Qq,
                kind: AccountDislikeKind::Style,
                id: "123".to_owned(),
                name: "摇滚".to_owned(),
                image_url: None,
                added_at: Some("2024-01-01T00:00:00Z".to_owned()),
                extensions: Extensions::new(),
            }],
            page: 2,
            next_page: Some(3),
            next_cursor: Some(123),
            token: Some("opaque-page-token".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize account dislike list");
        assert_eq!(value["platform"], "qq");
        assert_eq!(value["kind"], "style");
        assert_eq!(value["items"][0]["id"], "123");
        assert_eq!(value["items"][0]["kind"], "style");
        assert_eq!(value["next_page"], 3);
        assert_eq!(value["next_cursor"], 123);

        let mutation = AccountDislikeMutationResult {
            platform: Platform::Qq,
            kind: AccountDislikeKind::Artist,
            action: AccountDislikeMutationAction::Add,
            ids: vec!["4558".to_owned(), "6452".to_owned()],
            applied: true,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(mutation).expect("serialize account dislike mutation");
        assert_eq!(value["platform"], "qq");
        assert_eq!(value["kind"], "artist");
        assert_eq!(value["action"], "add");
        assert_eq!(value["ids"], serde_json::json!(["4558", "6452"]));
        assert_eq!(value["applied"], true);
    }

    #[test]
    fn anti_cheat_tokens_serialize_for_the_api_but_are_redacted_from_debug_output() {
        let token = AntiCheatToken {
            version: AntiCheatTokenVersion::V2,
            token: "temporary-secret-token".to_owned(),
            registered: true,
            refreshed: false,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(&token).expect("serialize anti-cheat token");
        assert_eq!(value["version"], "v2");
        assert_eq!(value["token"], "temporary-secret-token");
        assert_eq!(value["registered"], true);
        let debug = format!("{token:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains("temporary-secret-token"));
    }

    #[test]
    fn anonymous_sessions_serialize_for_compatibility_but_redact_debug_output() {
        let session = AnonymousSession {
            device_id: "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123".to_owned(),
            cookie: "MUSIC_A=anonymous-secret".to_owned(),
            registered: true,
            refreshed: false,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(&session).expect("serialize anonymous session");
        assert_eq!(value["cookie"], "MUSIC_A=anonymous-secret");
        assert_eq!(value["registered"], true);
        let debug = format!("{session:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains("anonymous-secret"));
    }

    #[test]
    fn listening_rights_ads_keep_the_request_uid_and_opaque_platform_payload() {
        let catalog = ListeningRightsAdCatalog {
            request_uid: Some("req-1".to_owned()),
            ads: vec![ListeningRightsAd {
                id: "400002_0".to_owned(),
                request_uid: Some("req-1".to_owned()),
                extensions: Extensions::from([("raw".to_owned(), serde_json::json!({"id": 1}))]),
            }],
            message: None,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(catalog).expect("serialize listening-rights ads");
        assert_eq!(value["request_uid"], "req-1");
        assert_eq!(value["ads"][0]["id"], "400002_0");
        assert_eq!(value["ads"][0]["extensions"]["raw"]["id"], 1);
    }

    #[test]
    fn listening_rights_gain_keeps_reference_timestamps_and_optional_status_explicit() {
        let request = ListeningRightsGainRequest {
            request_uid: Some("req-1".to_owned()),
            exposure_time: Some(ListeningRightsTimestamp::Reference(
                "1784194692000".to_owned(),
            )),
            click_time: Some(ListeningRightsTimestamp::Milliseconds(1_784_194_692_001)),
            app_info: Some(serde_json::json!({"package": "music"})),
            ..ListeningRightsGainRequest::default()
        };
        let request = serde_json::to_value(request).expect("serialize listening-rights gain");
        assert_eq!(request["creative_type"], 2);
        assert_eq!(request["exposure_time"], "1784194692000");
        assert_eq!(request["click_time"], 1_784_194_692_001_u64);
        assert_eq!(request["type_ids"], serde_json::json!(["400002_0"]));

        let result = ListeningRightsGainResult {
            request_uid: Some("req-1".to_owned()),
            granted: None,
            platform_code: Some(200),
            message: None,
            extensions: Extensions::new(),
        };
        let result = serde_json::to_value(result).expect("serialize listening-rights result");
        assert!(result["granted"].is_null());
        assert_eq!(result["platform_code"], 200);
    }

    #[test]
    fn listening_rights_status_keeps_milliseconds_and_nested_entries_typed() {
        let status = ListeningRightsStatus {
            status: "ACTIVE".to_owned(),
            remaining_ms: 1_800_000,
            ends_at_ms: Some(1_784_196_492_000),
            covers_today: true,
            upper_limit_reached: false,
            card_type: Some(2),
            title: Some("免费听".to_owned()),
            action: None,
            rule: None,
            offer: Some(ListeningRightsOffer {
                amount: Some(30),
                unit: Some("分钟".to_owned()),
                top_left_title: None,
                top_right_description: None,
                action: Some(ListeningRightsAction {
                    title: Some("领取".to_owned()),
                    url: Some("orpheus://free-listen".to_owned()),
                }),
            }),
            membership: Some(ListeningRightsMembershipContent::Text(
                "普通会员".to_owned(),
            )),
            reward: None,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(status).expect("serialize listening-rights status");
        assert_eq!(value["remaining_ms"], 1_800_000);
        assert_eq!(value["ends_at_ms"], 1_784_196_492_000_u64);
        assert_eq!(value["offer"]["amount"], 30);
        assert_eq!(value["offer"]["action"]["title"], "领取");
        assert_eq!(value["membership"]["type"], "text");
        assert_eq!(value["membership"]["data"], "普通会员");
    }

    #[test]
    fn stream_contract_preserves_modern_quality_tiers_variants_and_batch_failures() {
        assert_eq!(
            serde_json::to_value(StreamVariant::SingAlong).unwrap(),
            "sing_along"
        );
        assert_eq!(
            serde_json::from_value::<StreamVariant>(serde_json::json!("sing_along")).unwrap(),
            StreamVariant::SingAlong
        );
        for (quality, name) in [
            (Quality::Higher, "higher"),
            (Quality::High, "high"),
            (Quality::Dtsx, "dtsx"),
            (Quality::Surround, "surround"),
            (Quality::Spatial, "spatial"),
            (Quality::Dolby, "dolby"),
            (Quality::Master, "master"),
            (Quality::Vinyl, "vinyl"),
        ] {
            assert_eq!(
                serde_json::to_value(quality).expect("serialize quality"),
                name
            );
        }

        let request = StreamRequest {
            quality: Quality::Spatial,
            variant: StreamVariant::Modern,
            bitrate: Some(999_000),
            immersive_type: Some(ImmersiveAudioType::Ste),
            account: Some("vip".to_owned()),
        };
        let value = serde_json::to_value(request).expect("serialize stream request");
        assert_eq!(value["quality"], "spatial");
        assert_eq!(value["variant"], "modern");
        assert_eq!(value["bitrate"], 999_000);
        assert_eq!(value["immersive_type"], "ste");

        let resolve = ResolveRequest {
            variant: StreamVariant::Legacy,
            ..ResolveRequest::default()
        };
        let value = serde_json::to_value(resolve).expect("serialize resolve request");
        assert_eq!(value["variant"], "legacy");

        let outcome = StreamOutcome {
            track_ref: ResourceRef::new(Platform::Netease, "1969519579")
                .expect("valid track reference"),
            status: ResolutionStatus::PermissionDenied,
            stream: None,
            error_code: Some(crate::ErrorCode::PermissionDenied),
            error: Some("not playable".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(StreamBatch {
            outcomes: vec![outcome],
            extensions: Extensions::new(),
        })
        .expect("serialize stream batch");
        assert_eq!(value["outcomes"][0]["track_ref"], "netease:1969519579");
        assert_eq!(value["outcomes"][0]["status"], "permission_denied");
        assert_eq!(value["outcomes"][0]["error_code"], "permission_denied");
        assert!(value["outcomes"][0]["stream"].is_null());
    }

    #[test]
    fn download_contract_keeps_unavailable_results_and_exact_quality_explicit() {
        let download = MediaDownload {
            track_ref: ResourceRef::new(Platform::Netease, "2709812973")
                .expect("valid download track reference"),
            platform: Platform::Netease,
            available: false,
            url: None,
            headers: BTreeMap::new(),
            expires_at: None,
            format: None,
            codec: None,
            bitrate: Some(0),
            size: Some(0),
            duration_ms: Some(0),
            requested_quality: Quality::Spatial,
            actual_quality: Quality::Auto,
            platform_code: Some(-110),
            fee: Some(0),
            message: None,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(download).expect("serialize media download");
        assert_eq!(value["ref"], "netease:2709812973");
        assert_eq!(value["available"], false);
        assert!(value["url"].is_null());
        assert_eq!(value["requested_quality"], "spatial");
        assert_eq!(value["actual_quality"], "auto");
        assert_eq!(value["platform_code"], -110);
    }

    #[test]
    fn audio_file_access_keeps_exact_specs_tokens_and_per_item_failures_typed() {
        let reference = ResourceRef::new(Platform::Qq, "003w2xz20QlUZt").expect("reference");
        let request = AudioFileRequest {
            items: vec![AudioFileRequestItem {
                track_ref: reference.clone(),
                spec: Some("encrypted_ogg_640".to_owned()),
                song_type: Some(1),
                media_id: Some("003w2xz20QlUZt".to_owned()),
            }],
            default_spec: Some("encrypted_flac".to_owned()),
            account: Some("green-vip".to_owned()),
        };
        assert_eq!(request.items[0].track_ref, reference);
        assert_eq!(request.account.as_deref(), Some("green-vip"));

        let batch = AudioFileBatch {
            expires_in_seconds: 80_400,
            files: vec![AudioFileAccess {
                track_ref: reference,
                spec: "encrypted_ogg_640".to_owned(),
                filename: "O8M1003w2xz20QlUZt.mgg".to_owned(),
                relative_url: Some("O8M1file.mgg?vkey=temporary".to_owned()),
                access_token: Some("temporary".to_owned()),
                decryption_key: Some("decrypt-temporary".to_owned()),
                available: true,
                encrypted: true,
                format: "mgg".to_owned(),
                codec: "ogg".to_owned(),
                bitrate: Some(640_000),
                quality: Some(Quality::Lossless),
                platform_code: 0,
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(batch).expect("serialize audio files");
        assert_eq!(value["files"][0]["ref"], "qq:003w2xz20QlUZt");
        assert_eq!(value["files"][0]["quality"], "lossless");
        assert_eq!(value["files"][0]["encrypted"], true);
        assert_eq!(value["expires_in_seconds"], 80_400);
    }

    #[test]
    fn image_upload_request_redacts_binary_data_and_result_is_stable() {
        let request = ImageUploadRequest {
            filename: "avatar.png".to_owned(),
            content_type: "image/png".to_owned(),
            data: b"private-image-data".to_vec(),
            image_size: Some(300),
            crop_x: Some(0),
            crop_y: Some(0),
            account: Some("default".to_owned()),
        };
        let debug = format!("{request:?}");
        assert!(debug.contains("data_len: 18"));
        assert!(!debug.contains("private-image-data"));

        let result = ImageUploadResult {
            url: Some("https://example.test/avatar.png".to_owned()),
            image_id: Some("109951168000000000".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize image upload result");
        assert_eq!(value["url"], "https://example.test/avatar.png");
        assert_eq!(value["image_id"], "109951168000000000");
    }

    #[test]
    fn cloud_upload_models_redact_bytes_and_direct_upload_credentials() {
        let request = CloudUploadRequest {
            filename: "反方向的钟.flac".to_owned(),
            content_type: "audio/flac".to_owned(),
            data: b"private-audio-content".to_vec(),
            bitrate: CloudUploadRequest::DEFAULT_BITRATE,
            song_name: None,
            artist: None,
            album: None,
            account: Some("default".to_owned()),
        };
        let debug = format!("{request:?}");
        assert!(debug.contains("data_len: 21"));
        assert!(!debug.contains("private-audio-content"));

        let ticket_request = CloudUploadTicketRequest::new(
            "d02b8ab79d91c01167ba31e349fe5275",
            50_412_168,
            "最伟大的作品.flac",
        );
        assert_eq!(ticket_request.bitrate, 999_000);

        let ticket = CloudUploadTicket {
            upload_required: true,
            provisional_track_id: Some("123".to_owned()),
            resource_id: "resource-1".to_owned(),
            upload_method: "POST".to_owned(),
            upload_url: "https://upload.example.test/object".to_owned(),
            upload_headers: BTreeMap::from([
                ("Content-MD5".to_owned(), ticket_request.md5.clone()),
                ("x-nos-token".to_owned(), "secret-upload-token".to_owned()),
            ]),
            extensions: Extensions::new(),
        };
        let debug = format!("{ticket:?}");
        assert!(debug.contains("x-nos-token"));
        assert!(!debug.contains("secret-upload-token"));
        let value = serde_json::to_value(ticket).expect("serialize upload ticket");
        assert_eq!(value["upload_method"], "POST");
        assert_eq!(
            value["upload_headers"]["x-nos-token"],
            "secret-upload-token"
        );
    }

    #[test]
    fn cloud_library_contract_keeps_file_track_and_batch_semantics_distinct() {
        let cloud_ref =
            ResourceRef::new(Platform::Netease, "19723756").expect("cloud track reference");
        let matched_ref =
            ResourceRef::new(Platform::Netease, "185809").expect("matched track reference");
        let cloud_track = CloudTrack {
            cloud_track_ref: cloud_ref.clone(),
            track: Track::new(cloud_ref.clone(), "反方向的钟"),
            filename: Some("反方向的钟.flac".to_owned()),
            file_size: Some(50_412_168),
            file_type: Some("flac".to_owned()),
            bitrate: Some(1_652_000),
            md5: Some("d02b8ab79d91c01167ba31e349fe5275".to_owned()),
            added_at: Some("2026-07-17T00:00:00Z".to_owned()),
            matched_track_ref: Some(matched_ref.clone()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(&cloud_track).expect("serialize cloud track");
        assert_eq!(value["ref"], "netease:19723756");
        assert_eq!(value["track"]["ref"], "netease:19723756");
        assert_eq!(value["matched_track_ref"], "netease:185809");
        assert_eq!(value["bitrate"], 1_652_000);

        let references = vec![cloud_ref.clone(), cloud_ref.clone(), matched_ref];
        let mut detail = CloudTrackDetailRequest::new(references.clone());
        detail.account = Some("locker".to_owned());
        assert_eq!(detail.track_refs, references);
        assert_eq!(detail.account.as_deref(), Some("locker"));

        let delete = CloudTrackDeleteRequest::new(detail.track_refs.clone());
        let result = CloudTrackDeleteResult {
            track_refs: delete.track_refs,
            deleted: true,
            extensions: Extensions::new(),
        };
        assert_eq!(result.track_refs.len(), 3);
        assert_eq!(result.track_refs[0], result.track_refs[1]);
        assert!(result.deleted);
    }

    #[test]
    fn banner_keeps_client_and_target_semantics_typed() {
        let mut request = BannerListRequest::new(BannerClient::Pc);
        request.catalog = BannerCatalog::Podcast;
        assert_eq!(
            serde_json::to_value(request.catalog).expect("serialize banner catalog"),
            serde_json::json!("podcast")
        );
        assert_eq!(
            serde_json::to_value(request.client).expect("serialize banner client"),
            "pc"
        );

        let banner = Banner {
            id: Some("4862548".to_owned()),
            title: Some("播客精选".to_owned()),
            image_url: "https://example.test/banner.jpg".to_owned(),
            target_ref: Some(
                ResourceRef::new(Platform::Netease, "3402163617").expect("valid target reference"),
            ),
            target_kind: BannerTargetKind::PodcastEpisode,
            url: Some("orpheus://program/3402163617".to_owned()),
            exclusive: Some(false),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(banner).expect("serialize banner");
        assert_eq!(value["target_ref"], "netease:3402163617");
        assert_eq!(value["target_kind"], "podcast_episode");
        assert_eq!(value["title"], "播客精选");
    }

    #[test]
    fn digital_album_chart_request_uses_public_api_defaults() {
        let request = DigitalAlbumChartRequest::new(20, 0);

        assert_eq!(request.period, DigitalAlbumChartPeriod::Daily);
        assert_eq!(request.kind, DigitalAlbumChartKind::Album);
        assert_eq!(request.year, None);
        assert_eq!(
            serde_json::to_value(request.period).expect("serialize period"),
            "daily"
        );
        assert_eq!(
            serde_json::to_value(request.kind).expect("serialize kind"),
            "album"
        );
    }

    #[test]
    fn chart_contract_preserves_catalog_variants_and_rank_snapshots() {
        let request = ChartCatalogRequest::new(ChartCatalogView::Modern);
        assert_eq!(request.view, ChartCatalogView::Modern);
        assert_eq!(request.account, None);

        let tracks = ChartTrackListRequest::new(10, 20);
        assert_eq!(tracks.limit, 10);
        assert_eq!(tracks.offset, 20);
        assert!(tracks.include_tags);
        assert_eq!(tracks.account, None);

        let chart = Chart {
            resource_ref: Some(
                ResourceRef::new(Platform::Netease, "19723756").expect("valid chart reference"),
            ),
            platform: Platform::Netease,
            id: Some("19723756".to_owned()),
            name: "飙升榜".to_owned(),
            description: "每天热度上升最快的歌曲".to_owned(),
            cover_url: Some("https://example.test/chart.jpg".to_owned()),
            update_frequency: Some("每天更新".to_owned()),
            updated_at_ms: Some(1_784_170_805_374),
            track_count: Some(100),
            play_count: None,
            subscribed: None,
            playable: Some(true),
            target_kind: Some("playlist".to_owned()),
            target_url: None,
            previews: vec![ChartTrackPreview {
                rank: Some(1),
                previous_rank: Some(5),
                rank_change: Some(4),
                track_ref: Some(
                    ResourceRef::new(Platform::Netease, "3404238777")
                        .expect("valid track reference"),
                ),
                name: "周旋".to_owned(),
                byline: Some("王以太/艾热 AIR".to_owned()),
                cover_url: None,
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let catalog = ChartCatalog {
            platform: Platform::Netease,
            view: ChartCatalogView::Modern,
            groups: vec![ChartGroup {
                code: Some("OFFICIAL".to_owned()),
                name: "官方榜".to_owned(),
                display_type: Some("HORIZONTAL".to_owned()),
                target_url: None,
                charts: vec![chart],
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(catalog).expect("serialize chart catalog");
        assert_eq!(value["view"], "modern");
        assert_eq!(value["groups"][0]["code"], "OFFICIAL");
        assert_eq!(value["groups"][0]["charts"][0]["ref"], "netease:19723756");
        assert_eq!(
            value["groups"][0]["charts"][0]["previews"][0]["rank_change"],
            4
        );
    }

    #[test]
    fn artist_chart_contract_keeps_area_and_previous_rank_explicit() {
        let request = ArtistChartRequest::new(ArtistChartArea::Western);
        assert_eq!(request.area, ArtistChartArea::Western);
        assert_eq!(
            serde_json::to_value(request.area).expect("serialize artist chart area"),
            "western"
        );

        let artist = Artist {
            resource_ref: ResourceRef::new(Platform::Netease, "3684")
                .expect("valid artist reference"),
            platform: Platform::Netease,
            id: "3684".to_owned(),
            name: "林俊杰".to_owned(),
            aliases: vec!["JJ Lin".to_owned()],
            description: String::new(),
            biography_sections: Vec::new(),
            avatar_url: None,
            cover_url: None,
            album_count: Some(73),
            track_count: Some(598),
            mv_count: None,
            video_count: None,
            identities: Vec::new(),
            extensions: Extensions::new(),
        };
        let chart = ArtistChart {
            platform: Platform::Netease,
            area: ArtistChartArea::Western,
            updated_at_ms: Some(1_784_170_805_374),
            entries: vec![ArtistChartEntry {
                rank: 1,
                previous_rank: Some(3),
                rank_change: Some(2),
                score: Some(63_562_038),
                artist,
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(chart).expect("serialize artist chart");
        assert_eq!(value["area"], "western");
        assert_eq!(value["entries"][0]["previous_rank"], 3);
        assert_eq!(value["entries"][0]["artist"]["ref"], "netease:3684");
    }

    #[test]
    fn dimension_chart_snapshot_keeps_dimension_and_rank_semantics() {
        let request = DimensionChartRequest::new("CITY_SONG_CHART", "110000", "CITY");
        assert_eq!(request.chart_code, "CITY_SONG_CHART");
        assert_eq!(request.target_id, "110000");
        assert_eq!(request.target_type, "CITY");

        let chart_ref = ResourceRef::new(Platform::Netease, "CITY_SONG_CHART#110000@CITY#")
            .expect("valid chart reference");
        let snapshot = DimensionChartTrackSnapshot {
            chart_ref,
            chart_code: "CITY_SONG_CHART".to_owned(),
            target_id: "110000".to_owned(),
            target_type: "CITY".to_owned(),
            entries: vec![DimensionChartTrackEntry {
                rank: 1,
                previous_rank: Some(4),
                rank_change: Some(3),
                track: Track::new(
                    ResourceRef::new(Platform::Netease, "210049").expect("valid track reference"),
                    "布拉格广场",
                ),
                reason: Some("本周热度上升".to_owned()),
                reason_id: Some("city-popular".to_owned()),
                score: None,
                ratio: None,
                collected: Some(false),
                extensions: Extensions::new(),
            }],
            period_label: Some("本周".to_owned()),
            groups: BTreeMap::from([("CITY".to_owned(), "城市".to_owned())]),
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(snapshot).expect("serialize chart snapshot");
        assert_eq!(value["chart_ref"], "netease:CITY_SONG_CHART#110000@CITY#");
        assert_eq!(value["entries"][0]["previous_rank"], 4);
        assert_eq!(value["entries"][0]["rank_change"], 3);
        assert_eq!(value["entries"][0]["track"]["ref"], "netease:210049");
    }

    #[test]
    fn subscription_result_serializes_the_resource_reference() {
        let result = SubscriptionResult {
            resource_ref: ResourceRef::new(Platform::Netease, "32311")
                .expect("valid album reference"),
            subscribed: true,
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(result).expect("serialize subscription result");
        assert_eq!(value["resource_ref"], "netease:32311");
        assert_eq!(value["subscribed"], true);
    }

    #[test]
    fn track_availability_separates_requested_and_actual_bitrate() {
        let request = TrackAvailabilityRequest::default();
        assert_eq!(request.bitrate, 999_000);

        let availability = TrackAvailability {
            track_ref: ResourceRef::new(Platform::Netease, "1969519579")
                .expect("valid track reference"),
            playable: true,
            requested_bitrate: request.bitrate,
            actual_bitrate: Some(320_000),
            platform_code: Some(200),
            message: "ok".to_owned(),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(availability).expect("serialize track availability");
        assert_eq!(value["track_ref"], "netease:1969519579");
        assert_eq!(value["playable"], true);
        assert_eq!(value["requested_bitrate"], 999_000);
        assert_eq!(value["actual_bitrate"], 320_000);
    }

    #[test]
    fn artist_serializes_stable_identity_and_biography_fields() {
        let artist = Artist {
            resource_ref: ResourceRef::new(Platform::Netease, "6452")
                .expect("valid artist reference"),
            platform: Platform::Netease,
            id: "6452".to_owned(),
            name: "周杰伦".to_owned(),
            aliases: vec!["Jay Chou".to_owned(), "周董".to_owned()],
            description: "歌手、词曲作者与制作人。".to_owned(),
            biography_sections: vec![ArtistBiographySection {
                title: "人物简介".to_owned(),
                text: "跨平台统一歌手传记。".to_owned(),
            }],
            avatar_url: Some("https://example.test/avatar.jpg".to_owned()),
            cover_url: Some("https://example.test/cover.jpg".to_owned()),
            album_count: Some(44),
            track_count: Some(568),
            mv_count: Some(9),
            video_count: Some(8),
            identities: vec!["作曲".to_owned()],
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(&artist).expect("serialize artist");
        assert_eq!(value["ref"], "netease:6452");
        assert_eq!(value["platform"], "netease");
        assert_eq!(value["biography_sections"][0]["title"], "人物简介");
        assert_eq!(value["track_count"], 568);

        let overview = ArtistOverview {
            artist,
            featured_tracks: vec![Track::new(
                ResourceRef::new(Platform::Netease, "210049").expect("valid track reference"),
                "布拉格广场",
            )],
            has_more_tracks: true,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(overview).expect("serialize artist overview");
        assert_eq!(value["artist"]["ref"], "netease:6452");
        assert_eq!(value["featured_tracks"][0]["ref"], "netease:210049");
        assert_eq!(value["has_more_tracks"], true);
    }

    #[test]
    fn artist_list_request_uses_cross_platform_filter_defaults() {
        let request = ArtistListRequest::new(30, 0);

        assert_eq!(request.category, ArtistCategory::All);
        assert_eq!(request.area, ArtistArea::All);
        assert_eq!(request.genre, ArtistGenre::All);
        assert_eq!(request.initial, None);
        assert_eq!(
            serde_json::to_value(ArtistCategory::Group).expect("serialize artist category"),
            "group"
        );
        assert_eq!(
            serde_json::to_value(ArtistArea::Western).expect("serialize artist area"),
            "western"
        );
        assert_eq!(
            serde_json::to_value(ArtistArea::HongKongTaiwan)
                .expect("serialize split Chinese artist area"),
            "hong_kong_taiwan"
        );
        assert_eq!(
            serde_json::to_value(ArtistArea::JapaneseKorean)
                .expect("serialize combined Japanese/Korean artist area"),
            "japanese_korean"
        );
        assert_eq!(
            serde_json::to_value(ArtistGenre::RAndB).expect("serialize artist genre"),
            "r_and_b"
        );

        let mut catalog = ArtistCatalogRequest::new();
        catalog.area = ArtistArea::HongKongTaiwan;
        catalog.category = ArtistCategory::Female;
        catalog.genre = ArtistGenre::Pop;
        catalog.account = Some("collector".to_owned());
        let value = serde_json::to_value(catalog).expect("serialize artist catalog request");
        assert_eq!(value["area"], "hong_kong_taiwan");
        assert_eq!(value["category"], "female");
        assert_eq!(value["genre"], "pop");
        assert_eq!(value["account"], "collector");

        let filter = ArtistCatalogFilterOption {
            id: "200".to_owned(),
            name: "华语".to_owned(),
            extensions: Extensions::from([("selected".to_owned(), serde_json::json!(true))]),
        };
        let value = serde_json::to_value(filter).expect("serialize artist catalog filter");
        assert_eq!(value["id"], "200");
        assert_eq!(value["name"], "华语");
        assert_eq!(value["extensions"]["selected"], true);
    }

    #[test]
    fn artist_homepage_tabs_keep_kind_page_resources_and_dynamic_introduction_distinct() {
        let mut request = ArtistHomepageTabRequest::new(ArtistHomepageTabKind::Composer, 2, 10);
        request.account = Some("green-vip".to_owned());
        let value = serde_json::to_value(&request).expect("serialize artist homepage tab request");
        assert_eq!(value["kind"], "composer");
        assert_eq!(value["page"], 2);
        assert_eq!(value["limit"], 10);
        assert_eq!(value["account"], "green-vip");

        let tab = ArtistHomepageTab {
            artist_ref: ResourceRef::new(Platform::Qq, "0025NhlN2yWrP4")
                .expect("valid QQ artist reference"),
            kind: ArtistHomepageTabKind::Wiki,
            tab_id: "wiki".to_owned(),
            page: 1,
            limit: 10,
            has_more: false,
            next_page: None,
            need_show: Some(false),
            order: 0,
            tabs: vec![ArtistHomepageTabMetadata {
                id: "wiki".to_owned(),
                name: "百科".to_owned(),
                title: "艺人百科".to_owned(),
                extensions: Extensions::new(),
            }],
            introduction: vec![ArtistHomepageIntroduction {
                item_type: 2,
                titles: vec!["简介".to_owned()],
                texts: vec!["歌手、词曲作者与制作人。".to_owned()],
                extensions: Extensions::new(),
            }],
            tracks: Vec::new(),
            albums: Vec::new(),
            videos: Vec::new(),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(tab).expect("serialize artist homepage tab");
        assert_eq!(value["artist_ref"], "qq:0025NhlN2yWrP4");
        assert_eq!(value["kind"], "wiki");
        assert_eq!(value["introduction"][0]["item_type"], 2);
        assert_eq!(value["introduction"][0]["titles"][0], "简介");
        assert_eq!(value["next_page"], Value::Null);
    }

    #[test]
    fn similar_artist_contract_keeps_source_limit_and_results_distinct() {
        let mut request = SimilarArtistRequest::new(10);
        request.account = Some("green-vip".to_owned());
        let request = serde_json::to_value(request).expect("serialize similar artist request");
        assert_eq!(request["limit"], 10);
        assert_eq!(request["account"], "green-vip");

        let list = SimilarArtistList {
            artist_ref: ResourceRef::new(Platform::Qq, "0025NhlN2yWrP4")
                .expect("valid source artist reference"),
            requested_limit: 10,
            artists: Vec::new(),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize similar artist list");
        assert_eq!(value["artist_ref"], "qq:0025NhlN2yWrP4");
        assert_eq!(value["requested_limit"], 10);
        assert_eq!(value["artists"], Value::Array(Vec::new()));
    }

    #[test]
    fn similar_track_contract_keeps_direct_and_audience_sections_distinct() {
        let mut request = SimilarTrackRequest::new(15);
        request.account = Some("green-vip".to_owned());
        let value = serde_json::to_value(&request).expect("serialize similar track request");
        assert_eq!(value["limit_per_section"], 15);
        assert_eq!(value["account"], "green-vip");

        let list = SimilarTrackList {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid source track reference"),
            requested_limit_per_section: 15,
            sections: vec![
                SimilarTrackSection {
                    kind: SimilarTrackSectionKind::Direct,
                    title_template: None,
                    title_content: None,
                    tracks: vec![Track::new(
                        ResourceRef::new(Platform::Qq, "0017ahqa0NvuNU")
                            .expect("valid direct similar track reference"),
                        "直接相似",
                    )],
                    extensions: Extensions::new(),
                },
                SimilarTrackSection {
                    kind: SimilarTrackSectionKind::Audience,
                    title_template: Some("听「{String}」的也在听".to_owned()),
                    title_content: Some("周杰伦".to_owned()),
                    tracks: Vec::new(),
                    extensions: Extensions::new(),
                },
            ],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize similar track list");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["sections"][0]["kind"], "direct");
        assert_eq!(value["sections"][0]["tracks"][0]["name"], "直接相似");
        assert_eq!(value["sections"][1]["kind"], "audience");
        assert_eq!(
            value["sections"][1]["title_template"],
            "听「{String}」的也在听"
        );
    }

    #[test]
    fn track_label_contract_keeps_platform_taxonomy_and_optional_display_fields_distinct() {
        let list = TrackLabelList {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid source track reference"),
            labels: vec![
                TrackLabel {
                    id: "0".to_owned(),
                    text: Some("传唱TOP100".to_owned()),
                    icon_url: None,
                    action_url: Some("https://y.qq.com/toplist".to_owned()),
                    platform_type: Some("0".to_owned()),
                    platform_category: Some("8".to_owned()),
                    extensions: Extensions::new(),
                },
                TrackLabel {
                    id: "2400".to_owned(),
                    text: None,
                    icon_url: Some("https://y.qq.com/icon.png".to_owned()),
                    action_url: None,
                    platform_type: Some("24".to_owned()),
                    platform_category: Some("3".to_owned()),
                    extensions: Extensions::new(),
                },
            ],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize track label list");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["labels"][0]["id"], "0");
        assert_eq!(value["labels"][0]["platform_category"], "8");
        assert_eq!(value["labels"][1]["text"], Value::Null);
        assert_eq!(value["labels"][1]["icon_url"], "https://y.qq.com/icon.png");
    }

    #[test]
    fn related_playlist_contract_keeps_sections_and_batch_cursor_distinct() {
        let mut request = RelatedPlaylistRequest::new();
        request.previous_ids = vec!["101".to_owned(), "102".to_owned()];
        request.account = Some("green-vip".to_owned());
        let value = serde_json::to_value(&request).expect("serialize related playlist request");
        assert_eq!(value["previous_ids"], serde_json::json!(["101", "102"]));
        assert_eq!(value["account"], "green-vip");

        let playlist = |id: &str, name: &str| Playlist {
            resource_ref: ResourceRef::new(Platform::Qq, id)
                .expect("valid related playlist reference"),
            platform: Platform::Qq,
            id: id.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            cover_url: None,
            creator: None,
            track_count: None,
            tags: Vec::new(),
            subscribed: None,
            created_at: None,
            updated_at: None,
            extensions: Extensions::new(),
        };
        let list = RelatedPlaylistList {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid source track reference"),
            sections: vec![
                RelatedPlaylistSection {
                    kind: RelatedPlaylistSectionKind::Direct,
                    title_template: None,
                    title_content: None,
                    playlists: vec![playlist("201", "直接推荐")],
                    extensions: Extensions::new(),
                },
                RelatedPlaylistSection {
                    kind: RelatedPlaylistSectionKind::Audience,
                    title_template: Some("喜欢「{String}」的人也爱它们".to_owned()),
                    title_content: Some("晴天".to_owned()),
                    playlists: vec![playlist("301", "听众也爱")],
                    extensions: Extensions::new(),
                },
            ],
            next_ids: Some(vec!["201".to_owned()]),
            has_more: true,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize related playlist list");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["sections"][0]["kind"], "direct");
        assert_eq!(value["sections"][1]["kind"], "audience");
        assert_eq!(value["next_ids"], serde_json::json!(["201"]));
        assert_eq!(value["has_more"], true);
    }

    #[test]
    fn track_version_contract_keeps_source_and_ordered_tracks_distinct() {
        let source =
            ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV").expect("valid source track reference");
        let list = TrackVersionList {
            track_ref: source,
            tracks: vec![
                Track::new(
                    ResourceRef::new(Platform::Qq, "001version00001")
                        .expect("valid first version reference"),
                    "晴天 (现场版)",
                ),
                Track::new(
                    ResourceRef::new(Platform::Qq, "001version00002")
                        .expect("valid second version reference"),
                    "晴天 (重制版)",
                ),
            ],
            extensions: Extensions::from([("result_count".to_owned(), serde_json::json!(2))]),
        };
        let value = serde_json::to_value(list).expect("serialize track version list");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["tracks"][0]["ref"], "qq:001version00001");
        assert_eq!(value["tracks"][1]["ref"], "qq:001version00002");
        assert_eq!(value["extensions"]["result_count"], 2);
    }

    #[test]
    fn track_favorite_count_keeps_numeric_and_display_values_distinct() {
        let count = TrackFavoriteCount {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid favorite count track reference"),
            count: 12_345_678,
            display_text: Some("1234.5万".to_owned()),
            extensions: Extensions::from([("numeric_id".to_owned(), serde_json::json!(97773))]),
        };
        let value = serde_json::to_value(count).expect("serialize track favorite count");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["count"], 12_345_678);
        assert_eq!(value["display_text"], "1234.5万");
        assert_eq!(value["extensions"]["numeric_id"], 97_773);
    }

    #[test]
    fn track_credit_contract_keeps_roles_people_and_summary_typed() {
        let credits = TrackCredits {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid credited track reference"),
            groups: vec![TrackCreditGroup {
                title: "制作人".to_owned(),
                platform_type: 1,
                credits: vec![TrackCredit {
                    name: "周杰伦".to_owned(),
                    artist_ref: Some(
                        ResourceRef::new(Platform::Qq, "0025NhlN2yWrP4")
                            .expect("valid credited artist reference"),
                    ),
                    avatar_url: Some("https://y.qq.com/producer.jpg".to_owned()),
                    action_url: Some("qqmusic://artist/0025NhlN2yWrP4".to_owned()),
                    followed: Some(false),
                    platform_type: 2,
                    extensions: Extensions::new(),
                }],
                extensions: Extensions::new(),
            }],
            summary: Some("完整制作班底".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(credits).expect("serialize track credits");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["groups"][0]["title"], "制作人");
        assert_eq!(value["groups"][0]["credits"][0]["name"], "周杰伦");
        assert_eq!(
            value["groups"][0]["credits"][0]["artist_ref"],
            "qq:0025NhlN2yWrP4"
        );
        assert_eq!(value["summary"], "完整制作班底");
    }

    #[test]
    fn sheet_music_list_keeps_source_files_metadata_and_totals_typed() {
        let sheet = SheetMusic {
            sheet_ref: ResourceRef::new(Platform::Qq, "sheet:score-mid")
                .expect("valid sheet reference"),
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid sheet track reference"),
            source: SheetMusicSource::Ai,
            name: "晴天吉他谱".to_owned(),
            image_urls: vec!["https://y.qq.com/page.jpg".to_owned()],
            version: Some("原版".to_owned()),
            tonality: 1,
            alternate_tonality: 2,
            score_type: -473,
            score_type_text: Some("AI 吉他谱".to_owned()),
            uploader: None,
            view_count: 12_345,
            author: Some("周杰伦".to_owned()),
            composer: Some("周杰伦".to_owned()),
            lyricist: Some("徐若瑄".to_owned()),
            singer: Some("周杰伦".to_owned()),
            performer: None,
            subtitle: None,
            detail_url: Some("https://y.qq.com/sheet/score-mid".to_owned()),
            album_url: None,
            instrument_type: 1,
            instrument_text: Some("吉他".to_owned()),
            cover_url: None,
            difficulty: Some("中等".to_owned()),
            file_url: Some("https://y.qq.com/sheet/score-mid.json".to_owned()),
            extensions: Extensions::new(),
        };
        let list = SheetMusicList {
            track_ref: ResourceRef::new(Platform::Qq, "97773")
                .expect("valid requested track reference"),
            source: SheetMusicSource::Ai,
            sheets: vec![sheet],
            totals: BTreeMap::from([("-473".to_owned(), 1)]),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize sheet music list");
        assert_eq!(value["track_ref"], "qq:97773");
        assert_eq!(value["source"], "ai");
        assert_eq!(value["sheets"][0]["sheet_ref"], "qq:sheet:score-mid");
        assert_eq!(value["sheets"][0]["score_type"], -473);
        assert_eq!(value["sheets"][0]["view_count"], 12_345);
        assert_eq!(value["totals"]["-473"], 1);
    }

    #[test]
    fn sheet_music_availability_keeps_each_source_and_format_independent() {
        let availability = SheetMusicAvailability {
            track_ref: ResourceRef::new(Platform::Qq, "0039MnYb0qxYhV")
                .expect("valid sheet music track reference"),
            available: true,
            ai_generated: false,
            additional_catalog: true,
            tablature: false,
            standard_notation: true,
            external_catalog: false,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(availability).expect("serialize sheet music availability");
        assert_eq!(value["track_ref"], "qq:0039MnYb0qxYhV");
        assert_eq!(value["available"], true);
        assert_eq!(value["ai_generated"], false);
        assert_eq!(value["additional_catalog"], true);
        assert_eq!(value["tablature"], false);
        assert_eq!(value["standard_notation"], true);
        assert_eq!(value["external_catalog"], false);
    }

    #[test]
    fn video_serializes_reusable_creator_and_media_metadata() {
        let video = Video {
            resource_ref: ResourceRef::new(Platform::Netease, "22695250")
                .expect("valid video reference"),
            platform: Platform::Netease,
            id: "22695250".to_owned(),
            title: "任性 (5525 Live版)".to_owned(),
            creators: vec![CreatorSummary {
                resource_ref: Some(
                    ResourceRef::new(Platform::Netease, "6452").expect("valid creator reference"),
                ),
                name: "周杰伦".to_owned(),
                avatar_url: None,
            }],
            description: String::new(),
            cover_url: Some("https://example.test/cover.jpg".to_owned()),
            duration_ms: Some(266_000),
            published_at: Some("2025-02-23".to_owned()),
            play_count: Some(100_726),
            subscribed: Some(false),
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(video).expect("serialize video");
        assert_eq!(value["ref"], "netease:22695250");
        assert_eq!(value["creators"][0]["ref"], "netease:6452");
        assert_eq!(value["duration_ms"], 266_000);
        assert_eq!(value["subscribed"], false);
    }

    #[test]
    fn video_detail_stats_and_stream_contracts_keep_mv_semantics_explicit() {
        let reference =
            ResourceRef::new(Platform::Netease, "22695250").expect("valid video reference");
        let detail_request = VideoDetailRequest::new(VideoResourceKind::Mv);
        assert_eq!(detail_request.kind, VideoResourceKind::Mv);

        let part_request = VideoPartListRequest::new(VideoResourceKind::Video, 30, 0);
        assert_eq!(part_request.kind, VideoResourceKind::Video);
        let part = VideoPart {
            resource_ref: ResourceRef::new(Platform::Bilibili, "cid:146044693")
                .expect("valid video part reference"),
            video_ref: ResourceRef::new(Platform::Bilibili, "bvid:BV117411r7R1")
                .expect("valid parent video reference"),
            platform: Platform::Bilibili,
            id: "cid:146044693".to_owned(),
            page: 1,
            title: "正片".to_owned(),
            duration_ms: Some(212_000),
            width: Some(1920),
            height: Some(1080),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(&part).expect("serialize video part");
        assert_eq!(value["ref"], "bilibili:cid:146044693");
        assert_eq!(value["video_ref"], "bilibili:bvid:BV117411r7R1");
        assert_eq!(value["page"], 1);

        let subtitle_request = VideoSubtitleRequest::new(VideoResourceKind::Video, "cid:146044693");
        assert_eq!(subtitle_request.part_id, "cid:146044693");
        let subtitle = VideoSubtitle {
            resource_ref: ResourceRef::new(Platform::Bilibili, "subtitle:13643112644608002")
                .expect("valid subtitle reference"),
            video_ref: part.video_ref.clone(),
            part_ref: part.resource_ref.clone(),
            platform: Platform::Bilibili,
            id: "subtitle:13643112644608002".to_owned(),
            language: "zh-Hans".to_owned(),
            label: "中文（简体）".to_owned(),
            format: "bilibili_json".to_owned(),
            locked: Some(true),
            extensions: Extensions::new(),
        };
        let list = VideoSubtitleList {
            video_ref: part.video_ref.clone(),
            part_ref: part.resource_ref.clone(),
            platform: Platform::Bilibili,
            requires_login: false,
            can_submit: Some(true),
            default_language: Some("zh-CN".to_owned()),
            default_language_label: Some("中文（中国）".to_owned()),
            items: vec![subtitle],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize subtitle list");
        assert_eq!(value["part_ref"], "bilibili:cid:146044693");
        assert_eq!(
            value["items"][0]["ref"],
            "bilibili:subtitle:13643112644608002"
        );
        assert_eq!(value["items"][0]["language"], "zh-Hans");

        let document = VideoSubtitleDocument {
            subtitle: VideoSubtitle {
                resource_ref: ResourceRef::new(Platform::Bilibili, "subtitle:13643112644608002")
                    .expect("valid subtitle reference"),
                video_ref: part.video_ref.clone(),
                part_ref: part.resource_ref.clone(),
                platform: Platform::Bilibili,
                id: "subtitle:13643112644608002".to_owned(),
                language: "zh-Hans".to_owned(),
                label: "中文（简体）".to_owned(),
                format: "bilibili_json".to_owned(),
                locked: Some(true),
                extensions: Extensions::new(),
            },
            source_language: Some("zh".to_owned()),
            source_type: Some("AIsubtitle".to_owned()),
            source_version: Some("v1.7.0.4".to_owned()),
            style: VideoSubtitleStyle {
                font_size: Some(0.4),
                font_color: Some("#FFFFFF".to_owned()),
                background_alpha: Some(0.5),
                background_color: Some("#9C27B0".to_owned()),
                stroke: Some("none".to_owned()),
                extensions: Extensions::new(),
            },
            cues: vec![VideoSubtitleCue {
                index: 0,
                id: Some("1".to_owned()),
                start_ms: 12_180,
                end_ms: 18_180,
                text: "♪ 字幕正文 ♪".to_owned(),
                position: Some(2),
                music_confidence: Some(0.9999),
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(document).expect("serialize subtitle document");
        assert_eq!(
            value["subtitle"]["ref"],
            "bilibili:subtitle:13643112644608002"
        );
        assert_eq!(value["source_type"], "AIsubtitle");
        assert_eq!(value["style"]["background_alpha"], 0.5);
        assert_eq!(value["cues"][0]["start_ms"], 12_180);
        assert_eq!(value["cues"][0]["text"], "♪ 字幕正文 ♪");

        let manifest = VideoPlaybackManifest {
            video_ref: part.video_ref.clone(),
            part_ref: part.resource_ref.clone(),
            platform: Platform::Bilibili,
            duration_ms: 212_000,
            current_quality: 64,
            format: "flv720".to_owned(),
            accepted_formats: vec!["flv720".to_owned()],
            accepted_qualities: vec![64],
            formats: vec![VideoPlaybackFormat {
                quality: 64,
                format: "flv720".to_owned(),
                description: "720P 高清".to_owned(),
                display_description: "720P".to_owned(),
                superscript: None,
                codecs: vec!["avc1.64001F".to_owned()],
                extensions: Extensions::new(),
            }],
            video_codec_id: Some(7),
            seek_parameter: Some("start".to_owned()),
            seek_type: Some("offset".to_owned()),
            minimum_buffer_time: Some(1.5),
            video_tracks: vec![VideoPlaybackTrack {
                kind: VideoPlaybackTrackKind::Video,
                id: 64,
                url: "https://example.test/video.m4s".to_owned(),
                backup_urls: Vec::new(),
                bandwidth: 537_253,
                mime_type: "video/mp4".to_owned(),
                codecs: "avc1.64001F".to_owned(),
                width: Some(960),
                height: Some(540),
                frame_rate: Some("29.412".to_owned()),
                sample_aspect_ratio: Some("1:1".to_owned()),
                start_with_sap: Some(1),
                segment_base: Some(VideoPlaybackSegmentBase {
                    initialization: "0-994".to_owned(),
                    index_range: "995-2370".to_owned(),
                }),
                codec_id: Some(7),
                extensions: Extensions::new(),
            }],
            audio_tracks: Vec::new(),
            dolby_audio_tracks: Vec::new(),
            lossless_audio_tracks: Vec::new(),
            dolby_type: None,
            lossless_display: None,
            progressive_segments: Vec::new(),
            selected_audio_language: None,
            selected_production_type: None,
            languages: None,
            last_play_time_ms: None,
            last_play_part_ref: None,
            expires_at_epoch_seconds: Some(2_000_000_000),
            headers: BTreeMap::from([(
                "Referer".to_owned(),
                "https://www.bilibili.com/video/BV117411r7R1".to_owned(),
            )]),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(manifest).expect("serialize playback manifest");
        assert_eq!(value["part_ref"], "bilibili:cid:146044693");
        assert_eq!(value["video_tracks"][0]["kind"], "video");
        assert_eq!(value["video_tracks"][0]["id"], 64);
        assert_eq!(
            value["video_tracks"][0]["segment_base"]["index_range"],
            "995-2370"
        );

        let mut audio_request =
            VideoAudioStreamRequest::new(VideoResourceKind::Video, Quality::Hires);
        audio_request.part_id = Some("cid:146044693".to_owned());
        audio_request.codec = Some("flac".to_owned());
        audio_request.audio_language = Some("zh-CN".to_owned());
        audio_request.account = Some("listener".to_owned());
        assert_eq!(audio_request.quality, Quality::Hires);
        assert_eq!(audio_request.part_id.as_deref(), Some("cid:146044693"));

        let audio_stream = VideoAudioStream {
            video_ref: part.video_ref.clone(),
            part_ref: part.resource_ref.clone(),
            platform: Platform::Bilibili,
            available: true,
            url: Some("https://example.test/audio.m4s".to_owned()),
            backup_urls: vec!["https://backup.example.test/audio.m4s".to_owned()],
            headers: BTreeMap::from([(
                "Referer".to_owned(),
                "https://www.bilibili.com/video/BV117411r7R1".to_owned(),
            )]),
            expires_at_epoch_seconds: Some(2_000_000_000),
            mime_type: Some("audio/mp4".to_owned()),
            codec: Some("flac".to_owned()),
            bandwidth: Some(1_500_000),
            duration_ms: Some(212_000),
            requested_quality: Quality::Master,
            actual_quality: Some(Quality::Hires),
            tier: Some(VideoAudioTier::Lossless),
            platform_quality_id: Some(30_251),
            downgraded: true,
            message: Some("requested quality was unavailable".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(audio_stream).expect("serialize video audio stream");
        assert_eq!(value["video_ref"], "bilibili:bvid:BV117411r7R1");
        assert_eq!(value["part_ref"], "bilibili:cid:146044693");
        assert_eq!(value["requested_quality"], "master");
        assert_eq!(value["actual_quality"], "hires");
        assert_eq!(value["tier"], "lossless");
        assert_eq!(value["downgraded"], true);
        assert_eq!(value["platform_quality_id"], 30_251);

        let mut track_request =
            VideoTrackStreamRequest::new(VideoResourceKind::Video, VideoTrackQuality::Hdr);
        track_request.part_id = Some("cid:146044693".to_owned());
        track_request.codec = Some(VideoCodecFamily::Hevc);
        track_request.account = Some("viewer".to_owned());
        assert_eq!(track_request.quality, VideoTrackQuality::Hdr);
        assert_eq!(track_request.codec, Some(VideoCodecFamily::Hevc));
        for (quality, expected) in [
            (VideoTrackQuality::Auto, "auto"),
            (VideoTrackQuality::P144, "p144"),
            (VideoTrackQuality::P240, "p240"),
            (VideoTrackQuality::P360, "p360"),
            (VideoTrackQuality::P480, "p480"),
            (VideoTrackQuality::P720, "p720"),
            (VideoTrackQuality::P720HighFrameRate, "p720_high_frame_rate"),
            (VideoTrackQuality::P1080, "p1080"),
            (VideoTrackQuality::P1080HighBitrate, "p1080_high_bitrate"),
            (
                VideoTrackQuality::P1080HighFrameRate,
                "p1080_high_frame_rate",
            ),
            (VideoTrackQuality::P4k, "p4k"),
            (VideoTrackQuality::P8k, "p8k"),
            (VideoTrackQuality::AiEnhanced, "ai_enhanced"),
            (VideoTrackQuality::Hdr, "hdr"),
            (VideoTrackQuality::DolbyVision, "dolby_vision"),
            (VideoTrackQuality::HdrVivid, "hdr_vivid"),
        ] {
            assert_eq!(
                serde_json::to_value(quality).expect("serialize video track quality"),
                serde_json::json!(expected)
            );
        }

        let track_stream = VideoTrackStream {
            video_ref: part.video_ref.clone(),
            part_ref: part.resource_ref.clone(),
            platform: Platform::Bilibili,
            available: true,
            url: Some("https://example.test/video-hdr.m4s".to_owned()),
            backup_urls: vec!["https://backup.example.test/video-hdr.m4s".to_owned()],
            headers: BTreeMap::from([(
                "Referer".to_owned(),
                "https://www.bilibili.com/video/BV117411r7R1".to_owned(),
            )]),
            expires_at_epoch_seconds: Some(2_000_000_000),
            mime_type: Some("video/mp4".to_owned()),
            codec: Some("hev1.2.4.L153.B0".to_owned()),
            codec_family: Some(VideoCodecFamily::Hevc),
            bandwidth: Some(4_000_000),
            duration_ms: Some(212_000),
            requested_quality: VideoTrackQuality::DolbyVision,
            actual_quality: Some(VideoTrackQuality::Hdr),
            requested_codec: Some(VideoCodecFamily::Hevc),
            dynamic_range: Some(VideoDynamicRange::Hdr),
            platform_quality_id: Some(125),
            quality_format: Some(VideoPlaybackFormat {
                quality: 125,
                format: "dash".to_owned(),
                description: "HDR 真彩色".to_owned(),
                display_description: "HDR".to_owned(),
                superscript: None,
                codecs: vec!["hev1.2.4.L153.B0".to_owned()],
                extensions: Extensions::new(),
            }),
            width: Some(3840),
            height: Some(2160),
            frame_rate: Some("59.940".to_owned()),
            sample_aspect_ratio: Some("1:1".to_owned()),
            start_with_sap: Some(1),
            segment_base: Some(VideoPlaybackSegmentBase {
                initialization: "0-994".to_owned(),
                index_range: "995-2370".to_owned(),
            }),
            downgraded: true,
            message: Some("requested quality was unavailable".to_owned()),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(track_stream).expect("serialize video track stream");
        assert_eq!(value["requested_quality"], "dolby_vision");
        assert_eq!(value["actual_quality"], "hdr");
        assert_eq!(value["codec_family"], "hevc");
        assert_eq!(value["dynamic_range"], "hdr");
        assert_eq!(value["platform_quality_id"], 125);
        assert_eq!(value["quality_format"]["display_description"], "HDR");
        assert_eq!(value["segment_base"]["index_range"], "995-2370");

        let stream_request = VideoStreamRequest::new(
            VideoResourceKind::Mv,
            VideoStreamRequest::DEFAULT_RESOLUTION,
        );
        assert_eq!(stream_request.resolution, 1080);
        let stream = VideoStream {
            video_ref: reference.clone(),
            platform: Platform::Netease,
            available: true,
            url: Some("https://example.test/video.mp4".to_owned()),
            backup_urls: Vec::new(),
            headers: BTreeMap::new(),
            expires_at: None,
            format: Some("mp4".to_owned()),
            codec: None,
            width: None,
            height: Some(1080),
            size: Some(177_950_120),
            duration_ms: Some(266_000),
            source_range: None,
            requested_resolution: 1080,
            actual_resolution: Some(1080),
            platform_code: Some(200),
            fee: Some(0),
            message: None,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(stream).expect("serialize video stream");
        assert_eq!(value["video_ref"], "netease:22695250");
        assert_eq!(value["available"], true);
        assert_eq!(value["requested_resolution"], 1080);
        assert_eq!(value["actual_resolution"], 1080);

        let stats = VideoStats {
            video_ref: reference,
            kind: VideoResourceKind::Mv,
            liked: Some(false),
            favorited: None,
            coins_contributed: None,
            view_count: Some(12_345),
            danmaku_count: None,
            like_count: Some(4_662),
            coin_count: None,
            favorite_count: None,
            comment_count: Some(675),
            share_count: Some(1_399),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(stats).expect("serialize video stats");
        assert_eq!(value["kind"], "mv");
        assert_eq!(value["view_count"], 12_345);
        assert_eq!(value["like_count"], 4_662);
    }

    #[test]
    fn playlist_write_contracts_separate_metadata_tracks_and_account_order() {
        let mut create = PlaylistCreateRequest::new("跨平台收藏");
        create.visibility = PlaylistVisibility::Private;
        create.kind = PlaylistKind::Shared;
        create.account = Some("personal".to_owned());
        let value = serde_json::to_value(create).expect("serialize playlist create request");
        assert_eq!(value["name"], "跨平台收藏");
        assert_eq!(value["visibility"], "private");
        assert_eq!(value["kind"], "shared");

        let mut update = PlaylistUpdateRequest::new();
        update.description = Some(String::new());
        update.tags = Some(vec!["华语".to_owned(), "现场".to_owned()]);
        update.variant = PlaylistMetadataUpdateVariant::Individual;
        let value = serde_json::to_value(update).expect("serialize playlist update request");
        assert_eq!(value["description"], "");
        assert_eq!(value["tags"], serde_json::json!(["华语", "现场"]));
        assert_eq!(value["variant"], "individual");

        let playlist_ref =
            ResourceRef::new(Platform::Netease, "987654").expect("valid playlist reference");
        let track_refs = vec![
            ResourceRef::new(Platform::Netease, "185809").expect("valid track reference"),
            ResourceRef::new(Platform::Netease, "1974443814").expect("valid track reference"),
        ];
        let videos = PlaylistItemMutationRequest::new(track_refs.clone(), PlaylistItemKind::Video);
        let value = serde_json::to_value(videos).expect("serialize playlist item request");
        assert_eq!(
            value["item_refs"],
            serde_json::json!(["netease:185809", "netease:1974443814"])
        );
        assert_eq!(value["kind"], "video");

        let result = PlaylistItemMutationResult {
            playlist_ref: playlist_ref.clone(),
            item_refs: track_refs.clone(),
            kind: PlaylistItemKind::Track,
            action: PlaylistItemMutationAction::Add,
            snapshot_id: Some("snapshot-1".to_owned()),
            cloud_track_count: Some(0),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(result).expect("serialize playlist item result");
        assert_eq!(value["playlist_ref"], "netease:987654");
        assert_eq!(value["kind"], "track");
        assert_eq!(value["action"], "add");

        let track_order = PlaylistTrackOrderRequest {
            track_refs,
            account: Some("personal".to_owned()),
        };
        let value = serde_json::to_value(track_order).expect("serialize playlist track order");
        assert_eq!(value["track_refs"][0], "netease:185809");

        let order = PlaylistOrderRequest {
            playlist_refs: vec![playlist_ref],
            account: Some("personal".to_owned()),
        };
        let value = serde_json::to_value(order).expect("serialize playlist order request");
        assert_eq!(value["playlist_refs"][0], "netease:987654");

        let delete = PlaylistDeleteRequest {
            playlist_refs: vec![
                ResourceRef::new(Platform::Netease, "987654").expect("valid playlist reference"),
                ResourceRef::new(Platform::Netease, "987654")
                    .expect("duplicate playlist reference"),
            ],
            account: Some("personal".to_owned()),
        };
        let value = serde_json::to_value(delete).expect("serialize playlist delete request");
        assert_eq!(
            value["playlist_refs"],
            serde_json::json!(["netease:987654", "netease:987654"])
        );
    }

    #[test]
    fn uni_playlist_keeps_local_identity_counts_and_millisecond_timestamps_explicit() {
        let reference =
            ResourceRef::new(Platform::Uni, "pl_01abcdefghijklmnop").expect("valid Uni reference");
        let playlist = UniPlaylist::new(
            reference,
            "Cross-platform favorites",
            "Mixed sources in exact order",
            1_753_137_600_000,
        );
        let value = serde_json::to_value(playlist).expect("serialize Uni Playlist");
        assert_eq!(value["ref"], "uni:pl_01abcdefghijklmnop");
        assert_eq!(value["platform"], "uni");
        assert_eq!(value["item_count"], 0);
        assert_eq!(value["created_at_ms"], 1_753_137_600_000_u64);
        assert_eq!(value["updated_at_ms"], value["created_at_ms"]);

        let request = UniPlaylistCreateRequest::new("Imported favorites");
        assert!(request.description.is_empty());

        let input = UniPlaylistItemInput {
            resource_ref: ResourceRef::new(Platform::Netease, "185809")
                .expect("valid source reference"),
            kind: UniPlaylistItemKind::Track,
        };
        let request = UniPlaylistItemAddRequest {
            items: vec![input],
            accounts: BTreeMap::from([(Platform::Netease, "vip".to_owned())]),
        };
        let value = serde_json::to_value(request).expect("serialize Uni Playlist item request");
        assert_eq!(value["items"][0]["ref"], "netease:185809");
        assert_eq!(value["items"][0]["kind"], "track");
        assert_eq!(value["accounts"]["netease"], "vip");

        let import = UniPlaylistImportRequest {
            name: None,
            description: None,
            sources: vec![UniPlaylistImportSourceRequest {
                playlist_ref: ResourceRef::new(Platform::Bilibili, "3629748")
                    .expect("valid collection reference"),
                source_type: "season".to_owned(),
                account: None,
            }],
        };
        let value = serde_json::to_value(import).expect("serialize Uni Playlist import request");
        assert_eq!(value["sources"][0]["ref"], "bilibili:3629748");
        assert_eq!(value["sources"][0]["type"], "season");
        assert_eq!(
            serde_json::to_value(UniPlaylistItemKind::RadioStation)
                .expect("serialize radio station item kind"),
            "radio_station"
        );
    }

    #[test]
    fn artist_updates_request_keeps_account_and_timestamp_cursor_separate() {
        let mut request = ArtistUpdatesRequest::new(20);
        request.before_ms = Some(1_720_000_000_000);
        request.account = Some("personal".to_owned());

        let value = serde_json::to_value(request).expect("serialize artist updates request");
        assert_eq!(value["limit"], 20);
        assert_eq!(value["before_ms"], 1_720_000_000_000_u64);
        assert_eq!(value["account"], "personal");
    }

    #[test]
    fn artist_track_list_request_defaults_to_hot_order() {
        let mut request = ArtistTrackListRequest::new(100, 20);
        request.account = Some("personal".to_owned());

        assert_eq!(request.order, ArtistTrackOrder::Hot);
        let value = serde_json::to_value(request).expect("serialize artist track list request");
        assert_eq!(value["limit"], 100);
        assert_eq!(value["offset"], 20);
        assert_eq!(value["account"], "personal");
        assert_eq!(value["order"], "hot");
        assert_eq!(
            serde_json::to_value(ArtistTrackOrder::Time).expect("serialize artist track order"),
            "time"
        );
    }

    #[test]
    fn artist_works_request_and_update_keep_mixed_resources_typed() {
        let mut request = ArtistWorksRequest::new(10);
        request.before_ms = Some(1_720_000_000_000);
        request.first_request = false;
        request.account = Some("personal".to_owned());
        let request_value = serde_json::to_value(request).expect("serialize artist works request");
        assert_eq!(request_value["source_type"], 1);
        assert_eq!(request_value["first_request"], false);

        let update = ArtistWorkUpdate {
            source_type: 1,
            kind: ArtistWorkKind::Track,
            published_at: Some("2024-07-03".to_owned()),
            artist: Some(ArtistSummary {
                resource_ref: Some(
                    ResourceRef::new(Platform::Netease, "6452").expect("valid artist reference"),
                ),
                name: "周杰伦".to_owned(),
            }),
            title: Some("新专辑".to_owned()),
            cover_url: None,
            tracks: vec![Track::new(
                ResourceRef::new(Platform::Netease, "2099001").expect("valid track reference"),
                "新歌",
            )],
            videos: Vec::new(),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(update).expect("serialize artist work update");
        assert_eq!(value["kind"], "track");
        assert_eq!(value["tracks"][0]["ref"], "netease:2099001");
        assert_eq!(
            serde_json::to_value(ArtistWorkKind::Mixed).expect("serialize mixed artist work"),
            "mixed"
        );
    }

    #[test]
    fn artist_stats_keep_provider_categories_without_guessing_their_meaning() {
        let stats = ArtistStats {
            artist_ref: ResourceRef::new(Platform::Netease, "6452")
                .expect("valid artist reference"),
            followed: Some(false),
            follower_count: Some(13_704_928),
            video_counts: vec![ArtistContentCount {
                category: Some("0".to_owned()),
                count: 9,
                extensions: Extensions::new(),
            }],
            online_concert_count: Some(0),
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(stats).expect("serialize artist stats");
        assert_eq!(value["artist_ref"], "netease:6452");
        assert_eq!(value["followed"], false);
        assert_eq!(value["follower_count"], 13_704_928);
        assert_eq!(value["video_counts"][0]["category"], "0");
        assert_eq!(value["video_counts"][0]["count"], 9);
    }

    #[test]
    fn user_serializes_a_cross_platform_identity_and_relationship_state() {
        let user = User {
            resource_ref: ResourceRef::new(Platform::Netease, "6298206519")
                .expect("valid user reference"),
            platform: Platform::Netease,
            id: "6298206519".to_owned(),
            name: "轻手揍人丸".to_owned(),
            avatar_url: Some("https://example.test/avatar.jpg".to_owned()),
            signature: Some("111".to_owned()),
            followed: Some(false),
            mutual: Some(false),
            extensions: Extensions::new(),
        };

        let value = serde_json::to_value(user).expect("serialize user");
        assert_eq!(value["ref"], "netease:6298206519");
        assert_eq!(value["name"], "轻手揍人丸");
        assert_eq!(value["followed"], false);
        assert_eq!(value["mutual"], false);
    }

    #[test]
    fn catalog_search_items_keep_resource_types_and_opaque_platform_data_explicit() {
        let track = SearchItem::Track(Track::new(
            ResourceRef::new(Platform::Netease, "185809").expect("valid track reference"),
            "反方向的钟",
        ));
        let value = serde_json::to_value(track).expect("serialize typed search item");
        assert_eq!(value["type"], "track");
        assert_eq!(value["data"]["ref"], "netease:185809");

        let podcast = SearchItem::Podcast(Podcast::new(
            ResourceRef::new(Platform::Netease, "336355127").expect("valid podcast reference"),
            "代码时间",
        ));
        let value = serde_json::to_value(podcast).expect("serialize podcast search item");
        assert_eq!(value["type"], "podcast");
        assert_eq!(value["data"]["ref"], "netease:336355127");

        let episode = SearchItem::PodcastEpisode(Box::new(PodcastEpisode::new(
            ResourceRef::new(Platform::Netease, "34001").expect("valid podcast episode reference"),
            "声音节目",
        )));
        let value = serde_json::to_value(episode).expect("serialize podcast episode search item");
        assert_eq!(value["type"], "podcast_episode");
        assert_eq!(value["data"]["ref"], "netease:34001");

        let mut extensions = Extensions::new();
        extensions.insert(
            "response".to_owned(),
            serde_json::json!({ "resource": "voice" }),
        );
        let opaque = SearchItem::Opaque(SearchOpaqueItem {
            platform: Platform::Netease,
            kind: "voice".to_owned(),
            id: Some("34001".to_owned()),
            title: Some("声音节目".to_owned()),
            extensions,
        });
        let value = serde_json::to_value(opaque).expect("serialize opaque search item");
        assert_eq!(value["type"], "opaque");
        assert_eq!(value["data"]["platform"], "netease");
        assert_eq!(value["data"]["kind"], "voice");
        assert_eq!(value["data"]["extensions"]["response"]["resource"], "voice");
    }

    #[test]
    fn search_kinds_cover_unified_and_platform_specific_branches() {
        let kinds = [
            SearchKind::Track,
            SearchKind::Album,
            SearchKind::Artist,
            SearchKind::Playlist,
            SearchKind::User,
            SearchKind::Mv,
            SearchKind::Lyric,
            SearchKind::RadioStation,
            SearchKind::Podcast,
            SearchKind::Video,
            SearchKind::Mixed,
            SearchKind::Voice,
            SearchKind::Ringtone,
        ];
        let values = kinds
            .into_iter()
            .map(|kind| serde_json::to_value(kind).expect("serialize search kind"))
            .collect::<Vec<_>>();
        assert_eq!(
            values,
            vec![
                "track",
                "album",
                "artist",
                "playlist",
                "user",
                "mv",
                "lyric",
                "radio_station",
                "podcast",
                "video",
                "mixed",
                "voice",
                "ringtone",
            ]
        );
    }

    #[test]
    fn search_selectors_keep_protocol_type_name_and_id_typed() {
        let selector = SearchSelector {
            id: 4558,
            name: "默认".to_owned(),
            selector_type: 0,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(selector).expect("serialize search selector");
        assert_eq!(
            value,
            serde_json::json!({"id": 4558, "name": "默认", "type": 0})
        );
    }

    #[test]
    fn video_search_filters_keep_order_duration_and_category_typed() {
        let filters = VideoSearchFilters {
            order: VideoSearchOrder::MostPlayed,
            duration: VideoSearchDuration::TenToThirtyMinutes,
            category_id: Some("3".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(filters).expect("serialize video search filters"),
            serde_json::json!({
                "order": "most_played",
                "duration": "ten_to_thirty_minutes",
                "category_id": "3"
            })
        );

        let query = SearchQuery::tracks("反方向的钟", 30, 0);
        assert!(query.video_filters.is_none());
    }

    #[test]
    fn search_variants_keep_default_legacy_and_cloud_backends_explicit() {
        let values = [
            SearchVariant::Default,
            SearchVariant::Legacy,
            SearchVariant::Cloud,
        ]
        .into_iter()
        .map(|variant| serde_json::to_value(variant).expect("serialize search variant"))
        .collect::<Vec<_>>();
        assert_eq!(values, vec!["default", "legacy", "cloud"]);

        let query = SearchQuery::tracks("反方向的钟", 30, 0);
        assert_eq!(query.variant, SearchVariant::Default);
    }

    #[test]
    fn default_search_keywords_separate_query_and_display_text() {
        let prompt = SearchDefaultKeyword {
            keyword: "周旋".to_owned(),
            display_text: "🔥周旋 最近很火哦".to_owned(),
            kind: Some(SearchKind::Track),
            image_url: None,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(prompt).expect("serialize default search keyword");
        assert_eq!(value["keyword"], "周旋");
        assert_eq!(value["display_text"], "🔥周旋 最近很火哦");
        assert_eq!(value["kind"], "track");
        assert!(value["image_url"].is_null());
    }

    #[test]
    fn trending_searches_keep_rank_detail_and_optional_rich_fields_explicit() {
        let list = SearchTrendingList {
            detail: SearchTrendingDetail::Full,
            entries: vec![SearchTrendingEntry {
                rank: 1,
                keyword: "薛之谦".to_owned(),
                description: Some("热门搜索".to_owned()),
                score: Some(107_509),
                icon_type: Some(4),
                icon_url: Some("https://example.test/hot.png".to_owned()),
                target_url: None,
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize trending searches");
        assert_eq!(value["detail"], "full");
        assert_eq!(value["entries"][0]["rank"], 1);
        assert_eq!(value["entries"][0]["keyword"], "薛之谦");
        assert_eq!(value["entries"][0]["score"], 107_509);
        assert_eq!(value["entries"][0]["icon_type"], 4);
    }

    #[test]
    fn search_suggestions_keep_client_resources_and_recommendations_separate() {
        let list = SearchSuggestionList {
            query: "海阔天空".to_owned(),
            client: SearchSuggestionClient::Web,
            suggestions: vec![SearchSuggestion {
                keyword: "海阔天空".to_owned(),
                kind: Some(SearchKind::Track),
                display_text: None,
                icon_url: None,
                resource: Some(SearchItem::Track(Track::new(
                    ResourceRef::new(Platform::Netease, "1357375695")
                        .expect("valid suggestion track"),
                    "海阔天空",
                ))),
                extensions: Extensions::new(),
            }],
            recommendations: Vec::new(),
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(list).expect("serialize search suggestions");
        assert_eq!(value["client"], "web");
        assert_eq!(value["suggestions"][0]["kind"], "track");
        assert_eq!(value["suggestions"][0]["resource"]["type"], "track");
        assert_eq!(
            value["suggestions"][0]["resource"]["data"]["ref"],
            "netease:1357375695"
        );
        assert_eq!(value["recommendations"], serde_json::json!([]));
    }

    #[test]
    fn page_metadata_only_serializes_extensions_when_present() {
        let mut metadata = PageMeta {
            limit: 25,
            offset: 0,
            total: Some(2),
            next_offset: None,
            has_more: false,
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(&metadata).expect("serialize empty metadata");
        assert!(value.get("extensions").is_none());

        metadata
            .extensions
            .insert("paid_count".to_owned(), Value::from(1));
        let value = serde_json::to_value(metadata).expect("serialize extended metadata");
        assert_eq!(value["extensions"]["paid_count"], 1);
    }

    #[test]
    fn comment_mutations_keep_platform_target_and_action_explicit() {
        let target = CommentTarget::new(
            ResourceRef::new(Platform::Netease, "185809").expect("valid track reference"),
            CommentTargetKind::Track,
        );
        let request = CommentWriteRequest {
            target: target.clone(),
            content: "统一评论".to_owned(),
            reply_to: Some("1438569889".to_owned()),
            account: Some("personal".to_owned()),
        };
        let request = serde_json::to_value(request).expect("serialize comment write request");
        assert_eq!(request["target"]["ref"], "netease:185809");
        assert_eq!(request["target"]["kind"], "track");
        assert_eq!(request["reply_to"], "1438569889");

        let result = CommentMutationResult {
            target,
            comment_id: Some("1535550516319".to_owned()),
            action: CommentMutationAction::Reply,
            extensions: Extensions::new(),
        };
        let result = serde_json::to_value(result).expect("serialize comment mutation result");
        assert_eq!(result["action"], "reply");
        assert_eq!(result["comment_id"], "1535550516319");
    }

    #[test]
    fn comment_pages_keep_lists_sorting_and_reply_relationships_typed() {
        let target = CommentTarget::new(
            ResourceRef::new(Platform::Netease, "185809").expect("valid track reference"),
            CommentTargetKind::Track,
        );
        let mut request = CommentListRequest::new(target.clone(), 20);
        request.sort = Some(CommentSort::Time);
        request.cursor = Some("1582035919432".to_owned());
        assert_eq!(request.view, CommentListView::All);
        assert!(request.include_replies);

        let comment = Comment {
            platform: Platform::Netease,
            id: "3160990055".to_owned(),
            content: "看不见你的笑，我怎么睡得着".to_owned(),
            author: None,
            created_at_ms: Some(1_582_035_919_432),
            created_at_text: Some("2020-02-18".to_owned()),
            liked: Some(false),
            like_count: Some(5_646),
            parent_comment_id: None,
            reply_count: None,
            replied_to: vec![CommentReplyReference {
                comment_id: Some("100".to_owned()),
                content: "原评论".to_owned(),
                author: None,
                extensions: Extensions::new(),
            }],
            ip_location: Some("上海".to_owned()),
            extensions: Extensions::new(),
        };
        let page = CommentPage {
            target,
            comments: vec![comment],
            hot_comments: Vec::new(),
            top_comments: Vec::new(),
            current_comment: None,
            pagination: PageMeta {
                limit: 20,
                offset: 0,
                total: Some(68_334),
                next_offset: Some(20),
                has_more: true,
                extensions: Extensions::new(),
            },
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(page).expect("serialize comment page");
        assert_eq!(value["target"]["ref"], "netease:185809");
        assert_eq!(value["comments"][0]["id"], "3160990055");
        assert_eq!(value["comments"][0]["replied_to"][0]["comment_id"], "100");
        assert_eq!(value["pagination"]["total"], 68_334);
        assert_eq!(
            serde_json::to_value(request.sort).expect("serialize comment sort"),
            serde_json::json!("time")
        );
    }

    #[test]
    fn comment_reaction_pages_keep_users_kind_and_dual_cursors_explicit() {
        let target = CommentTarget::new(
            ResourceRef::new(Platform::Netease, "863481066").expect("valid track reference"),
            CommentTargetKind::Track,
        );
        let target_user_ref =
            ResourceRef::new(Platform::Netease, "285516405").expect("valid user reference");
        let mut request = CommentReactionListRequest::new(
            target.clone(),
            "1167145843".to_owned(),
            target_user_ref.clone(),
            CommentReactionKind::Hug,
            2,
        );
        request.cursor = Some("04-八月-2020 17:46:25:000".to_owned());
        request.id_cursor = Some("362576849".to_owned());

        let user = User {
            resource_ref: ResourceRef::new(Platform::Netease, "2121989064")
                .expect("valid reacting user reference"),
            platform: Platform::Netease,
            id: "2121989064".to_owned(),
            name: "清梦初仄".to_owned(),
            avatar_url: Some("https://example.test/avatar.jpg".to_owned()),
            signature: None,
            followed: Some(false),
            mutual: None,
            extensions: Extensions::new(),
        };
        let page = CommentReactionPage {
            target,
            comment_id: request.comment_id.clone(),
            target_user_ref,
            kind: CommentReactionKind::Hug,
            reactions: vec![CommentReaction {
                kind: CommentReactionKind::Hug,
                user,
                content: Some("给了 Puddin_of_Harley_Quinn 一个抱抱".to_owned()),
                extensions: Extensions::new(),
            }],
            current_comment: None,
            pagination: PageMeta {
                limit: 2,
                offset: 0,
                total: Some(150),
                next_offset: Some(2),
                has_more: true,
                extensions: Extensions::from([
                    ("next_cursor".to_owned(), serde_json::json!("cursor")),
                    ("next_id_cursor".to_owned(), serde_json::json!(362576849)),
                ]),
            },
            extensions: Extensions::new(),
        };

        let request = serde_json::to_value(request).expect("serialize reaction request");
        assert_eq!(request["kind"], "hug");
        assert_eq!(request["target_user_ref"], "netease:285516405");
        assert_eq!(request["id_cursor"], "362576849");

        let page = serde_json::to_value(page).expect("serialize reaction page");
        assert_eq!(page["kind"], "hug");
        assert_eq!(page["reactions"][0]["user"]["ref"], "netease:2121989064");
        assert_eq!(page["pagination"]["total"], 150);
    }

    #[test]
    fn comment_thread_stats_keep_requested_and_canonical_targets_distinct() {
        let requested = ResourceRef::new(Platform::Netease, "89ADDE33C0AAE8EC14B99F6750DB954D")
            .expect("valid video reference");
        let canonical =
            ResourceRef::new(Platform::Netease, "2335163").expect("valid canonical reference");
        let batch = CommentThreadStatsBatch {
            kind: CommentTargetKind::Video,
            requested_refs: vec![requested.clone()],
            stats: vec![CommentThreadStats {
                target: CommentTarget::new(canonical, CommentTargetKind::Video),
                requested_ref: Some(requested),
                liked: Some(false),
                like_count: Some(20),
                comment_count: Some(1_123),
                comment_count_text: Some("1000+".to_owned()),
                share_count: Some(30),
                comment_upgraded: Some(false),
                musician_comment_count: Some(0),
                latest_liked_users: Vec::new(),
                comments: Vec::new(),
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(batch).expect("serialize comment stats batch");
        assert_eq!(
            value["requested_refs"][0],
            "netease:89ADDE33C0AAE8EC14B99F6750DB954D"
        );
        assert_eq!(value["stats"][0]["target"]["ref"], "netease:2335163");
        assert_eq!(
            value["stats"][0]["requested_ref"],
            "netease:89ADDE33C0AAE8EC14B99F6750DB954D"
        );
        assert_eq!(value["stats"][0]["comment_count"], 1_123);
    }

    #[test]
    fn comment_reaction_mutations_keep_action_target_and_optional_user_explicit() {
        let request = CommentReactionMutationRequest {
            target: CommentTarget::new(
                ResourceRef::new(Platform::Netease, "185809").expect("valid track reference"),
                CommentTargetKind::Track,
            ),
            comment_id: "12840183".to_owned(),
            kind: CommentReactionKind::Like,
            active: true,
            target_user_ref: None,
            account: Some("personal".to_owned()),
        };
        let result = CommentReactionMutationResult {
            target: request.target.clone(),
            comment_id: request.comment_id.clone(),
            kind: request.kind,
            active: request.active,
            target_user_ref: request.target_user_ref.clone(),
            extensions: Extensions::new(),
        };
        let request = serde_json::to_value(request).expect("serialize reaction mutation request");
        assert_eq!(request["target"]["ref"], "netease:185809");
        assert_eq!(request["comment_id"], "12840183");
        assert_eq!(request["kind"], "like");
        assert_eq!(request["active"], true);
        assert!(request["target_user_ref"].is_null());

        let result = serde_json::to_value(result).expect("serialize reaction mutation result");
        assert_eq!(result["kind"], "like");
        assert_eq!(result["active"], true);
    }

    #[test]
    fn comment_reports_keep_target_comment_reason_and_submission_state_explicit() {
        let request = CommentReportRequest {
            target: CommentTarget::new(
                ResourceRef::new(Platform::Netease, "2058263032").expect("valid track reference"),
                CommentTargetKind::Track,
            ),
            comment_id: "123456789".to_owned(),
            reason: "人身攻击".to_owned(),
            account: Some("personal".to_owned()),
        };
        let result = CommentReportResult {
            target: request.target.clone(),
            comment_id: request.comment_id.clone(),
            reason: request.reason.clone(),
            submitted: true,
            extensions: Extensions::new(),
        };

        let request = serde_json::to_value(request).expect("serialize comment report request");
        assert_eq!(request["target"]["ref"], "netease:2058263032");
        assert_eq!(request["comment_id"], "123456789");
        assert_eq!(request["reason"], "人身攻击");
        assert_eq!(request["account"], "personal");

        let result = serde_json::to_value(result).expect("serialize comment report result");
        assert_eq!(result["target"]["kind"], "track");
        assert_eq!(result["comment_id"], "123456789");
        assert_eq!(result["reason"], "人身攻击");
        assert_eq!(result["submitted"], true);
    }

    #[test]
    fn country_calling_codes_keep_group_and_localized_names_explicit() {
        let groups = vec![CountryCallingCodeGroup {
            label: "常用".to_owned(),
            entries: vec![CountryCallingCode {
                calling_code: "86".to_owned(),
                region_code: "CN".to_owned(),
                name: "中国".to_owned(),
                english_name: "China".to_owned(),
                extensions: Extensions::new(),
            }],
            extensions: Extensions::new(),
        }];
        let value = serde_json::to_value(groups).expect("serialize country calling codes");
        assert_eq!(value[0]["label"], "常用");
        assert_eq!(value[0]["entries"][0]["calling_code"], "86");
        assert_eq!(value[0]["entries"][0]["region_code"], "CN");
        assert_eq!(value[0]["entries"][0]["name"], "中国");
        assert_eq!(value[0]["entries"][0]["english_name"], "China");
    }

    #[test]
    fn user_profile_keeps_identity_counts_and_backend_serialization_stable() {
        let profile = UserProfile {
            user: User {
                resource_ref: ResourceRef::new(Platform::Netease, "32953014")
                    .expect("valid user reference"),
                platform: Platform::Netease,
                id: "32953014".to_owned(),
                name: "binaryify".to_owned(),
                avatar_url: None,
                signature: None,
                followed: Some(false),
                mutual: Some(false),
                extensions: Extensions::new(),
            },
            level: Some(10),
            listened_track_count: Some(35_545),
            playlist_count: Some(21),
            playlist_subscriber_count: Some(10),
            following_count: Some(22),
            follower_count: Some(93),
            event_count: Some(21),
            birthday: None,
            created_at: None,
            background_url: None,
            description: None,
            public_listening_history: Some(false),
            extensions: Extensions::from([(
                "backend".to_owned(),
                serde_json::to_value(UserProfileBackend::Modern)
                    .expect("serialize profile backend"),
            )]),
        };
        let value = serde_json::to_value(profile).expect("serialize user profile");
        assert_eq!(value["user"]["ref"], "netease:32953014");
        assert_eq!(value["listened_track_count"], 35_545);
        assert_eq!(value["playlist_subscriber_count"], 10);
        assert_eq!(value["public_listening_history"], false);
        assert_eq!(value["extensions"]["backend"], "modern");
    }

    #[test]
    fn user_music_gene_keeps_identity_report_dimensions_and_order_typed() {
        let gene = UserMusicGene {
            user: User {
                resource_ref: ResourceRef::new(Platform::Qq, "7eEFNeSlNKns")
                    .expect("valid music gene user reference"),
                platform: Platform::Qq,
                id: "7eEFNeSlNKns".to_owned(),
                name: "音乐用户".to_owned(),
                avatar_url: None,
                signature: None,
                followed: None,
                mutual: None,
                extensions: Extensions::new(),
            },
            is_visit_account: true,
            preferences: MusicGenePreferences {
                action_url: Some("qqmusic://musicgene/preferences".to_owned()),
                detail_action_url: None,
                extensions: Extensions::new(),
            },
            listening_report: MusicGeneListeningReport {
                current_month: 7,
                display_type: 1,
                periods: vec![MusicGeneListeningPeriod {
                    month: 6,
                    count: 321,
                    extensions: Extensions::new(),
                }],
                extensions: Extensions::new(),
            },
            ages: Vec::new(),
            tempo: None,
            character_color: None,
            genres: vec![MusicGeneAttribute {
                id: Some("genre".to_owned()),
                title: Some("流行".to_owned()),
                english_name: Some("Pop".to_owned()),
                keyword: None,
                image_url: None,
                slogan: None,
                display_type: 1,
                extensions: Extensions::new(),
            }],
            groove: None,
            music_tastes: Vec::new(),
            personality: None,
            favorite_singers: Vec::new(),
            slowness: None,
            time_preference: None,
            status: None,
            main_description: None,
            ai_interpretation: None,
            sort_order: vec![1, 2, 3],
            card_order: vec![3, 2, 1],
            extensions: Extensions::new(),
        };
        let value = serde_json::to_value(gene).expect("serialize user music gene");
        assert_eq!(value["user"]["ref"], "qq:7eEFNeSlNKns");
        assert_eq!(value["is_visit_account"], true);
        assert_eq!(value["listening_report"]["periods"][0]["count"], 321);
        assert_eq!(value["genres"][0]["title"], "流行");
        assert_eq!(value["sort_order"], serde_json::json!([1, 2, 3]));
        assert_eq!(value["card_order"], serde_json::json!([3, 2, 1]));
    }

    #[test]
    fn music_video_catalog_keeps_filters_pagination_and_account_typed() {
        let mut request = MusicVideoListRequest::new(MusicVideoCatalog::All, 30, 60);
        request.area = Some(MusicVideoArea::MainlandChina);
        request.video_type = Some(MusicVideoType::Official);
        request.order = Some(MusicVideoOrder::Hot);
        request.account = Some("viewer".to_owned());

        let value = serde_json::to_value(request).expect("serialize music video request");
        assert_eq!(value["catalog"], "all");
        assert_eq!(value["limit"], 30);
        assert_eq!(value["offset"], 60);
        assert_eq!(value["area"], "mainland_china");
        assert_eq!(value["video_type"], "official");
        assert_eq!(value["order"], "hot");
        assert!(value["group_id"].is_null());
        assert_eq!(value["account"], "viewer");

        for (video_type, expected) in [
            (MusicVideoType::Mv, "mv"),
            (MusicVideoType::Cover, "cover"),
            (MusicVideoType::Dance, "dance"),
            (MusicVideoType::Film, "film"),
            (MusicVideoType::Variety, "variety"),
            (MusicVideoType::Children, "children"),
        ] {
            assert_eq!(
                serde_json::to_value(video_type).expect("serialize QQ MV type"),
                expected
            );
        }

        let mut grouped = MusicVideoListRequest::new(MusicVideoCatalog::Group, 8, 16);
        grouped.group_id = Some("58100".to_owned());
        let value = serde_json::to_value(grouped).expect("serialize video group request");
        assert_eq!(value["catalog"], "group");
        assert_eq!(value["group_id"], "58100");

        let taxonomy = VideoTaxonomyRequest::new(VideoTaxonomyKind::Groups, 99, 0);
        let value = serde_json::to_value(taxonomy).expect("serialize video taxonomy request");
        assert_eq!(value["kind"], "groups");
        assert_eq!(value["limit"], 99);
    }
}
