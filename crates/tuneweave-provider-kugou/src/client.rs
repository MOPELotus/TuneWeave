use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::Read,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use aes::{
    Aes128,
    cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use flate2::read::ZlibDecoder;
use md5::{Digest, Md5};
use num_bigint::BigUint;
use reqwest::{
    Client, Proxy, StatusCode,
    header::{CONTENT_LENGTH, CONTENT_TYPE, REFERER},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex as AsyncMutex;
use tuneweave_core::{
    AlbumSummary, ArtistSummary, ErrorCode, Extensions, LyricContributor, Lyrics, MediaDownload,
    MediaStream, Page, PageMeta, PageRequest, Platform, Playlist, Quality, ResourceRef, Result,
    StreamRequest, StreamVariant, Track, TrialWindow, TuneWeaveError, UpstreamBusinessClass,
    UpstreamOutcome, UpstreamRequestSummary,
};
use url::Url;

use crate::device::{DeviceStore, KugouDeviceIdentity};
use crate::signing::ANDROID_SALT as ANDROID_SIGNATURE_SALT;

pub(crate) mod account_history;
mod account_lyrics;
pub(crate) mod account_media;
pub(crate) mod albums;
pub(crate) mod artist_catalog;
pub(crate) mod artist_videos;
pub(crate) mod artists;
mod assets;
pub(crate) mod catalog;
pub(crate) mod charts;
pub(crate) mod concept_album;
pub(crate) mod concept_collection;
mod discovery;
mod dto;
mod openapi;
pub(crate) mod personal;
mod playlist_share;
pub(crate) mod search_default;
pub(crate) mod search_suggestions;
pub(crate) mod video_streams;
pub(crate) mod videos;
mod web_media;

const SEARCH_ENDPOINT: &str = "https://songsearch.kugou.com/song_search_v2";
const ANDROID_GATEWAY: &str = "https://gateway.kugou.com";
const DEVICE_REGISTRATION_ENDPOINT: &str = "https://userservice.kugou.com/risk/v3/r_register_dev";
const LYRIC_SEARCH_ENDPOINT: &str = "https://lyrics.kugou.com/v1/search";
const LYRIC_DOWNLOAD_ENDPOINT: &str = "https://lyrics.kugou.com/download";
const TRACKER_ENDPOINT: &str = "https://gateway.kugou.com/v5/url";
const PLAYLIST_TRACKS_ENDPOINT: &str =
    "https://gateway.kugou.com/pubsongs/v2/get_other_list_file_nofilt";
const WEB_REFERER: &str = "https://www.kugou.com/";
const WEB_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                             (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
const ANDROID_USER_AGENT: &str = "Android15-1070-11083-46-0-DiscoveryDRADProtocol-wifi";
#[cfg(test)]
const DEVICE_RSA_MODULUS: &str = "c8006ed03842d2628209bd314984ca5ed6cfe06e30c95f9d4704d9c49791d7a935ba950ecb0bc8ebf5f5994f0bac927a7eb151b3c1de343303fa539c83136eccfd7d7e511e2dbce18eaa9f784c9b50d443e75865979e0a5e216e46c684066a8d6b998580bbaa22d73f5790286bb14742e83244e44db6d707ffe162c5c7002d45";
const DEVICE_RSA_EXPONENT: u32 = 65_537;
const DEVICE_RSA_BYTES: usize = 128;
const TRACKER_KEY_SALT: &str = "57ae12eb6890223e355ccfcb74edf70d";
const ANDROID_APP_ID: u16 = 1005;
const ANDROID_CLIENT_VERSION: u32 = 20489;
const MAX_API_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_LYRIC_TEXT_BYTES: usize = 4 * 1024 * 1024;
const KRC_XOR_KEY: [u8; 16] = [
    64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105,
];

#[derive(Clone, Default)]
pub struct KugouConfig {
    pub proxy_url: Option<String>,
    pub device_path: Option<PathBuf>,
    pub credential_store: Option<Arc<dyn tuneweave_core::AccountCredentialStore>>,
}

impl fmt::Debug for KugouConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KugouConfig")
            .field(
                "proxy_url",
                &self.proxy_url.as_ref().map(|_| "[configured]"),
            )
            .field("device_path", &self.device_path)
            .field("credential_store", &self.credential_store.is_some())
            .finish()
    }
}

#[derive(Clone)]
pub struct KugouClient {
    pub(crate) http: Client,
    proxy_configured: bool,
    device: Arc<Mutex<DeviceStore>>,
    registration_refresh: Arc<AsyncMutex<()>>,
    #[cfg(test)]
    pub(crate) login_test_origin: Option<Url>,
    #[cfg(test)]
    pub(crate) cloud_test_seed: Option<String>,
    #[cfg(test)]
    pub(crate) password_test_seed: Option<String>,
}

impl fmt::Debug for KugouClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("KugouClient")
            .field("device_identity", &"[redacted]")
            .finish_non_exhaustive()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeviceRegistrationProfile<'a> {
    available_ram_size: u64,
    available_rom_size: u64,
    available_sd_size: u64,
    baseband_ver: &'static str,
    battery_level: u8,
    battery_status: u8,
    brand: &'static str,
    build_serial: &'static str,
    device: &'static str,
    imei: &'a str,
    imsi: &'static str,
    manufacturer: &'static str,
    uuid: &'a str,
    accelerometer: bool,
    accelerometer_value: &'static str,
    gravity: bool,
    gravity_value: &'static str,
    gyroscope: bool,
    gyroscope_value: &'static str,
    light: bool,
    light_value: &'static str,
    magnetic: bool,
    magnetic_value: &'static str,
    orientation: bool,
    orientation_value: &'static str,
    pressure: bool,
    pressure_value: &'static str,
    #[serde(rename = "step_counter")]
    step_counter: bool,
    #[serde(rename = "step_counterValue")]
    step_counter_value: &'static str,
    temperature: bool,
    temperature_value: &'static str,
}

impl<'a> DeviceRegistrationProfile<'a> {
    const fn anonymous(guid: &'a str) -> Self {
        Self {
            available_ram_size: 4_983_533_568,
            available_rom_size: 48_114_719,
            available_sd_size: 48_114_717,
            baseband_ver: "",
            battery_level: 100,
            battery_status: 3,
            brand: "Redmi",
            build_serial: "unknown",
            device: "marble",
            imei: guid,
            imsi: "",
            manufacturer: "Xiaomi",
            uuid: guid,
            accelerometer: false,
            accelerometer_value: "",
            gravity: false,
            gravity_value: "",
            gyroscope: false,
            gyroscope_value: "",
            light: false,
            light_value: "",
            magnetic: false,
            magnetic_value: "",
            orientation: false,
            orientation_value: "",
            pressure: false,
            pressure_value: "",
            step_counter: false,
            step_counter_value: "",
            temperature: false,
            temperature_value: "",
        }
    }
}

#[derive(Serialize)]
struct DeviceRegistrationSecret<'a> {
    aes: &'a str,
    uid: u8,
    token: &'static str,
}

#[derive(Serialize)]
struct DeviceRegistrationQuery<'a> {
    dfid: &'static str,
    mid: &'a str,
    uuid: &'static str,
    appid: u16,
    clientver: u32,
    clienttime: u64,
    part: u8,
    platid: u8,
    p: String,
    signature: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct DeviceRegistrationEnvelope {
    status: i64,
    error_code: i64,
    error_msg: String,
    msg: String,
    data: Option<DeviceRegistrationData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct DeviceRegistrationData {
    dfid: String,
}

enum DeviceRegistrationOutcome {
    Registered(String),
    ExistingIdentityWithoutDfid,
}

#[derive(Debug)]
pub(crate) struct KugouSearchPage {
    pub total: u64,
    pub tracks: Vec<Track>,
}

#[derive(Serialize)]
struct KugouSearchRequest<'a> {
    keyword: &'a str,
    page: u32,
    pagesize: u32,
    userid: i64,
    clientver: &'static str,
    platform: &'static str,
    filter: u8,
    iscorrection: u8,
    privilege_filter: u8,
    srcappid: u16,
    clienttime: u64,
    mid: &'a str,
    uuid: &'a str,
    dfid: &'static str,
}

#[derive(Clone, Copy)]
enum AndroidEndpoint {
    TrackMetadata,
    AudioMetadata,
    Privilege,
    PlaylistDetail,
}

impl AndroidEndpoint {
    const fn path(self) -> &'static str {
        match self {
            Self::TrackMetadata => "/kmr/v2/audio",
            Self::AudioMetadata => "/v1/audio/audio",
            Self::Privilege => "/v2/get_res_privilege/lite",
            Self::PlaylistDetail => "/v3/get_list_info",
        }
    }

    const fn router(self) -> &'static str {
        match self {
            Self::TrackMetadata => "openapi.kugou.com",
            Self::AudioMetadata => "kmr.service.kugou.com",
            Self::Privilege => "media.store.kugou.com",
            Self::PlaylistDetail => "pubsongs.kugou.com",
        }
    }

    const fn kg_tid(self) -> Option<&'static str> {
        match self {
            Self::TrackMetadata => Some("238"),
            Self::AudioMetadata | Self::Privilege | Self::PlaylistDetail => None,
        }
    }

    const fn log_operation(self) -> &'static str {
        match self {
            Self::TrackMetadata => "track_metadata",
            Self::AudioMetadata => "audio_metadata",
            Self::Privilege => "media_privilege",
            Self::PlaylistDetail => "playlist_detail",
        }
    }
}

#[derive(Serialize)]
struct AndroidQuery<'a> {
    dfid: &'a str,
    mid: &'a str,
    uuid: &'static str,
    appid: u16,
    clientver: u32,
    clienttime: u64,
    signature: String,
}

#[derive(Serialize)]
struct TrackMetadataRequest {
    data: [TrackMetadataIdentity; 1],
    fields: &'static str,
}

#[derive(Serialize)]
struct TrackMetadataIdentity {
    entity_id: u64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackMetadataEnvelope {
    status: i64,
    error_code: i64,
    msg: String,
    data: Vec<TrackMetadata>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackMetadata {
    #[serde(rename = "__status")]
    status: i64,
    authors: Vec<TrackAuthor>,
    album_info: Option<TrackAlbumInfo>,
    #[serde(rename = "class")]
    classifications: Vec<TrackClassification>,
    base: Option<TrackMetadataBase>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackAuthor {
    sisp: Option<FlexibleInteger>,
    identity: Option<FlexibleInteger>,
    base: Option<TrackAuthorBase>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackAuthorBase {
    author_id: Option<FlexibleInteger>,
    author_name: String,
    is_publish: Option<FlexibleInteger>,
    language: String,
    avatar: String,
    identity: Option<FlexibleInteger>,
    #[serde(rename = "type")]
    author_type: Option<FlexibleInteger>,
    country: String,
    birthday: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackAlbumInfo {
    album_id: Option<FlexibleInteger>,
    album_name: String,
    publish_date: String,
    is_publish: Option<FlexibleInteger>,
    cover: String,
    category: Option<FlexibleInteger>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackClassification {
    status: Option<FlexibleInteger>,
    usage: Option<FlexibleInteger>,
    #[serde(rename = "type")]
    class_type: Option<FlexibleInteger>,
    level: Option<FlexibleInteger>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackMetadataBase {
    album_id: Option<FlexibleInteger>,
    songname: String,
    author_name: String,
    album_name: String,
    version: Option<FlexibleInteger>,
    language: String,
    publish_date: String,
    isrc: String,
    wide_audio_id: Option<FlexibleInteger>,
    is_publish: Option<FlexibleInteger>,
    provider: Option<FlexibleInteger>,
    big_pack_id: Option<FlexibleInteger>,
    final_id: Option<FlexibleInteger>,
    audio_id: Option<FlexibleInteger>,
    similar_audio_id: Option<FlexibleInteger>,
    is_hot: Option<FlexibleInteger>,
    #[serde(rename = "_raw_publish")]
    raw_publish: Option<FlexibleInteger>,
    album_audio_id: Option<FlexibleInteger>,
    audio_group_id: Option<FlexibleInteger>,
}

#[derive(Serialize)]
struct AudioMetadataRequest<'a> {
    appid: u16,
    clienttime: u64,
    clientver: u32,
    data: [AudioMetadataIdentity<'a>; 1],
    dfid: &'a str,
    key: String,
    mid: &'a str,
}

#[derive(Serialize)]
struct AudioMetadataIdentity<'a> {
    hash: &'static str,
    audio_id: &'a str,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AudioMetadataEnvelope {
    status: i64,
    error_code: i64,
    errcode: i64,
    errmsg: String,
    data: Vec<AudioMetadata>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AudioMetadata {
    timelength: Option<FlexibleInteger>,
    audio_group_id: Option<FlexibleInteger>,
    audio_name: String,
    audio_id: Option<FlexibleInteger>,
    is_publish: Option<FlexibleInteger>,
    language: String,
    hash: String,
    hash_128: String,
    filesize: Option<FlexibleInteger>,
    filesize_128: Option<FlexibleInteger>,
    bitrate: Option<FlexibleInteger>,
    timelength_128: Option<FlexibleInteger>,
    hash_320: String,
    filesize_320: Option<FlexibleInteger>,
    timelength_320: Option<FlexibleInteger>,
    hash_flac: String,
    filesize_flac: Option<FlexibleInteger>,
    bitrate_flac: Option<FlexibleInteger>,
    timelength_flac: Option<FlexibleInteger>,
    hash_ape: String,
    filesize_ape: Option<FlexibleInteger>,
    bitrate_ape: Option<FlexibleInteger>,
    timelength_ape: Option<FlexibleInteger>,
    hash_high: String,
    filesize_high: Option<FlexibleInteger>,
    bitrate_high: Option<FlexibleInteger>,
    timelength_high: Option<FlexibleInteger>,
    hash_super: String,
    filesize_super: Option<FlexibleInteger>,
    bitrate_super: Option<FlexibleInteger>,
    timelength_super: Option<FlexibleInteger>,
}

#[derive(Serialize)]
struct LyricSearchQuery<'a> {
    album_audio_id: u64,
    appid: u16,
    clientver: u32,
    duration: u64,
    hash: &'a str,
    keyword: &'a str,
    lrctxt: u8,
    man: &'static str,
    signature: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LyricSearchEnvelope {
    status: i64,
    info: String,
    errcode: i64,
    errmsg: String,
    keyword: String,
    proposal: String,
    has_complete_right: Option<FlexibleInteger>,
    expire: Option<FlexibleInteger>,
    candidates: Vec<LyricCandidate>,
    ugccandidates: Vec<Value>,
    ai_candidates: Vec<Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LyricCandidate {
    id: String,
    product_from: String,
    accesskey: String,
    can_score: bool,
    singer: String,
    song: String,
    duration: Option<FlexibleInteger>,
    uid: String,
    nickname: String,
    origiuid: String,
    transuid: String,
    sounduid: String,
    originame: String,
    transname: String,
    soundname: String,
    language: String,
    krctype: Option<FlexibleInteger>,
    hitlayer: Option<FlexibleInteger>,
    hitcasemask: Option<FlexibleInteger>,
    adjust: Option<FlexibleInteger>,
    score: Option<FlexibleInteger>,
    contenttype: Option<FlexibleInteger>,
    content_format: Option<FlexibleInteger>,
    download_id: String,
}

#[derive(Serialize)]
struct LyricDownloadQuery<'a> {
    accesskey: &'a str,
    appid: u16,
    charset: &'static str,
    client: &'static str,
    clienttime: u64,
    clientver: u32,
    dfid: &'a str,
    fmt: &'static str,
    id: &'a str,
    mid: &'a str,
    uuid: &'static str,
    ver: u8,
    signature: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LyricDownloadEnvelope {
    status: i64,
    info: String,
    error_code: i64,
    fmt: String,
    contenttype: Option<FlexibleInteger>,
    #[serde(rename = "_source")]
    source: String,
    charset: String,
    content: String,
    id: String,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum RequestedLyricFormat {
    Krc,
    Lrc,
}

impl RequestedLyricFormat {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Krc => "krc",
            Self::Lrc => "lrc",
        }
    }

    const fn log_operation(self) -> &'static str {
        match self {
            Self::Krc => "lyric_download_krc",
            Self::Lrc => "lyric_download_lrc",
        }
    }
}

struct DecodedLyric {
    text: String,
    format: &'static str,
    content_type: Option<u64>,
    source: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KrcLanguagePayload {
    version: Option<FlexibleInteger>,
    content: Vec<KrcLanguageSection>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KrcLanguageSection {
    #[serde(rename = "type")]
    section_type: Option<FlexibleInteger>,
    #[serde(rename = "lyricContent")]
    lyric_content: Vec<Vec<String>>,
}

struct EmbeddedLyricLanguages {
    translated: Option<String>,
    romanized: Option<String>,
    extensions: Vec<Value>,
    version: Option<u64>,
}

#[derive(Serialize)]
struct PrivilegeRequest<'a> {
    appid: u16,
    area_code: u8,
    behavior: &'static str,
    clientver: u32,
    need_hash_offset: u8,
    relate: u8,
    support_verify: u8,
    resource: [PrivilegeIdentity<'a>; 1],
    qualities: [&'static str; 9],
}

#[derive(Serialize)]
struct PrivilegeIdentity<'a> {
    #[serde(rename = "type")]
    resource_type: &'static str,
    page_id: u8,
    hash: &'a str,
    album_id: u64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PrivilegeEnvelope {
    status: i64,
    error_code: i64,
    message: String,
    data: Vec<PrivilegeResource>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PrivilegeResource {
    #[serde(rename = "type")]
    resource_type: String,
    id: Option<FlexibleInteger>,
    album_id: Option<FlexibleInteger>,
    album_audio_id: Option<FlexibleInteger>,
    hash: String,
    name: String,
    level: Option<FlexibleInteger>,
    quality: String,
    expire: Option<FlexibleInteger>,
    publish: Option<FlexibleInteger>,
    is_publish: Option<FlexibleInteger>,
    privilege: Option<FlexibleInteger>,
    status: Option<FlexibleInteger>,
    fail_process: Option<FlexibleInteger>,
    pay_type: Option<FlexibleInteger>,
    price: Option<FlexibleInteger>,
    info: PrivilegeInfo,
    popup: PrivilegePopup,
    trans_param: PrivilegeTransParam,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PrivilegeInfo {
    duration: Option<FlexibleInteger>,
    filesize: Option<FlexibleInteger>,
    bitrate: Option<FlexibleInteger>,
    extname: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PrivilegePopup {
    title: String,
    content: String,
    btn_name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PrivilegeTransParam {
    hash_offset: Option<HashOffset>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct HashOffset {
    start_byte: Option<FlexibleInteger>,
    end_byte: Option<FlexibleInteger>,
    start_ms: Option<FlexibleInteger>,
    end_ms: Option<FlexibleInteger>,
    offset_hash: String,
    clip_hash: String,
    file_type: Option<FlexibleInteger>,
}

#[derive(Serialize)]
struct TrackerQuery<'a> {
    #[serde(rename = "IsFreePart")]
    is_free_part: u8,
    album_audio_id: u64,
    album_id: u64,
    appid: u16,
    area_code: u8,
    behavior: &'static str,
    #[serde(rename = "cdnBackup")]
    cdn_backup: u8,
    clienttime: u64,
    clientver: u32,
    cmd: u8,
    dfid: &'a str,
    hash: &'a str,
    key: String,
    mid: &'a str,
    module: &'static str,
    page_id: u64,
    pid: u8,
    pidversion: u32,
    ppage_id: &'static str,
    quality: &'a str,
    ssa_flag: &'static str,
    uuid: &'static str,
    version: u32,
    signature: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TrackerEnvelope {
    status: i64,
    q: Option<FlexibleInteger>,
    url: Vec<String>,
    #[serde(rename = "backupUrl")]
    backup_url: Vec<String>,
    #[serde(rename = "timeLength")]
    time_length: Option<FlexibleInteger>,
    #[serde(rename = "fileSize")]
    file_size: Option<FlexibleInteger>,
    #[serde(rename = "bitRate")]
    bit_rate: Option<FlexibleInteger>,
    #[serde(rename = "fileName")]
    file_name: String,
    #[serde(rename = "extName")]
    extension: String,
    hash: String,
    priv_status: Option<FlexibleInteger>,
    fail_process: Vec<String>,
    hash_offset: Option<HashOffset>,
}

struct SelectedMediaSpec {
    requested_quality: Quality,
    actual_quality: Quality,
    tracker_quality: &'static str,
    hash: String,
    size: Option<u64>,
    bitrate: Option<u64>,
    duration_ms: Option<u64>,
    format: Option<String>,
}

struct MediaResolution {
    spec: SelectedMediaSpec,
    url: Option<String>,
    backup_urls: Vec<String>,
    trial: Option<TrialWindow>,
    privilege: PrivilegeResource,
    tracker: TrackerEnvelope,
}

#[derive(Deserialize)]
struct KugouSearchEnvelope {
    status: i64,
    error_code: i64,
    #[serde(default)]
    error_msg: String,
    data: Option<KugouSearchData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouSearchData {
    pagesize: Option<FlexibleInteger>,
    page: Option<FlexibleInteger>,
    total: Option<FlexibleInteger>,
    lists: Vec<KugouSearchTrack>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouSearchTrack {
    #[serde(
        rename = "MixSongID",
        alias = "mixsongid",
        alias = "mix_song_id",
        alias = "album_audio_id"
    )]
    mix_song_id: Option<FlexibleInteger>,
    #[serde(rename = "ID", alias = "id")]
    id: Option<FlexibleInteger>,
    #[serde(rename = "Audioid", alias = "audioid", alias = "audio_id")]
    audio_id: Option<FlexibleInteger>,
    #[serde(rename = "FileHash", alias = "filehash", alias = "hash")]
    file_hash: String,
    #[serde(rename = "FileSize", alias = "filesize")]
    file_size: Option<FlexibleInteger>,
    #[serde(rename = "Bitrate", alias = "bitrate")]
    bitrate: Option<FlexibleInteger>,
    #[serde(rename = "ExtName", alias = "extname")]
    extension: String,
    #[serde(rename = "SongName", alias = "songname")]
    song_name: String,
    #[serde(rename = "OriSongName", alias = "ori_song_name")]
    original_song_name: String,
    #[serde(rename = "FileName", alias = "filename")]
    file_name: String,
    #[serde(rename = "OtherName", alias = "othername")]
    other_name: String,
    #[serde(rename = "Suffix", alias = "suffix")]
    suffix: String,
    #[serde(rename = "Auxiliary", alias = "auxiliary")]
    auxiliary: String,
    #[serde(rename = "SingerName", alias = "singername")]
    singer_name: String,
    #[serde(rename = "Singers", alias = "singers")]
    singers: Vec<KugouSinger>,
    #[serde(rename = "AlbumID", alias = "album_id")]
    album_id: Option<FlexibleInteger>,
    #[serde(rename = "AlbumName", alias = "album_name")]
    album_name: String,
    #[serde(rename = "Image", alias = "image")]
    image: String,
    #[serde(rename = "Duration", alias = "duration")]
    duration_seconds: Option<FlexibleInteger>,
    #[serde(rename = "PublishDate", alias = "publish_date")]
    published_at: String,
    #[serde(rename = "MvHash", alias = "mvhash")]
    mv_hash: String,
    #[serde(rename = "mvdata")]
    mv_data: Vec<KugouMvIdentity>,
    #[serde(rename = "Privilege", alias = "privilege")]
    privilege: Option<FlexibleInteger>,
    #[serde(rename = "PayType", alias = "pay_type")]
    pay_type: Option<FlexibleInteger>,
    #[serde(rename = "FailProcess", alias = "fail_process")]
    fail_process: Option<FlexibleInteger>,
    #[serde(rename = "HQFileHash", alias = "hqhash")]
    high_hash: String,
    #[serde(rename = "HQFileSize")]
    high_size: Option<FlexibleInteger>,
    #[serde(rename = "HQBitrate")]
    high_bitrate: Option<FlexibleInteger>,
    #[serde(rename = "HQ")]
    high: KugouQualityAsset,
    #[serde(rename = "SQFileHash", alias = "sqhash")]
    lossless_hash: String,
    #[serde(rename = "SQFileSize")]
    lossless_size: Option<FlexibleInteger>,
    #[serde(rename = "SQBitrate")]
    lossless_bitrate: Option<FlexibleInteger>,
    #[serde(rename = "SQ")]
    lossless: KugouQualityAsset,
    #[serde(rename = "ResFileHash")]
    hires_hash: String,
    #[serde(rename = "ResFileSize")]
    hires_size: Option<FlexibleInteger>,
    #[serde(rename = "ResBitrate")]
    hires_bitrate: Option<FlexibleInteger>,
    #[serde(rename = "Res")]
    hires: KugouQualityAsset,
    #[serde(rename = "SuperFileHash")]
    master_hash: String,
    #[serde(rename = "SuperFileSize")]
    master_size: Option<FlexibleInteger>,
    #[serde(rename = "SuperBitrate")]
    master_bitrate: Option<FlexibleInteger>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouSinger {
    id: Option<FlexibleInteger>,
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouMvIdentity {
    id: Option<FlexibleInteger>,
    hash: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouQualityAsset {
    #[serde(rename = "Hash", alias = "hash")]
    hash: String,
    #[serde(rename = "FileSize", alias = "filesize")]
    file_size: Option<FlexibleInteger>,
    #[serde(rename = "BitRate", alias = "bitrate")]
    bitrate: Option<FlexibleInteger>,
    #[serde(rename = "Privilege", alias = "privilege")]
    privilege: Option<FlexibleInteger>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FlexibleInteger {
    Unsigned(u64),
    Signed(i64),
    String(String),
}

impl FlexibleInteger {
    fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Unsigned(value) => Some(*value),
            Self::Signed(value) => u64::try_from(*value).ok(),
            Self::String(value) => value.trim().parse().ok(),
        }
    }

    fn as_nonempty_string(&self) -> Option<String> {
        match self {
            Self::Unsigned(value) => Some(value.to_string()),
            Self::Signed(value) => Some(value.to_string()),
            Self::String(value) => nonempty(value).map(str::to_owned),
        }
    }

    fn as_resource_id(&self) -> Option<String> {
        let value = self.as_nonempty_string()?;
        (value != "0" && !value.starts_with('-')).then_some(value)
    }
}

#[derive(Serialize)]
struct PlaylistDetailRequest<'a> {
    data: [PlaylistCollectionIdentity<'a>; 1],
    userid: u64,
    token: &'static str,
}

#[derive(Serialize)]
struct PlaylistCollectionIdentity<'a> {
    global_collection_id: &'a str,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PlaylistDetailEnvelope {
    status: i64,
    error_code: i64,
    errmsg: Option<Value>,
    data: Vec<KugouPlaylistInfo>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouPlaylistInfo {
    global_collection_id: String,
    parent_global_collection_id: String,
    list_create_gid: String,
    name: String,
    intro: String,
    pic: String,
    tags: String,
    musiclib_tags: Vec<KugouPlaylistTag>,
    list_create_userid: Option<FlexibleInteger>,
    list_create_username: String,
    count: Option<FlexibleInteger>,
    create_time: Option<FlexibleInteger>,
    update_time: Option<FlexibleInteger>,
    publish_date: String,
    status: Option<FlexibleInteger>,
    code: Option<FlexibleInteger>,
    is_pri: Option<FlexibleInteger>,
    is_publish: Option<FlexibleInteger>,
    is_drop: Option<FlexibleInteger>,
    collect_total: Option<FlexibleInteger>,
    specialid: Option<FlexibleInteger>,
    listid: Option<FlexibleInteger>,
    list_create_listid: Option<FlexibleInteger>,
    source: Option<FlexibleInteger>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouPlaylistTag {
    tag_id: Option<FlexibleInteger>,
    parent_id: Option<FlexibleInteger>,
    tag_name: String,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PlaylistTracksEnvelope {
    status: i64,
    error_code: i64,
    errmsg: String,
    data: Option<KugouPlaylistTrackData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouPlaylistTrackData {
    begin_idx: Option<FlexibleInteger>,
    pagesize: Option<FlexibleInteger>,
    count: Option<FlexibleInteger>,
    userid: Option<FlexibleInteger>,
    list_info: Option<KugouPlaylistInfo>,
    songs: Vec<KugouPlaylistSong>,
    popularization: Value,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouPlaylistSong {
    hash: String,
    audio_id: Option<FlexibleInteger>,
    mixsongid: Option<FlexibleInteger>,
    add_mixsongid: Option<FlexibleInteger>,
    name: String,
    brief: String,
    publish_date: String,
    remark: String,
    album_id: Option<FlexibleInteger>,
    albuminfo: KugouPlaylistAlbum,
    timelen: Option<FlexibleInteger>,
    relate_goods: Vec<KugouPlaylistMediaAsset>,
    singerinfo: Vec<KugouSinger>,
    cover: String,
    mvhash: String,
    privilege: Option<FlexibleInteger>,
    feetype: Option<FlexibleInteger>,
    fileid: Option<FlexibleInteger>,
    sort: Option<FlexibleInteger>,
    bitrate: Option<FlexibleInteger>,
    size: Option<FlexibleInteger>,
    extname: String,
    language: String,
    collecttime: Option<FlexibleInteger>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouPlaylistAlbum {
    id: Option<FlexibleInteger>,
    name: String,
    publish: Option<FlexibleInteger>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KugouPlaylistMediaAsset {
    hash: String,
    size: Option<FlexibleInteger>,
    bitrate: Option<FlexibleInteger>,
    privilege: Option<FlexibleInteger>,
    level: Option<FlexibleInteger>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

impl KugouClient {
    pub fn new(config: &KugouConfig) -> Result<Self> {
        let mut builder = Client::builder()
            .user_agent(WEB_USER_AGENT)
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20));
        let proxy_url = config
            .proxy_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if let Some(proxy_url) = proxy_url {
            let proxy = Proxy::all(proxy_url).map_err(|_| {
                TuneWeaveError::invalid_request("KuGou proxy URL is invalid")
                    .with_platform(Platform::Kugou)
            })?;
            builder = builder.proxy(proxy);
        }
        let http = builder.build().map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to build KuGou HTTP client",
            )
            .with_platform(Platform::Kugou)
        })?;
        Ok(Self {
            http,
            proxy_configured: proxy_url.is_some(),
            device: Arc::new(Mutex::new(DeviceStore::open(config.device_path.clone())?)),
            registration_refresh: Arc::new(AsyncMutex::new(())),
            #[cfg(test)]
            login_test_origin: None,
            #[cfg(test)]
            cloud_test_seed: None,
            #[cfg(test)]
            password_test_seed: None,
        })
    }

    fn lock_device(&self) -> Result<MutexGuard<'_, DeviceStore>> {
        self.device.lock().map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "KuGou device state lock was poisoned",
            )
            .with_platform(Platform::Kugou)
        })
    }

    fn device_identity(&self) -> Result<KugouDeviceIdentity> {
        Ok(self.lock_device()?.device().identity())
    }

    #[cfg(test)]
    pub(crate) fn register_test_device(&self) {
        self.lock_device()
            .unwrap()
            .register("0123456789ABCDEF01234567".into(), unix_seconds_now())
            .unwrap();
    }

    async fn registered_device(&self) -> Result<KugouDeviceIdentity> {
        {
            let store = self.lock_device()?;
            if !store.device().requires_registration() {
                return Ok(store.device().identity());
            }
        }

        let _refresh = self.registration_refresh.lock().await;
        let pending = {
            let store = self.lock_device()?;
            if !store.device().requires_registration() {
                return Ok(store.device().identity());
            }
            store.device().identity()
        };
        let registered_at = unix_seconds_now();
        let outcome = self.register_anonymous_device(&pending, 0).await?;
        let (identity, dfid) = match outcome {
            DeviceRegistrationOutcome::Registered(dfid) => (pending, dfid),
            DeviceRegistrationOutcome::ExistingIdentityWithoutDfid => {
                let rotated = self.lock_device()?.rotate()?;
                tokio::time::sleep(Duration::from_secs(1)).await;
                match self.register_anonymous_device(&rotated, 1).await? {
                    DeviceRegistrationOutcome::Registered(dfid) => (rotated, dfid),
                    DeviceRegistrationOutcome::ExistingIdentityWithoutDfid => {
                        return Err(kugou_upstream_error(
                            "KuGou device registration omitted dfid after one identity refresh",
                        ));
                    }
                }
            }
        };
        let mut store = self.lock_device()?;
        if store.device().identity().guid != identity.guid {
            return Err(TuneWeaveError::new(
                ErrorCode::InternalError,
                "KuGou device identity changed during registration",
            )
            .with_platform(Platform::Kugou));
        }
        store.register(dfid, registered_at)?;
        Ok(store.device().identity())
    }

    async fn register_anonymous_device(
        &self,
        identity: &KugouDeviceIdentity,
        retry_count: u8,
    ) -> Result<DeviceRegistrationOutcome> {
        let profile = DeviceRegistrationProfile::anonymous(&identity.guid);
        let profile = serde_json::to_vec(&profile).map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to serialize KuGou device registration profile",
            )
            .with_platform(Platform::Kugou)
        })?;
        let aes_seed = random_registration_seed();
        let encrypted_profile = encrypt_device_profile(&profile, &aes_seed)?;
        let secret = serde_json::to_vec(&DeviceRegistrationSecret {
            aes: &aes_seed,
            uid: 0,
            token: "",
        })
        .map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to serialize KuGou device registration secret",
            )
            .with_platform(Platform::Kugou)
        })?;
        let encrypted_secret = rsa_pkcs1_v15_encrypt_hex(&secret)?;
        let clienttime = unix_seconds_now();
        let parameters = BTreeMap::from([
            ("appid", ANDROID_APP_ID.to_string()),
            ("clienttime", clienttime.to_string()),
            ("clientver", ANDROID_CLIENT_VERSION.to_string()),
            ("dfid", "-".to_owned()),
            ("mid", identity.mid.clone()),
            ("p", encrypted_secret.clone()),
            ("part", "1".to_owned()),
            ("platid", "1".to_owned()),
            ("uuid", "-".to_owned()),
        ]);
        let query = DeviceRegistrationQuery {
            dfid: "-",
            mid: &identity.mid,
            uuid: "-",
            appid: ANDROID_APP_ID,
            clientver: ANDROID_CLIENT_VERSION,
            clienttime,
            part: 1,
            platid: 1,
            p: encrypted_secret,
            signature: android_signature_for_parameters(&parameters, encrypted_profile.as_bytes()),
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .http
                .post(DEVICE_REGISTRATION_ENDPOINT)
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header("dfid", "-")
                .header("clienttime", clienttime)
                .header("mid", &identity.mid)
                .header("kg-rc", "1")
                .header("kg-thash", "5d816a0")
                .header("kg-rec", "1")
                .header("kg-rf", "B9EDA08A64250DEFFBCADDEE00F8F25F")
                .header("user-agent", ANDROID_USER_AGENT)
                .query(&query)
                .body(encrypted_profile)
                .send()
                .await
                .map_err(kugou_network_error)?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou device registration").await?;
            parse_device_registration_response(&bytes, &aes_seed)
        }
        .await;
        self.log_upstream_request(
            "device_registration",
            "userservice.kugou.com",
            "/risk/v3/r_register_dev",
            http_status,
            started,
            retry_count,
            false,
            &outcome,
        );
        outcome
    }

    pub(crate) async fn search_tracks_page(
        &self,
        keyword: &str,
        page: u32,
        page_size: u32,
    ) -> Result<KugouSearchPage> {
        let identity = self.device_identity()?;
        let request = KugouSearchRequest {
            keyword,
            page,
            pagesize: page_size,
            userid: -1,
            clientver: "",
            platform: "WebFilter",
            filter: 2,
            iscorrection: 1,
            privilege_filter: 0,
            srcappid: 2919,
            clienttime: unix_seconds_now(),
            mid: &identity.mid,
            uuid: &identity.mid,
            dfid: "-",
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let target = SEARCH_ENDPOINT.to_owned();
            #[cfg(test)]
            let target = self
                .login_test_origin
                .as_ref()
                .map(|origin| origin.join("/song_search_v2").unwrap().to_string())
                .unwrap_or(target);
            let response = self
                .http
                .get(target)
                .header(REFERER, WEB_REFERER)
                .query(&request)
                .send()
                .await
                .map_err(kugou_network_error)?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou search").await?;
            parse_search_response(&bytes)
        }
        .await;
        self.log_upstream_request(
            "search",
            "songsearch.kugou.com",
            "/song_search_v2",
            http_status,
            started,
            0,
            false,
            &outcome,
        );
        outcome
    }

    pub(crate) async fn track_detail(&self, album_audio_id: u64) -> Result<Track> {
        let identity = self.registered_device().await?;
        let metadata_request = TrackMetadataRequest {
            data: [TrackMetadataIdentity {
                entity_id: album_audio_id,
            }],
            fields: "base,album_info,authors.base,class",
        };
        let metadata_started = Instant::now();
        let mut metadata_status = None;
        let metadata_outcome = async {
            let response = self
                .post_android(AndroidEndpoint::TrackMetadata, &metadata_request, &identity)
                .await?;
            metadata_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou track detail").await?;
            parse_track_metadata(&bytes, album_audio_id)
        }
        .await;
        self.log_android_request(
            AndroidEndpoint::TrackMetadata,
            metadata_status,
            metadata_started,
            &metadata_outcome,
        );
        let metadata = metadata_outcome?;
        let audio_id = metadata
            .base
            .as_ref()
            .and_then(|base| base.audio_id.as_ref())
            .and_then(FlexibleInteger::as_resource_id)
            .ok_or_else(|| kugou_upstream_error("KuGou track detail omitted a valid audio ID"))?;

        let clienttime = unix_milliseconds_now();
        let audio_request = AudioMetadataRequest {
            appid: ANDROID_APP_ID,
            clienttime,
            clientver: ANDROID_CLIENT_VERSION,
            data: [AudioMetadataIdentity {
                hash: "",
                audio_id: &audio_id,
            }],
            dfid: identity.dfid(),
            key: md5_hex(format!(
                "{ANDROID_APP_ID}{ANDROID_SIGNATURE_SALT}{ANDROID_CLIENT_VERSION}{clienttime}"
            )),
            mid: &identity.mid,
        };
        let audio_started = Instant::now();
        let mut audio_status = None;
        let audio_outcome = async {
            let response = self
                .post_android(AndroidEndpoint::AudioMetadata, &audio_request, &identity)
                .await?;
            audio_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou audio metadata").await?;
            parse_audio_metadata(&bytes, &audio_id)
        }
        .await;
        self.log_android_request(
            AndroidEndpoint::AudioMetadata,
            audio_status,
            audio_started,
            &audio_outcome,
        );
        let audio = audio_outcome?;
        map_track_detail(album_audio_id, metadata, audio)
    }

    pub(crate) async fn playlist_detail(&self, collection_id: &str) -> Result<Playlist> {
        let collection_id = validate_collection_id(collection_id)?;
        let identity = self.registered_device().await?;
        let request = PlaylistDetailRequest {
            data: [PlaylistCollectionIdentity {
                global_collection_id: collection_id,
            }],
            userid: 0,
            token: "",
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .post_android(AndroidEndpoint::PlaylistDetail, &request, &identity)
                .await?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou playlist detail").await?;
            parse_playlist_detail_response(&bytes, collection_id)
        }
        .await;
        self.log_android_request(
            AndroidEndpoint::PlaylistDetail,
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub(crate) async fn playlist_tracks(
        &self,
        collection_id: &str,
        request: &PageRequest,
    ) -> Result<Page<Track>> {
        let collection_id = validate_collection_id(collection_id)?;
        validate_public_playlist_page(request)?;
        let result = self
            .public_playlist_page(
                "global_collection_id",
                collection_id,
                request.offset,
                request.limit,
                |bytes| {
                    parse_playlist_tracks_response(
                        bytes,
                        collection_id,
                        request.offset,
                        request.limit,
                    )
                },
            )
            .await;
        // Large offsets can elicit a generic parameter error instead of an empty
        // page. Confirm the collection and its size before treating it as EOF.
        if request.offset > 0
            && matches!(&result, Err(e) if e.details["error_code"] == 20010)
            && let Ok(playlist) = self.playlist_detail(collection_id).await
            && let Some(total) = playlist.track_count
            && u64::from(request.offset) >= total
        {
            return Ok(Page {
                items: vec![],
                pagination: PageMeta {
                    limit: request.limit,
                    offset: request.offset,
                    total: Some(total),
                    has_more: false,
                    next_offset: None,
                    extensions: Extensions::from([(
                        "collection_id".to_owned(),
                        json!(collection_id),
                    )]),
                },
            });
        }
        result
    }

    async fn public_playlist_page<T>(
        &self,
        field: &'static str,
        id: &str,
        offset: u32,
        limit: u32,
        parse: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let identity = self.registered_device().await?;
        let clienttime = unix_seconds_now();
        let mut parameters = BTreeMap::from([
            ("appid", ANDROID_APP_ID.to_string()),
            ("area_code", "1".to_owned()),
            ("begin_idx", offset.to_string()),
            ("clienttime", clienttime.to_string()),
            ("clientver", ANDROID_CLIENT_VERSION.to_string()),
            ("dfid", identity.dfid().to_owned()),
            ("extend_fields", "abtags,hot_cmt,popularization".to_owned()),
            (field, id.to_owned()),
            ("mid", identity.mid.clone()),
            ("mode", "1".to_owned()),
            ("pagesize", limit.to_string()),
            ("personal_switch", "1".to_owned()),
            ("plat", "1".to_owned()),
            ("type", "1".to_owned()),
            ("uuid", "-".to_owned()),
        ]);
        parameters.insert(
            "signature",
            android_signature_for_parameters(&parameters, &[]),
        );
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .android_get(PLAYLIST_TRACKS_ENDPOINT, clienttime, &identity)
                .query(&parameters)
                .send()
                .await
                .map_err(kugou_network_error)?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou playlist tracks").await?;
            parse(&bytes)
        }
        .await;
        self.log_upstream_request(
            "playlist_tracks",
            "gateway.kugou.com",
            "/pubsongs/v2/get_other_list_file_nofilt",
            http_status,
            started,
            0,
            false,
            &outcome,
        );
        outcome
    }

    pub(crate) async fn lyrics(&self, album_audio_id: u64) -> Result<Lyrics> {
        let track = self.track_detail(album_audio_id).await?;
        let hash = track
            .extensions
            .get("hash")
            .and_then(Value::as_str)
            .ok_or_else(|| kugou_upstream_error("KuGou track detail omitted the lyric hash"))?;
        let duration = track
            .duration_ms
            .ok_or_else(|| kugou_upstream_error("KuGou track detail omitted lyric duration"))?;
        let keyword = lyric_search_keyword(&track);
        let (candidate, search_diagnostics) = self
            .search_lyric_candidate(album_audio_id, hash, duration, &keyword)
            .await?;

        let krc = self
            .download_lyric(&candidate, RequestedLyricFormat::Krc)
            .await;
        let lrc = self
            .download_lyric(&candidate, RequestedLyricFormat::Lrc)
            .await;
        map_lyrics(album_audio_id, candidate, search_diagnostics, krc, lrc)
    }

    pub(crate) async fn stream(
        &self,
        track: &Track,
        request: &StreamRequest,
    ) -> Result<MediaStream> {
        let resolution = self.resolve_media(track, request, true).await?;
        let url = resolution.url.clone().ok_or_else(|| {
            media_permission_error(request, &resolution.privilege, &resolution.tracker)
        })?;
        Ok(MediaStream {
            url,
            backup_urls: resolution.backup_urls,
            headers: BTreeMap::new(),
            expires_at: None,
            format: resolution.spec.format.clone(),
            codec: resolution.spec.format.clone(),
            bitrate: resolution
                .tracker
                .bit_rate
                .as_ref()
                .and_then(FlexibleInteger::as_u64)
                .or(resolution.spec.bitrate),
            size: resolution
                .trial
                .as_ref()
                .and_then(|_| trial_size_from_offsets(resolution.tracker.hash_offset.as_ref()))
                .or_else(|| {
                    resolution
                        .tracker
                        .file_size
                        .as_ref()
                        .and_then(FlexibleInteger::as_u64)
                })
                .or(resolution.spec.size),
            duration_ms: resolution
                .tracker
                .time_length
                .as_ref()
                .and_then(FlexibleInteger::as_u64)
                .and_then(|seconds| seconds.checked_mul(1_000))
                .or(resolution.spec.duration_ms)
                .or(track.duration_ms),
            requested_quality: resolution.spec.requested_quality,
            actual_quality: resolution.spec.actual_quality,
            trial: resolution.trial,
            origin_track: Some(track.resource_ref.clone()),
            resolved_track: track.resource_ref.clone(),
            resolved_platform: Platform::Kugou,
            match_score: Some(1.0),
            attempts: Vec::new(),
        })
    }

    pub(crate) async fn download(
        &self,
        track: &Track,
        request: &StreamRequest,
    ) -> Result<MediaDownload> {
        let resolution = self.resolve_media(track, request, false).await?;
        let available = resolution.url.is_some();
        let message = (!available)
            .then(|| {
                nonempty(&resolution.privilege.popup.title)
                    .or_else(|| nonempty(&resolution.privilege.popup.content))
                    .map(str::to_owned)
            })
            .flatten()
            .or_else(|| {
                (!available).then(|| "KuGou did not return a full downloadable file".to_owned())
            });
        let mut extensions = Extensions::new();
        extensions.insert(
            "privilege".to_owned(),
            privilege_diagnostics(&resolution.privilege),
        );
        extensions.insert(
            "tracker".to_owned(),
            tracker_diagnostics(&resolution.tracker),
        );
        extensions.insert(
            "trial".to_owned(),
            json!(trial_from_offsets(
                resolution.tracker.hash_offset.as_ref().or(resolution
                    .privilege
                    .trans_param
                    .hash_offset
                    .as_ref())
            )),
        );
        Ok(MediaDownload {
            track_ref: track.resource_ref.clone(),
            platform: Platform::Kugou,
            available,
            url: resolution.url,
            headers: BTreeMap::new(),
            expires_at: None,
            format: resolution.spec.format.clone(),
            codec: resolution.spec.format,
            bitrate: resolution.spec.bitrate,
            size: resolution.spec.size,
            duration_ms: resolution.spec.duration_ms.or(track.duration_ms),
            requested_quality: resolution.spec.requested_quality,
            actual_quality: resolution.spec.actual_quality,
            platform_code: Some(resolution.tracker.status),
            fee: resolution
                .privilege
                .pay_type
                .as_ref()
                .and_then(FlexibleInteger::as_u64)
                .and_then(|value| i64::try_from(value).ok()),
            message,
            extensions,
        })
    }

    async fn resolve_media(
        &self,
        track: &Track,
        request: &StreamRequest,
        allow_trial: bool,
    ) -> Result<MediaResolution> {
        let album_audio_id = canonical_track_id(track)?;
        let hydrated_track = if track
            .extensions
            .get("qualities")
            .and_then(Value::as_object)
            .is_none()
        {
            Some(self.track_detail(album_audio_id).await?)
        } else {
            None
        };
        let media_track = hydrated_track.as_ref().unwrap_or(track);
        let album_id = canonical_album_id(media_track)?;
        let spec = select_media_spec(media_track, request)?;
        let privilege = self
            .media_privilege(album_audio_id, album_id, &spec.hash)
            .await?;
        let mut tracker = self.tracker(album_audio_id, album_id, &spec, false).await?;
        let mut used_trial = false;
        if tracker.status != 1 && allow_trial {
            tracker = self.tracker(album_audio_id, album_id, &spec, true).await?;
            used_trial = tracker.status == 1;
        }
        let (url, backup_urls) = map_tracker_urls(&tracker)?;
        if tracker.status == 1 && url.is_none() {
            return Err(kugou_upstream_error(
                "KuGou tracker reported success without a media URL",
            ));
        }
        let trial = used_trial
            .then(|| {
                trial_from_offsets(
                    tracker
                        .hash_offset
                        .as_ref()
                        .or(privilege.trans_param.hash_offset.as_ref()),
                )
            })
            .flatten();
        Ok(MediaResolution {
            spec,
            url,
            backup_urls,
            trial,
            privilege,
            tracker,
        })
    }

    async fn media_privilege(
        &self,
        album_audio_id: u64,
        album_id: u64,
        hash: &str,
    ) -> Result<PrivilegeResource> {
        let identity = self.registered_device().await?;
        let request = PrivilegeRequest {
            appid: ANDROID_APP_ID,
            area_code: 1,
            behavior: "play",
            clientver: ANDROID_CLIENT_VERSION,
            need_hash_offset: 1,
            relate: 1,
            support_verify: 1,
            resource: [PrivilegeIdentity {
                resource_type: "audio",
                page_id: 0,
                hash,
                album_id,
            }],
            qualities: [
                "128",
                "320",
                "flac",
                "high",
                "viper_atmos",
                "viper_tape",
                "viper_clear",
                "super",
                "multitrack",
            ],
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .post_android(AndroidEndpoint::Privilege, &request, &identity)
                .await?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou media privilege").await?;
            parse_privilege_response(&bytes, album_audio_id, album_id, hash)
        }
        .await;
        self.log_android_request(AndroidEndpoint::Privilege, http_status, started, &outcome);
        outcome
    }

    async fn tracker(
        &self,
        album_audio_id: u64,
        album_id: u64,
        spec: &SelectedMediaSpec,
        free_part: bool,
    ) -> Result<TrackerEnvelope> {
        let identity = self.registered_device().await?;
        let clienttime = unix_seconds_now();
        let hash = spec.hash.to_ascii_lowercase();
        let key = md5_hex(format!(
            "{hash}{TRACKER_KEY_SALT}{ANDROID_APP_ID}{}0",
            identity.mid
        ));
        let parameters = BTreeMap::from([
            ("IsFreePart", u8::from(free_part).to_string()),
            ("album_audio_id", album_audio_id.to_string()),
            ("album_id", album_id.to_string()),
            ("appid", ANDROID_APP_ID.to_string()),
            ("area_code", "1".to_owned()),
            ("behavior", "play".to_owned()),
            ("cdnBackup", "1".to_owned()),
            ("clienttime", clienttime.to_string()),
            ("clientver", "11430".to_owned()),
            ("cmd", "26".to_owned()),
            ("dfid", identity.dfid().to_owned()),
            ("hash", hash.clone()),
            ("key", key.clone()),
            ("mid", identity.mid.clone()),
            ("module", String::new()),
            ("page_id", "151369488".to_owned()),
            ("pid", "2".to_owned()),
            ("pidversion", "3001".to_owned()),
            ("ppage_id", "463467626,350369493,788954147".to_owned()),
            ("quality", spec.tracker_quality.to_owned()),
            ("ssa_flag", "is_fromtrack".to_owned()),
            ("uuid", "-".to_owned()),
            ("version", "11430".to_owned()),
        ]);
        let query = TrackerQuery {
            is_free_part: u8::from(free_part),
            album_audio_id,
            album_id,
            appid: ANDROID_APP_ID,
            area_code: 1,
            behavior: "play",
            cdn_backup: 1,
            clienttime,
            clientver: 11430,
            cmd: 26,
            dfid: identity.dfid(),
            hash: &hash,
            key,
            mid: &identity.mid,
            module: "",
            page_id: 151_369_488,
            pid: 2,
            pidversion: 3001,
            ppage_id: "463467626,350369493,788954147",
            quality: spec.tracker_quality,
            ssa_flag: "is_fromtrack",
            uuid: "-",
            version: 11430,
            signature: android_signature_for_parameters(&parameters, &[]),
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .android_get(TRACKER_ENDPOINT, clienttime, &identity)
                .header("x-router", "trackercdn.kugou.com")
                .query(&query)
                .send()
                .await
                .map_err(kugou_network_error)?;
            http_status = Some(response.status());
            if response.headers().contains_key("ssa-code") {
                return Err(TuneWeaveError::new(
                    ErrorCode::PermissionDenied,
                    "KuGou tracker requires additional verification",
                )
                .with_platform(Platform::Kugou)
                .with_details(json!({ "verification_required": true })));
            }
            let bytes = read_bounded_response(response, "KuGou media tracker").await?;
            parse_tracker_response(&bytes, &spec.hash)
        }
        .await;
        self.log_upstream_request(
            if free_part {
                "media_tracker_trial"
            } else {
                "media_tracker"
            },
            "gateway.kugou.com",
            "/v5/url",
            http_status,
            started,
            u8::from(free_part),
            free_part,
            &outcome,
        );
        outcome
    }

    async fn search_lyric_candidate(
        &self,
        album_audio_id: u64,
        hash: &str,
        duration: u64,
        keyword: &str,
    ) -> Result<(LyricCandidate, Value)> {
        let identity = self.registered_device().await?;
        let parameters = BTreeMap::from([
            ("album_audio_id", album_audio_id.to_string()),
            ("appid", ANDROID_APP_ID.to_string()),
            ("clientver", ANDROID_CLIENT_VERSION.to_string()),
            ("duration", duration.to_string()),
            ("hash", hash.to_owned()),
            ("keyword", keyword.to_owned()),
            ("lrctxt", "1".to_owned()),
            ("man", "no".to_owned()),
        ]);
        let query = LyricSearchQuery {
            album_audio_id,
            appid: ANDROID_APP_ID,
            clientver: ANDROID_CLIENT_VERSION,
            duration,
            hash,
            keyword,
            lrctxt: 1,
            man: "no",
            signature: android_signature_for_parameters(&parameters, &[]),
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .android_get(LYRIC_SEARCH_ENDPOINT, unix_seconds_now(), &identity)
                .query(&query)
                .send()
                .await
                .map_err(kugou_network_error)?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou lyric search").await?;
            parse_lyric_search_response(&bytes)
        }
        .await;
        self.log_upstream_request(
            "lyric_search",
            "lyrics.kugou.com",
            "/v1/search",
            http_status,
            started,
            0,
            false,
            &outcome,
        );
        outcome
    }

    async fn download_lyric(
        &self,
        candidate: &LyricCandidate,
        format: RequestedLyricFormat,
    ) -> Result<DecodedLyric> {
        let identity = self.registered_device().await?;
        let clienttime = unix_seconds_now();
        let parameters = BTreeMap::from([
            ("accesskey", candidate.accesskey.clone()),
            ("appid", ANDROID_APP_ID.to_string()),
            ("charset", "utf8".to_owned()),
            ("client", "android".to_owned()),
            ("clienttime", clienttime.to_string()),
            ("clientver", ANDROID_CLIENT_VERSION.to_string()),
            ("dfid", identity.dfid().to_owned()),
            ("fmt", format.as_str().to_owned()),
            ("id", candidate.id.clone()),
            ("mid", identity.mid.clone()),
            ("uuid", "-".to_owned()),
            ("ver", "1".to_owned()),
        ]);
        let query = LyricDownloadQuery {
            accesskey: &candidate.accesskey,
            appid: ANDROID_APP_ID,
            charset: "utf8",
            client: "android",
            clienttime,
            clientver: ANDROID_CLIENT_VERSION,
            dfid: identity.dfid(),
            fmt: format.as_str(),
            id: &candidate.id,
            mid: &identity.mid,
            uuid: "-",
            ver: 1,
            signature: android_signature_for_parameters(&parameters, &[]),
        };
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self
                .android_get(LYRIC_DOWNLOAD_ENDPOINT, clienttime, &identity)
                .query(&query)
                .send()
                .await
                .map_err(kugou_network_error)?;
            http_status = Some(response.status());
            let bytes = read_bounded_response(response, "KuGou lyric download").await?;
            parse_lyric_download_response(&bytes, candidate, format)
        }
        .await;
        self.log_upstream_request(
            format.log_operation(),
            "lyrics.kugou.com",
            "/download",
            http_status,
            started,
            0,
            false,
            &outcome,
        );
        outcome
    }

    fn log_android_request<T>(
        &self,
        endpoint: AndroidEndpoint,
        http_status: Option<StatusCode>,
        started: Instant,
        outcome: &Result<T>,
    ) {
        self.log_upstream_request(
            endpoint.log_operation(),
            "gateway.kugou.com",
            endpoint.path(),
            http_status,
            started,
            0,
            false,
            outcome,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn log_upstream_request<T>(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        retry_count: u8,
        fallback: bool,
        outcome: &Result<T>,
    ) {
        let (business_class, outcome) = kugou_upstream_classification(outcome);
        UpstreamRequestSummary {
            provider: Platform::Kugou,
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

    fn android_get(
        &self,
        endpoint: &'static str,
        clienttime: u64,
        identity: &KugouDeviceIdentity,
    ) -> reqwest::RequestBuilder {
        self.http
            .get(endpoint)
            .header("dfid", identity.dfid())
            .header("clienttime", clienttime)
            .header("mid", &identity.mid)
            .header("kg-rc", "1")
            .header("kg-thash", "5d816a0")
            .header("kg-rec", "1")
            .header("kg-rf", "B9EDA08A64250DEFFBCADDEE00F8F25F")
            .header("user-agent", ANDROID_USER_AGENT)
    }

    async fn post_android<T: Serialize>(
        &self,
        endpoint: AndroidEndpoint,
        body: &T,
        identity: &KugouDeviceIdentity,
    ) -> Result<reqwest::Response> {
        let body = serde_json::to_vec(body).map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to serialize KuGou request",
            )
            .with_platform(Platform::Kugou)
        })?;
        let clienttime = unix_seconds_now();
        let signature =
            android_signature_with_identity(identity.dfid(), &identity.mid, clienttime, &body);
        let query = AndroidQuery {
            dfid: identity.dfid(),
            mid: &identity.mid,
            uuid: "-",
            appid: ANDROID_APP_ID,
            clientver: ANDROID_CLIENT_VERSION,
            clienttime,
            signature,
        };
        let target = format!("{ANDROID_GATEWAY}{}", endpoint.path());
        #[cfg(test)]
        let target = self
            .login_test_origin
            .as_ref()
            .map(|origin| origin.join(endpoint.path()).unwrap().to_string())
            .unwrap_or(target);
        let mut request = self
            .http
            .post(target)
            .header("x-router", endpoint.router())
            .header(CONTENT_TYPE, "application/json")
            .header("dfid", identity.dfid())
            .header("clienttime", clienttime)
            .header("mid", &identity.mid)
            .header("kg-rc", "1")
            .header("kg-thash", "5d816a0")
            .header("kg-rec", "1")
            .header("kg-rf", "B9EDA08A64250DEFFBCADDEE00F8F25F")
            .header("user-agent", ANDROID_USER_AGENT)
            .query(&query)
            .body(body);
        if let Some(kg_tid) = endpoint.kg_tid() {
            request = request.header("kg-tid", kg_tid);
        }
        request.send().await.map_err(kugou_network_error)
    }
}

fn kugou_upstream_classification<T>(
    outcome: &Result<T>,
) -> (UpstreamBusinessClass, UpstreamOutcome) {
    match outcome {
        Ok(_) => (UpstreamBusinessClass::Success, UpstreamOutcome::Success),
        Err(error) => {
            let business_class = if error
                .details
                .get("platform_code")
                .and_then(Value::as_i64)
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
    }
}

fn parse_search_response(bytes: &[u8]) -> Result<KugouSearchPage> {
    let envelope: KugouSearchEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou search returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 1 || envelope.error_code != 0 {
        return Err(kugou_business_error(
            "KuGou search rejected the request",
            envelope.status,
            envelope.error_code,
            &envelope.error_msg,
        ));
    }
    let data = envelope
        .data
        .ok_or_else(|| kugou_upstream_error("KuGou search response omitted data"))?;
    let reported_page_size = data.pagesize.as_ref().and_then(FlexibleInteger::as_u64);
    let reported_page = data.page.as_ref().and_then(FlexibleInteger::as_u64);
    let total = data
        .total
        .as_ref()
        .and_then(FlexibleInteger::as_u64)
        .ok_or_else(|| kugou_upstream_error("KuGou search response omitted a valid total"))?;
    let tracks = data
        .lists
        .into_iter()
        .map(map_search_track)
        .collect::<Result<Vec<_>>>()?;
    if reported_page == Some(0) || reported_page_size == Some(0) && !tracks.is_empty() {
        return Err(kugou_upstream_error(
            "KuGou search returned inconsistent pagination",
        ));
    }
    Ok(KugouSearchPage { total, tracks })
}

fn parse_track_metadata(bytes: &[u8], album_audio_id: u64) -> Result<TrackMetadata> {
    let envelope: TrackMetadataEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou track detail returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 1 || envelope.error_code != 0 {
        return Err(kugou_business_error(
            "KuGou track detail rejected the request",
            envelope.status,
            envelope.error_code,
            &envelope.msg,
        ));
    }
    let [metadata] = <[TrackMetadata; 1]>::try_from(envelope.data).map_err(|_| {
        kugou_upstream_error("KuGou track detail returned an unexpected result count")
    })?;
    if metadata.status != 1 {
        return Err(kugou_upstream_error(
            "KuGou track detail did not resolve the requested identity",
        ));
    }
    let returned_id = metadata
        .base
        .as_ref()
        .and_then(|base| base.album_audio_id.as_ref())
        .and_then(FlexibleInteger::as_u64);
    if returned_id != Some(album_audio_id) {
        return Err(kugou_upstream_error(
            "KuGou track detail returned a mismatched album audio identity",
        ));
    }
    Ok(metadata)
}

fn parse_audio_metadata(bytes: &[u8], audio_id: &str) -> Result<AudioMetadata> {
    let envelope: AudioMetadataEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou audio metadata returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 1 || envelope.error_code != 0 || envelope.errcode != 0 {
        let code = if envelope.error_code != 0 {
            envelope.error_code
        } else {
            envelope.errcode
        };
        return Err(kugou_business_error(
            "KuGou audio metadata rejected the request",
            envelope.status,
            code,
            &envelope.errmsg,
        ));
    }
    let [audio] = <[AudioMetadata; 1]>::try_from(envelope.data).map_err(|_| {
        kugou_upstream_error("KuGou audio metadata returned an unexpected result count")
    })?;
    let returned_id = audio
        .audio_id
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    if returned_id.as_deref() != Some(audio_id) {
        return Err(kugou_upstream_error(
            "KuGou audio metadata returned a mismatched audio identity",
        ));
    }
    if nonempty(&audio.audio_name).is_none()
        || nonempty(&audio.hash)
            .or_else(|| nonempty(&audio.hash_128))
            .is_none()
    {
        return Err(kugou_upstream_error(
            "KuGou audio metadata omitted required base metadata",
        ));
    }
    Ok(audio)
}

pub(crate) fn validate_collection_id(value: &str) -> Result<&str> {
    let trimmed = value.trim();
    if trimmed != value {
        return Err(kugou_invalid_media_request(
            "KuGou public playlist ID must be a canonical global_collection_id",
        ));
    }
    let value = trimmed;
    if value.len() < "collection_0_0_0_0".len()
        || value.len() > 160
        || !value.starts_with("collection_")
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(kugou_invalid_media_request(
            "KuGou public playlist ID must be a canonical global_collection_id",
        ));
    }
    Ok(value)
}

fn validate_public_playlist_page(request: &PageRequest) -> Result<()> {
    if !(1..=100).contains(&request.limit) {
        return Err(kugou_invalid_media_request(
            "KuGou public playlist limit must be between 1 and 100",
        ));
    }
    if request.account.is_some() {
        return Err(kugou_invalid_media_request(
            "KuGou public playlists do not accept an account",
        ));
    }
    Ok(())
}

fn parse_playlist_detail_response(bytes: &[u8], collection_id: &str) -> Result<Playlist> {
    let envelope: PlaylistDetailEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou playlist detail returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 1 || envelope.error_code != 0 {
        let mut error = kugou_business_error(
            "KuGou playlist detail rejected the request",
            envelope.status,
            envelope.error_code,
            envelope
                .errmsg
                .as_ref()
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        error.details["status"] = json!(envelope.status);
        error.details["error_code"] = json!(envelope.error_code);
        return Err(error);
    }
    if envelope.data.len() != 1 {
        return Err(kugou_upstream_error(
            "KuGou playlist detail returned an unexpected result count",
        )
        .with_details(json!({ "returned": envelope.data.len() })));
    }
    map_playlist_info(
        envelope
            .data
            .into_iter()
            .next()
            .expect("validated one playlist result"),
        collection_id,
    )
}

fn map_playlist_info(info: KugouPlaylistInfo, collection_id: &str) -> Result<Playlist> {
    validate_playlist_identity(&info, collection_id)?;
    let name = nonempty(&info.name)
        .ok_or_else(|| kugou_upstream_error("KuGou playlist detail omitted a name"))?;
    let resource_ref = ResourceRef::new(Platform::Kugou, collection_id.to_owned())
        .map_err(|_| kugou_upstream_error("KuGou playlist identity was invalid"))?;
    let creator_id = info
        .list_create_userid
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    let creator_name = nonempty(&info.list_create_username);
    let creator = (creator_id.is_some() || creator_name.is_some()).then(|| ArtistSummary {
        resource_ref: creator_id
            .as_deref()
            .and_then(|id| ResourceRef::new(Platform::Kugou, id.to_owned()).ok()),
        name: creator_name.unwrap_or("").to_owned(),
    });
    let mut tags = Vec::new();
    for tag in &info.musiclib_tags {
        if let Some(name) = nonempty(&tag.tag_name)
            && !tags.iter().any(|existing| existing == name)
        {
            tags.push(name.to_owned());
        }
    }
    for name in info.tags.split(',').filter_map(nonempty) {
        if !tags.iter().any(|existing| existing == name) {
            tags.push(name.to_owned());
        }
    }
    let mut extensions = Extensions::from([
        ("public".to_owned(), json!(true)),
        (
            "privacy".to_owned(),
            json!(info.is_pri.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "published".to_owned(),
            json!(info.is_publish.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "dropped".to_owned(),
            json!(info.is_drop.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "status".to_owned(),
            json!(info.status.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "code".to_owned(),
            json!(info.code.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "collection_count".to_owned(),
            json!(
                info.collect_total
                    .as_ref()
                    .and_then(FlexibleInteger::as_u64)
            ),
        ),
        (
            "special_id".to_owned(),
            json!(info.specialid.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "list_id".to_owned(),
            json!(info.listid.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "list_create_id".to_owned(),
            json!(
                info.list_create_listid
                    .as_ref()
                    .and_then(FlexibleInteger::as_u64)
            ),
        ),
        (
            "source".to_owned(),
            json!(info.source.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        (
            "publish_date".to_owned(),
            json!(nonempty(&info.publish_date)),
        ),
        (
            "tag_metadata".to_owned(),
            json!(
                info.musiclib_tags
                    .iter()
                    .map(|tag| json!({
                        "id": tag.tag_id.as_ref().and_then(FlexibleInteger::as_u64),
                        "parent_id": tag.parent_id.as_ref().and_then(FlexibleInteger::as_u64),
                        "name": nonempty(&tag.tag_name),
                        "extra": tag.extra
                    }))
                    .collect::<Vec<_>>()
            ),
        ),
    ]);
    if !info.extra.is_empty() {
        extensions.insert("platform_extra".to_owned(), json!(info.extra));
    }
    Ok(Playlist {
        resource_ref,
        platform: Platform::Kugou,
        id: collection_id.to_owned(),
        name: name.to_owned(),
        description: nonempty(&info.intro).unwrap_or("").to_owned(),
        cover_url: normalize_image_url(&info.pic),
        creator,
        track_count: info.count.as_ref().and_then(FlexibleInteger::as_u64),
        tags,
        subscribed: None,
        created_at: info
            .create_time
            .as_ref()
            .and_then(FlexibleInteger::as_nonempty_string),
        updated_at: info
            .update_time
            .as_ref()
            .and_then(FlexibleInteger::as_nonempty_string),
        extensions,
    })
}

fn validate_playlist_identity(info: &KugouPlaylistInfo, collection_id: &str) -> Result<()> {
    if info.global_collection_id != collection_id {
        return Err(kugou_upstream_error(
            "KuGou playlist detail returned a mismatched collection identity",
        ));
    }
    for related in [&info.parent_global_collection_id, &info.list_create_gid] {
        if let Some(related) = nonempty(related)
            && related != collection_id
        {
            return Err(kugou_upstream_error(
                "KuGou playlist detail returned conflicting collection identities",
            ));
        }
    }
    Ok(())
}

fn playlist_track_data(bytes: &[u8]) -> Result<KugouPlaylistTrackData> {
    let envelope: PlaylistTracksEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou playlist tracks returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 1 || envelope.error_code != 0 {
        let mut error = kugou_business_error(
            "KuGou playlist tracks rejected the request",
            envelope.status,
            envelope.error_code,
            &envelope.errmsg,
        );
        error.details["status"] = json!(envelope.status);
        error.details["error_code"] = json!(envelope.error_code);
        return Err(error);
    }
    envelope
        .data
        .ok_or_else(|| kugou_upstream_error("KuGou playlist tracks omitted data"))
}

fn parse_playlist_tracks_response(
    bytes: &[u8],
    collection_id: &str,
    offset: u32,
    limit: u32,
) -> Result<Page<Track>> {
    let data = playlist_track_data(bytes)?;
    let returned_offset = data
        .begin_idx
        .as_ref()
        .and_then(FlexibleInteger::as_u64)
        .ok_or_else(|| kugou_upstream_error("KuGou playlist tracks omitted begin_idx"))?;
    let returned_limit = data
        .pagesize
        .as_ref()
        .and_then(FlexibleInteger::as_u64)
        .ok_or_else(|| kugou_upstream_error("KuGou playlist tracks omitted pagesize"))?;
    let total = data
        .count
        .as_ref()
        .and_then(FlexibleInteger::as_u64)
        .ok_or_else(|| kugou_upstream_error("KuGou playlist tracks omitted count"))?;
    if returned_offset != u64::from(offset)
        || returned_limit > u64::from(limit)
        || (returned_limit == 0 && !data.songs.is_empty())
    {
        return Err(
            kugou_upstream_error("KuGou playlist tracks returned mismatched pagination")
                .with_details(json!({
                    "requested_offset": offset,
                    "returned_offset": returned_offset,
                    "requested_limit": limit,
                    "returned_limit": returned_limit
                })),
        );
    }
    if let Some(list_info) = data.list_info.as_ref() {
        if nonempty(&list_info.global_collection_id).is_some() {
            validate_playlist_identity(list_info, collection_id)?;
        }
        if let Some(info_count) = list_info.count.as_ref().and_then(FlexibleInteger::as_u64)
            && info_count != total
        {
            return Err(kugou_upstream_error(
                "KuGou playlist tracks returned conflicting total counts",
            ));
        }
    }
    if data.songs.len() > usize::try_from(returned_limit).unwrap_or(usize::MAX) {
        return Err(kugou_upstream_error(
            "KuGou playlist tracks exceeded the requested page size",
        ));
    }
    let end = u64::from(offset)
        .checked_add(u64::try_from(data.songs.len()).unwrap_or(u64::MAX))
        .ok_or_else(|| kugou_upstream_error("KuGou playlist pagination overflowed"))?;
    if (!data.songs.is_empty() && end > total)
        || (u64::from(offset) < total && data.songs.is_empty())
    {
        return Err(kugou_upstream_error(
            "KuGou playlist tracks returned a non-progressing or out-of-range page",
        )
        .with_details(json!({
            "offset": offset,
            "returned": data.songs.len(),
            "total": total
        })));
    }
    let items = data
        .songs
        .into_iter()
        .enumerate()
        .map(|(index, song)| map_playlist_song(song, offset, index))
        .collect::<Result<Vec<_>>>()?;
    let has_more = end < total;
    let next_offset = if has_more {
        Some(u32::try_from(end).map_err(|_| {
            kugou_upstream_error("KuGou playlist next offset exceeded the unified range")
        })?)
    } else {
        None
    };
    let mut extensions = Extensions::from([
        ("collection_id".to_owned(), json!(collection_id)),
        (
            "user_id".to_owned(),
            json!(data.userid.as_ref().and_then(FlexibleInteger::as_u64)),
        ),
        ("popularization".to_owned(), data.popularization),
    ]);
    if !data.extra.is_empty() {
        extensions.insert("platform_extra".to_owned(), json!(data.extra));
    }
    Ok(Page {
        items,
        pagination: PageMeta {
            limit,
            offset,
            total: Some(total),
            next_offset,
            has_more,
            extensions,
        },
    })
}

fn map_playlist_song(song: KugouPlaylistSong, offset: u32, index: usize) -> Result<Track> {
    let mix_song_id = song
        .mixsongid
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    let added_mix_song_id = song
        .add_mixsongid
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    let album_audio_id = mix_song_id
        .clone()
        .or(added_mix_song_id.clone())
        .ok_or_else(|| {
            kugou_upstream_error("KuGou playlist track omitted a stable album_audio_id")
        })?;
    if !canonical_positive_decimal(&album_audio_id) {
        return Err(kugou_upstream_error(
            "KuGou playlist track returned an invalid album_audio_id",
        ));
    }
    let name = playlist_song_title(&song)?;
    let resource_ref = ResourceRef::new(Platform::Kugou, album_audio_id.clone())
        .map_err(|_| kugou_upstream_error("KuGou playlist track identity was invalid"))?;
    let mut track = Track::new(resource_ref, name);
    track.artists = map_singers(&song.singerinfo, "");
    track.album = map_playlist_album(&song)?;
    track.duration_ms = song
        .timelen
        .as_ref()
        .and_then(FlexibleInteger::as_u64)
        .filter(|duration| *duration > 0);
    track.mv_ref = nonempty(&song.mvhash)
        .map(|hash| format!("hash:{hash}"))
        .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok());

    let mut qualities = BTreeMap::new();
    if let Some(asset) = playlist_quality_asset(
        &song.hash,
        song.size.as_ref(),
        song.bitrate.as_ref(),
        &song.extname,
    ) {
        qualities.insert("standard", asset);
        track.available_qualities.push(Quality::Standard);
    }
    for asset in &song.relate_goods {
        let Some((key, quality, mapped)) = map_playlist_related_asset(asset) else {
            continue;
        };
        if qualities.insert(key, mapped).is_none() && !track.available_qualities.contains(&quality)
        {
            track.available_qualities.push(quality);
        }
    }
    insert_optional(
        &mut track.extensions,
        "album_audio_id",
        Some(album_audio_id),
    );
    insert_optional(
        &mut track.extensions,
        "added_album_audio_id",
        added_mix_song_id.filter(|added| mix_song_id.as_ref() != Some(added)),
    );
    insert_optional(
        &mut track.extensions,
        "audio_id",
        song.audio_id
            .as_ref()
            .and_then(FlexibleInteger::as_resource_id),
    );
    insert_optional(
        &mut track.extensions,
        "hash",
        nonempty(&song.hash).map(str::to_owned),
    );
    insert_optional(
        &mut track.extensions,
        "published_at",
        nonempty(&song.publish_date).map(str::to_owned),
    );
    insert_optional(
        &mut track.extensions,
        "language",
        nonempty(&song.language).map(str::to_owned),
    );
    for (key, value) in [
        ("privilege", song.privilege.as_ref()),
        ("fee_type", song.feetype.as_ref()),
        ("file_id", song.fileid.as_ref()),
        ("sort", song.sort.as_ref()),
        ("collected_at", song.collecttime.as_ref()),
        ("album_publish", song.albuminfo.publish.as_ref()),
    ] {
        insert_optional_u64(
            &mut track.extensions,
            key,
            value.and_then(FlexibleInteger::as_u64),
        );
    }
    let position = u64::from(offset)
        .checked_add(u64::try_from(index).unwrap_or(u64::MAX))
        .ok_or_else(|| kugou_upstream_error("KuGou playlist position overflowed"))?;
    track
        .extensions
        .insert("playlist_position".to_owned(), json!(position));
    track
        .extensions
        .insert("qualities".to_owned(), json!(qualities));
    if !song.extra.is_empty() {
        track
            .extensions
            .insert("playlist_item_extra".to_owned(), json!(song.extra));
    }
    if !song.albuminfo.extra.is_empty() {
        track.extensions.insert(
            "playlist_album_extra".to_owned(),
            json!(song.albuminfo.extra),
        );
    }
    Ok(track)
}

fn playlist_song_title(song: &KugouPlaylistSong) -> Result<String> {
    let name = nonempty(&song.name)
        .ok_or_else(|| kugou_upstream_error("KuGou playlist track omitted a name"))?;
    let singer_prefix = song
        .singerinfo
        .iter()
        .filter_map(|singer| nonempty(&singer.name))
        .collect::<Vec<_>>()
        .join("、");
    if let Some((prefix, title)) = name.split_once(" - ")
        && nonempty(title).is_some()
        && (prefix == singer_prefix
            || song
                .singerinfo
                .iter()
                .filter_map(|singer| nonempty(&singer.name))
                .any(|singer| singer == prefix))
    {
        return Ok(title.trim().to_owned());
    }
    Ok(name.to_owned())
}

fn map_playlist_album(song: &KugouPlaylistSong) -> Result<Option<AlbumSummary>> {
    let nested_id = song
        .albuminfo
        .id
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    let outer_id = song
        .album_id
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    if let (Some(left), Some(right)) = (&nested_id, &outer_id)
        && left != right
    {
        return Err(kugou_upstream_error(
            "KuGou playlist track returned conflicting album identities",
        ));
    }
    let name = nonempty(&song.albuminfo.name).or_else(|| nonempty(&song.remark));
    if name.is_none() && nested_id.is_none() && outer_id.is_none() {
        return Ok(None);
    }
    let resource_ref = nested_id
        .or(outer_id)
        .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok());
    Ok(Some(AlbumSummary {
        resource_ref,
        name: name.unwrap_or("").to_owned(),
        cover_url: normalize_image_url(&song.cover),
    }))
}

fn playlist_quality_asset(
    hash: &str,
    size: Option<&FlexibleInteger>,
    bitrate: Option<&FlexibleInteger>,
    extension: &str,
) -> Option<Value> {
    let hash = nonempty(hash)?;
    Some(json!({
        "hash": hash,
        "size": size.and_then(FlexibleInteger::as_u64),
        "bitrate": bitrate
            .and_then(FlexibleInteger::as_u64)
            .map(normalize_kugou_bitrate),
        "format": nonempty(extension).unwrap_or("mp3")
    }))
}

fn map_playlist_related_asset(
    asset: &KugouPlaylistMediaAsset,
) -> Option<(&'static str, Quality, Value)> {
    let bitrate = asset.bitrate.as_ref().and_then(FlexibleInteger::as_u64)?;
    let (key, quality, format) = match bitrate {
        0..=128 => ("standard", Quality::Standard, "mp3"),
        129..=320 => ("high", Quality::High, "mp3"),
        321..=1_500 => ("lossless", Quality::Lossless, "flac"),
        _ => ("hires", Quality::Hires, "flac"),
    };
    let mut mapped = playlist_quality_asset(
        &asset.hash,
        asset.size.as_ref(),
        asset.bitrate.as_ref(),
        format,
    )?;
    let object = mapped.as_object_mut()?;
    object.insert(
        "privilege".to_owned(),
        json!(asset.privilege.as_ref().and_then(FlexibleInteger::as_u64)),
    );
    object.insert(
        "level".to_owned(),
        json!(asset.level.as_ref().and_then(FlexibleInteger::as_u64)),
    );
    if !asset.extra.is_empty() {
        object.insert("extra".to_owned(), json!(asset.extra));
    }
    Some((key, quality, mapped))
}

fn normalize_kugou_bitrate(value: u64) -> u64 {
    if value <= 10_000 {
        value.saturating_mul(1_000)
    } else {
        value
    }
}

fn map_track_detail(
    album_audio_id: u64,
    metadata: TrackMetadata,
    audio: AudioMetadata,
) -> Result<Track> {
    let base = metadata
        .base
        .ok_or_else(|| kugou_upstream_error("KuGou track detail omitted base metadata"))?;
    let name = nonempty(&base.songname)
        .ok_or_else(|| kugou_upstream_error("KuGou track detail omitted a track name"))?;
    validate_detail_consistency(&base, metadata.album_info.as_ref(), &audio)?;

    let resource_ref = ResourceRef::new(Platform::Kugou, album_audio_id.to_string())
        .map_err(|_| kugou_upstream_error("KuGou track detail returned an invalid identity"))?;
    let mut track = Track::new(resource_ref, name);
    track.artists = map_detail_artists(&metadata.authors, &base.author_name);
    track.album = map_detail_album(metadata.album_info.as_ref(), &base);
    track.duration_ms = audio.timelength.as_ref().and_then(FlexibleInteger::as_u64);
    track.isrc = nonempty(&base.isrc).map(str::to_owned);

    let standard_hash = nonempty(&audio.hash_128).or_else(|| nonempty(&audio.hash));
    let standard = detail_quality_asset(
        standard_hash,
        audio
            .filesize_128
            .as_ref()
            .and_then(FlexibleInteger::as_u64)
            .or_else(|| audio.filesize.as_ref().and_then(FlexibleInteger::as_u64)),
        audio.bitrate.as_ref().and_then(FlexibleInteger::as_u64),
        audio
            .timelength_128
            .as_ref()
            .and_then(FlexibleInteger::as_u64)
            .or(track.duration_ms),
        "mp3",
    );
    let high = detail_quality_asset(
        nonempty(&audio.hash_320),
        audio
            .filesize_320
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        Some(320),
        audio
            .timelength_320
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        "mp3",
    );
    let flac = detail_quality_asset(
        nonempty(&audio.hash_flac),
        audio
            .filesize_flac
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio
            .bitrate_flac
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio
            .timelength_flac
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        "flac",
    );
    let ape = detail_quality_asset(
        nonempty(&audio.hash_ape),
        audio
            .filesize_ape
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio.bitrate_ape.as_ref().and_then(FlexibleInteger::as_u64),
        audio
            .timelength_ape
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        "ape",
    );
    let hires = detail_quality_asset(
        nonempty(&audio.hash_high),
        audio
            .filesize_high
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio
            .bitrate_high
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio
            .timelength_high
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        "flac",
    );
    let master = detail_quality_asset(
        nonempty(&audio.hash_super),
        audio
            .filesize_super
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio
            .bitrate_super
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        audio
            .timelength_super
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        "flac",
    );
    let mut qualities = BTreeMap::new();
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "standard",
        Quality::Standard,
        standard,
    );
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "high",
        Quality::High,
        high,
    );
    let lossless = flac.or_else(|| ape.clone());
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "lossless",
        Quality::Lossless,
        lossless,
    );
    if let Some(ape) = ape {
        qualities.insert("lossless_ape", ape);
    }
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "hires",
        Quality::Hires,
        hires,
    );
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "master",
        Quality::Master,
        master,
    );

    insert_optional(
        &mut track.extensions,
        "album_audio_id",
        Some(album_audio_id.to_string()),
    );
    insert_optional(
        &mut track.extensions,
        "audio_id",
        base.audio_id
            .as_ref()
            .and_then(FlexibleInteger::as_resource_id),
    );
    insert_optional(
        &mut track.extensions,
        "hash",
        standard_hash.map(str::to_owned),
    );
    insert_optional(
        &mut track.extensions,
        "language",
        nonempty(&base.language)
            .or_else(|| nonempty(&audio.language))
            .map(str::to_owned),
    );
    insert_optional(
        &mut track.extensions,
        "published_at",
        nonempty(&base.publish_date)
            .or_else(|| {
                metadata
                    .album_info
                    .as_ref()
                    .and_then(|album| nonempty(&album.publish_date))
            })
            .map(str::to_owned),
    );
    for (key, value) in [
        ("version", base.version.as_ref()),
        ("wide_audio_id", base.wide_audio_id.as_ref()),
        ("is_publish", base.is_publish.as_ref()),
        ("provider", base.provider.as_ref()),
        ("big_pack_id", base.big_pack_id.as_ref()),
        ("final_id", base.final_id.as_ref()),
        ("similar_audio_id", base.similar_audio_id.as_ref()),
        ("is_hot", base.is_hot.as_ref()),
        ("raw_publish", base.raw_publish.as_ref()),
        ("audio_group_id", base.audio_group_id.as_ref()),
    ] {
        insert_optional_u64(
            &mut track.extensions,
            key,
            value.and_then(FlexibleInteger::as_u64),
        );
    }
    insert_optional(
        &mut track.extensions,
        "audio_name",
        nonempty(&audio.audio_name).map(str::to_owned),
    );
    insert_optional_u64(
        &mut track.extensions,
        "audio_is_publish",
        audio.is_publish.as_ref().and_then(FlexibleInteger::as_u64),
    );
    track.extensions.insert(
        "artists".to_owned(),
        json!(map_artist_diagnostics(&metadata.authors)),
    );
    track.extensions.insert(
        "classifications".to_owned(),
        json!(map_classifications(&metadata.classifications)),
    );
    if let Some(album) = metadata.album_info.as_ref() {
        track.extensions.insert(
            "album_info".to_owned(),
            json!({
                "album_id": album.album_id.as_ref().and_then(FlexibleInteger::as_u64),
                "album_name": nonempty(&album.album_name),
                "publish_date": nonempty(&album.publish_date),
                "is_publish": album.is_publish.as_ref().and_then(FlexibleInteger::as_u64),
                "category": album.category.as_ref().and_then(FlexibleInteger::as_u64),
            }),
        );
    }
    track
        .extensions
        .insert("qualities".to_owned(), json!(qualities));
    track.extensions.insert(
        "detail_backend".to_owned(),
        json!([
            "openapi.kugou.com/kmr/v2/audio",
            "kmr.service.kugou.com/v1/audio/audio"
        ]),
    );
    Ok(track)
}

fn validate_detail_consistency(
    base: &TrackMetadataBase,
    album: Option<&TrackAlbumInfo>,
    audio: &AudioMetadata,
) -> Result<()> {
    if let Some(album) = album {
        let base_album_id = base.album_id.as_ref().and_then(FlexibleInteger::as_u64);
        let detail_album_id = album.album_id.as_ref().and_then(FlexibleInteger::as_u64);
        if base_album_id.is_some() && detail_album_id.is_some() && base_album_id != detail_album_id
        {
            return Err(kugou_upstream_error(
                "KuGou track detail returned inconsistent album identities",
            ));
        }
        if let (Some(base_name), Some(detail_name)) =
            (nonempty(&base.album_name), nonempty(&album.album_name))
            && base_name != detail_name
        {
            return Err(kugou_upstream_error(
                "KuGou track detail returned inconsistent album names",
            ));
        }
    }
    let base_group = base
        .audio_group_id
        .as_ref()
        .and_then(FlexibleInteger::as_u64);
    let audio_group = audio
        .audio_group_id
        .as_ref()
        .and_then(FlexibleInteger::as_u64);
    if base_group.is_some() && audio_group.is_some() && base_group != audio_group {
        return Err(kugou_upstream_error(
            "KuGou track detail returned inconsistent audio groups",
        ));
    }
    Ok(())
}

fn map_detail_artists(authors: &[TrackAuthor], fallback: &str) -> Vec<ArtistSummary> {
    let artists = authors
        .iter()
        .filter_map(|author| {
            let base = author.base.as_ref()?;
            let name = nonempty(&base.author_name)?;
            let resource_ref = base
                .author_id
                .as_ref()
                .and_then(FlexibleInteger::as_resource_id)
                .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok());
            Some(ArtistSummary {
                resource_ref,
                name: name.to_owned(),
            })
        })
        .collect::<Vec<_>>();
    if artists.is_empty() {
        map_singers(&[], fallback)
    } else {
        artists
    }
}

fn map_detail_album(
    album: Option<&TrackAlbumInfo>,
    base: &TrackMetadataBase,
) -> Option<AlbumSummary> {
    let name = album
        .and_then(|album| nonempty(&album.album_name))
        .or_else(|| nonempty(&base.album_name))?;
    let id = album
        .and_then(|album| album.album_id.as_ref())
        .or(base.album_id.as_ref());
    Some(AlbumSummary {
        resource_ref: id
            .and_then(FlexibleInteger::as_resource_id)
            .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok()),
        name: name.to_owned(),
        cover_url: album.and_then(|album| normalize_image_url(&album.cover)),
    })
}

fn map_artist_diagnostics(authors: &[TrackAuthor]) -> Vec<Value> {
    authors
        .iter()
        .filter_map(|author| {
            let base = author.base.as_ref()?;
            Some(json!({
                "author_id": base.author_id.as_ref().and_then(FlexibleInteger::as_u64),
                "author_name": nonempty(&base.author_name),
                "is_publish": base.is_publish.as_ref().and_then(FlexibleInteger::as_u64),
                "language": nonempty(&base.language),
                "avatar": normalize_image_url(&base.avatar),
                "identity": base.identity.as_ref().and_then(FlexibleInteger::as_u64),
                "type": base.author_type.as_ref().and_then(FlexibleInteger::as_u64),
                "country": nonempty(&base.country),
                "birthday": nonempty(&base.birthday),
                "relation_sisp": author.sisp.as_ref().and_then(FlexibleInteger::as_u64),
                "relation_identity": author.identity.as_ref().and_then(FlexibleInteger::as_u64),
            }))
        })
        .collect()
}

fn map_classifications(classifications: &[TrackClassification]) -> Vec<Value> {
    classifications
        .iter()
        .map(|class| {
            json!({
                "status": class.status.as_ref().and_then(FlexibleInteger::as_u64),
                "usage": class.usage.as_ref().and_then(FlexibleInteger::as_u64),
                "type": class.class_type.as_ref().and_then(FlexibleInteger::as_u64),
                "level": class.level.as_ref().and_then(FlexibleInteger::as_u64),
            })
        })
        .collect()
}

fn detail_quality_asset(
    hash: Option<&str>,
    size: Option<u64>,
    bitrate: Option<u64>,
    duration_ms: Option<u64>,
    format: &'static str,
) -> Option<Value> {
    let hash = hash?;
    Some(json!({
        "hash": hash,
        "size": size,
        "bitrate": bitrate,
        "duration_ms": duration_ms,
        "format": format,
    }))
}

fn canonical_track_id(track: &Track) -> Result<u64> {
    if track.platform != Platform::Kugou || track.resource_ref.platform() != Platform::Kugou {
        return Err(kugou_invalid_media_request(
            "KuGou media resolution requires a KuGou track",
        ));
    }
    canonical_positive_u64(track.resource_ref.id()).ok_or_else(|| {
        kugou_invalid_media_request("KuGou media resolution requires a canonical album_audio_id")
    })
}

fn canonical_album_id(track: &Track) -> Result<u64> {
    let Some(reference) = track
        .album
        .as_ref()
        .and_then(|album| album.resource_ref.as_ref())
    else {
        return Ok(0);
    };
    if reference.platform() != Platform::Kugou {
        return Err(kugou_upstream_error(
            "KuGou track metadata contained a foreign album identity",
        ));
    }
    canonical_positive_u64(reference.id()).ok_or_else(|| {
        kugou_upstream_error("KuGou track metadata contained an invalid album identity")
    })
}

fn select_media_spec(track: &Track, request: &StreamRequest) -> Result<SelectedMediaSpec> {
    if request.variant != StreamVariant::Default {
        return Err(kugou_invalid_media_request(
            "KuGou public media only supports the default stream variant",
        ));
    }
    if request.account.is_some() {
        return Err(kugou_invalid_media_request(
            "KuGou public media does not accept an account",
        ));
    }
    if request.immersive_type.is_some() {
        return Err(kugou_invalid_media_request(
            "KuGou public media does not accept immersive_type",
        ));
    }
    if matches!(request.quality, Quality::Vinyl | Quality::Dtsx) {
        return Err(kugou_invalid_media_request(
            "KuGou does not support vinyl or DTS:X quality",
        ));
    }
    let requested_quality = request.quality;
    let target = if let Some(bitrate) = request.bitrate {
        match bitrate {
            1..=128_000 => Quality::Standard,
            128_001..=320_000 => Quality::High,
            _ => {
                return Err(kugou_invalid_media_request(
                    "KuGou public media bitrate must be between 1 and 320000",
                ));
            }
        }
    } else {
        match request.quality {
            Quality::Auto | Quality::Low | Quality::Standard => Quality::Standard,
            Quality::Higher | Quality::High => Quality::High,
            Quality::Lossless => Quality::Lossless,
            Quality::Hires => Quality::Hires,
            Quality::Master => Quality::Master,
            Quality::Surround
            | Quality::Spatial
            | Quality::Dolby
            | Quality::Vivid
            | Quality::Dtsx
            | Quality::Vinyl => {
                return Err(kugou_invalid_media_request(
                    "KuGou public media does not yet expose immersive quality families",
                ));
            }
        }
    };
    let fallbacks: &[(&str, Quality, &str, &str)] = match target {
        Quality::Master => &[
            ("master", Quality::Master, "super", "flac"),
            ("hires", Quality::Hires, "high", "flac"),
            ("lossless", Quality::Lossless, "flac", "flac"),
            ("high", Quality::High, "320", "mp3"),
            ("standard", Quality::Standard, "128", "mp3"),
        ],
        Quality::Hires => &[
            ("hires", Quality::Hires, "high", "flac"),
            ("lossless", Quality::Lossless, "flac", "flac"),
            ("high", Quality::High, "320", "mp3"),
            ("standard", Quality::Standard, "128", "mp3"),
        ],
        Quality::Lossless => &[
            ("lossless", Quality::Lossless, "flac", "flac"),
            ("high", Quality::High, "320", "mp3"),
            ("standard", Quality::Standard, "128", "mp3"),
        ],
        Quality::High => &[
            ("high", Quality::High, "320", "mp3"),
            ("standard", Quality::Standard, "128", "mp3"),
        ],
        _ => &[("standard", Quality::Standard, "128", "mp3")],
    };
    let assets = track
        .extensions
        .get("qualities")
        .and_then(Value::as_object)
        .ok_or_else(|| kugou_upstream_error("KuGou track omitted media quality metadata"))?;
    for (key, actual_quality, tracker_quality, fallback_format) in fallbacks {
        let Some(asset) = assets.get(*key).and_then(Value::as_object) else {
            continue;
        };
        let Some(hash) = asset.get("hash").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if hash.len() != 32 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(kugou_upstream_error(
                "KuGou track contained an invalid media hash",
            ));
        }
        return Ok(SelectedMediaSpec {
            requested_quality,
            actual_quality: *actual_quality,
            tracker_quality,
            hash: hash.to_ascii_uppercase(),
            size: asset.get("size").and_then(Value::as_u64),
            bitrate: asset.get("bitrate").and_then(Value::as_u64).map(|value| {
                if value <= 10_000 {
                    value.saturating_mul(1_000)
                } else {
                    value
                }
            }),
            duration_ms: asset.get("duration_ms").and_then(Value::as_u64),
            format: asset
                .get("format")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| Some((*fallback_format).to_owned())),
        });
    }
    Err(TuneWeaveError::new(
        ErrorCode::ResourceNotFound,
        "KuGou track has no media asset for the requested quality",
    )
    .with_platform(Platform::Kugou))
}

fn parse_privilege_response(
    bytes: &[u8],
    album_audio_id: u64,
    album_id: u64,
    hash: &str,
) -> Result<PrivilegeResource> {
    let envelope: PrivilegeEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou media privilege returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 1 || envelope.error_code != 0 {
        return Err(kugou_business_error(
            "KuGou media privilege rejected the request",
            envelope.status,
            envelope.error_code,
            &envelope.message,
        ));
    }
    let [resource] = <[PrivilegeResource; 1]>::try_from(envelope.data).map_err(|_| {
        kugou_upstream_error("KuGou media privilege returned an unexpected result count")
    })?;
    let returned_album_audio_id = resource
        .album_audio_id
        .as_ref()
        .and_then(FlexibleInteger::as_u64);
    let returned_album_id = resource.album_id.as_ref().and_then(FlexibleInteger::as_u64);
    if resource.resource_type != "audio"
        || returned_album_audio_id != Some(album_audio_id)
        || returned_album_id != Some(album_id)
        || !resource.hash.eq_ignore_ascii_case(hash)
    {
        return Err(kugou_upstream_error(
            "KuGou media privilege returned mismatched media identities",
        ));
    }
    Ok(resource)
}

fn parse_tracker_response(bytes: &[u8], requested_hash: &str) -> Result<TrackerEnvelope> {
    let tracker: TrackerEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou media tracker returned malformed JSON").with_source(&error)
    })?;
    if !matches!(tracker.status, 1 | 2) {
        return Err(
            kugou_upstream_error("KuGou media tracker rejected the request").with_details(json!({
                "platform_code": tracker.status,
            })),
        );
    }
    if tracker.status == 1 && !tracker.hash.eq_ignore_ascii_case(requested_hash) {
        return Err(kugou_upstream_error(
            "KuGou media tracker returned a mismatched media hash",
        ));
    }
    if tracker.status != 1 && (!tracker.url.is_empty() || !tracker.backup_url.is_empty()) {
        return Err(kugou_upstream_error(
            "KuGou media tracker returned URLs for a rejected request",
        ));
    }
    Ok(tracker)
}

fn map_tracker_urls(tracker: &TrackerEnvelope) -> Result<(Option<String>, Vec<String>)> {
    if tracker.status != 1 {
        return Ok((None, Vec::new()));
    }
    let mut seen = BTreeSet::new();
    let mut urls = Vec::new();
    for url in tracker.url.iter().chain(&tracker.backup_url) {
        let url = normalize_media_url(url)?;
        if seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    let primary = urls.first().cloned();
    let backups = urls.into_iter().skip(1).collect();
    Ok((primary, backups))
}

fn normalize_media_url(value: &str) -> Result<String> {
    let value = nonempty(value)
        .ok_or_else(|| kugou_upstream_error("KuGou media tracker returned an empty URL"))?;
    let parsed = tuneweave_core::validate_upstream_media_url(value).map_err(|error| {
        kugou_upstream_error("KuGou media tracker returned an invalid URL").with_source(&error)
    })?;
    // Preserve known legacy normalization, but never rewrite a new producer CDN's
    // protocol: it may be part of the signature or only support the returned transport.
    let legacy = parsed
        .host_str()
        .is_some_and(|host| host == "kugou.com" || host.ends_with(".kugou.com"));
    let value = if parsed.scheme() == "http" && legacy {
        format!("https{}", &value[4..])
    } else {
        value.to_owned()
    };
    Ok(value)
}

fn trial_from_offsets(offset: Option<&HashOffset>) -> Option<TrialWindow> {
    let offset = offset?;
    let start_ms = offset.start_ms.as_ref().and_then(FlexibleInteger::as_u64)?;
    let end_ms = offset.end_ms.as_ref().and_then(FlexibleInteger::as_u64)?;
    (end_ms > start_ms).then_some(TrialWindow { start_ms, end_ms })
}

fn trial_size_from_offsets(offset: Option<&HashOffset>) -> Option<u64> {
    let offset = offset?;
    let start = offset
        .start_byte
        .as_ref()
        .and_then(FlexibleInteger::as_u64)?;
    let end = offset.end_byte.as_ref().and_then(FlexibleInteger::as_u64)?;
    (end >= start).then(|| end.saturating_sub(start).saturating_add(1))
}

fn privilege_diagnostics(resource: &PrivilegeResource) -> Value {
    json!({
        "audio_id": resource.id.as_ref().and_then(FlexibleInteger::as_u64),
        "album_audio_id": resource.album_audio_id.as_ref().and_then(FlexibleInteger::as_u64),
        "name": nonempty(&resource.name),
        "level": resource.level.as_ref().and_then(FlexibleInteger::as_u64),
        "quality": nonempty(&resource.quality),
        "expires_in_seconds": resource.expire.as_ref().and_then(FlexibleInteger::as_u64),
        "publish": resource.publish.as_ref().and_then(FlexibleInteger::as_u64),
        "is_publish": resource.is_publish.as_ref().and_then(FlexibleInteger::as_u64),
        "privilege": resource.privilege.as_ref().and_then(FlexibleInteger::as_u64),
        "status": resource.status.as_ref().and_then(FlexibleInteger::as_u64),
        "fail_process": resource.fail_process.as_ref().and_then(FlexibleInteger::as_u64),
        "pay_type": resource.pay_type.as_ref().and_then(FlexibleInteger::as_u64),
        "price": resource.price.as_ref().and_then(FlexibleInteger::as_u64),
        "media": {
            "duration_ms": resource.info.duration.as_ref().and_then(FlexibleInteger::as_u64),
            "size": resource.info.filesize.as_ref().and_then(FlexibleInteger::as_u64),
            "bitrate": resource.info.bitrate.as_ref().and_then(FlexibleInteger::as_u64),
            "format": nonempty(&resource.info.extname),
        },
        "popup": {
            "title": nonempty(&resource.popup.title),
            "content": nonempty(&resource.popup.content),
            "button": nonempty(&resource.popup.btn_name),
        },
        "trial": hash_offset_diagnostics(resource.trans_param.hash_offset.as_ref()),
    })
}

fn tracker_diagnostics(tracker: &TrackerEnvelope) -> Value {
    json!({
        "status": tracker.status,
        "quality_code": tracker.q.as_ref().and_then(FlexibleInteger::as_u64),
        "private_status": tracker.priv_status.as_ref().and_then(FlexibleInteger::as_u64),
        "fail_process": tracker.fail_process,
        "file_name": nonempty(&tracker.file_name),
        "format": nonempty(&tracker.extension),
        "hash": nonempty(&tracker.hash),
        "trial": hash_offset_diagnostics(tracker.hash_offset.as_ref()),
    })
}

fn hash_offset_diagnostics(offset: Option<&HashOffset>) -> Value {
    let Some(offset) = offset else {
        return Value::Null;
    };
    json!({
        "start_byte": offset.start_byte.as_ref().and_then(FlexibleInteger::as_u64),
        "end_byte": offset.end_byte.as_ref().and_then(FlexibleInteger::as_u64),
        "start_ms": offset.start_ms.as_ref().and_then(FlexibleInteger::as_u64),
        "end_ms": offset.end_ms.as_ref().and_then(FlexibleInteger::as_u64),
        "offset_hash": nonempty(&offset.offset_hash),
        "clip_hash": nonempty(&offset.clip_hash),
        "file_type": offset.file_type.as_ref().and_then(FlexibleInteger::as_u64),
    })
}

fn media_permission_error(
    request: &StreamRequest,
    privilege: &PrivilegeResource,
    tracker: &TrackerEnvelope,
) -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::PermissionDenied,
        "KuGou did not authorize this media stream",
    )
    .with_platform(Platform::Kugou)
    .with_details(json!({
        "requested_quality": request.quality,
        "privilege": privilege_diagnostics(privilege),
        "tracker": tracker_diagnostics(tracker),
        "trial_available": trial_from_offsets(
            tracker
                .hash_offset
                .as_ref()
                .or(privilege.trans_param.hash_offset.as_ref())
        ).is_some(),
    }))
}

fn canonical_positive_u64(value: &str) -> Option<u64> {
    let parsed = value.parse::<u64>().ok()?;
    (parsed > 0 && parsed.to_string() == value).then_some(parsed)
}

fn kugou_invalid_media_request(message: impl Into<String>) -> TuneWeaveError {
    TuneWeaveError::invalid_request(message).with_platform(Platform::Kugou)
}

fn parse_lyric_search_response(bytes: &[u8]) -> Result<(LyricCandidate, Value)> {
    let envelope: LyricSearchEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou lyric search returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 200 || envelope.errcode != 200 {
        return Err(kugou_business_error(
            "KuGou lyric search rejected the request",
            envelope.status,
            if envelope.errcode == 200 {
                envelope.status
            } else {
                envelope.errcode
            },
            nonempty(&envelope.errmsg).unwrap_or(&envelope.info),
        ));
    }
    if envelope.candidates.len() > 1_000 {
        return Err(kugou_upstream_error(
            "KuGou lyric search returned too many candidates",
        ));
    }
    let candidate_count = envelope.candidates.len();
    let proposal = nonempty(&envelope.proposal);
    let selected_index = envelope
        .candidates
        .iter()
        .position(|candidate| {
            proposal == Some(candidate.id.trim()) && valid_lyric_candidate(candidate)
        })
        .or_else(|| envelope.candidates.iter().position(valid_lyric_candidate))
        .ok_or_else(|| {
            TuneWeaveError::new(
                ErrorCode::ResourceNotFound,
                "KuGou did not return a usable lyric candidate",
            )
            .with_platform(Platform::Kugou)
        })?;
    let selected_by_proposal = proposal == Some(envelope.candidates[selected_index].id.trim());
    let candidate = envelope
        .candidates
        .into_iter()
        .nth(selected_index)
        .expect("selected lyric candidate index must exist");
    let diagnostics = json!({
        "keyword": nonempty(&envelope.keyword),
        "proposal": proposal,
        "candidate_count": candidate_count,
        "ugc_candidate_count": envelope.ugccandidates.len(),
        "ai_candidate_count": envelope.ai_candidates.len(),
        "selected_by_proposal": selected_by_proposal,
        "has_complete_right": envelope
            .has_complete_right
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        "expires_in_seconds": envelope.expire.as_ref().and_then(FlexibleInteger::as_u64),
    });
    Ok((candidate, diagnostics))
}

fn valid_lyric_candidate(candidate: &LyricCandidate) -> bool {
    canonical_positive_decimal(&candidate.id)
        && candidate.accesskey.len() == 32
        && candidate
            .accesskey
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        && [&candidate.singer, &candidate.song, &candidate.nickname]
            .into_iter()
            .all(|value| !value.chars().any(disallowed_text_control))
}

fn parse_lyric_download_response(
    bytes: &[u8],
    candidate: &LyricCandidate,
    requested: RequestedLyricFormat,
) -> Result<DecodedLyric> {
    let envelope: LyricDownloadEnvelope = serde_json::from_slice(bytes).map_err(|error| {
        kugou_upstream_error("KuGou lyric download returned malformed JSON").with_source(&error)
    })?;
    if envelope.status != 200 || envelope.error_code != 0 {
        let mut error = kugou_business_error(
            "KuGou lyric download rejected the request",
            envelope.status,
            envelope.error_code,
            &envelope.info,
        );
        error.details["requested_format"] = json!(requested.as_str());
        return Err(error);
    }
    if envelope.id.trim() != candidate.id {
        return Err(kugou_upstream_error(
            "KuGou lyric download returned a mismatched candidate identity",
        ));
    }
    if !matches!(envelope.fmt.trim(), "krc" | "lrc") {
        return Err(kugou_upstream_error(
            "KuGou lyric download returned an unknown format",
        ));
    }
    let decoded = BASE64.decode(envelope.content.as_bytes()).map_err(|_| {
        kugou_upstream_error("KuGou lyric download returned invalid base64 content")
    })?;
    if decoded.len() > MAX_API_RESPONSE_BYTES as usize {
        return Err(kugou_upstream_error(
            "KuGou lyric content exceeded the compressed size limit",
        ));
    }
    let (text, format) = if decoded.starts_with(b"krc1") {
        (decode_krc(&decoded)?, "krc")
    } else {
        let text = String::from_utf8(decoded).map_err(|_| {
            kugou_upstream_error("KuGou lyric download returned invalid UTF-8 text")
        })?;
        validate_lyric_text(&text)?;
        (text, "lrc")
    };
    Ok(DecodedLyric {
        text,
        format,
        content_type: envelope
            .contenttype
            .as_ref()
            .and_then(FlexibleInteger::as_u64),
        source: nonempty(&envelope.source).map(str::to_owned),
    })
}

fn decode_krc(bytes: &[u8]) -> Result<String> {
    if bytes.len() <= 4 || !bytes.starts_with(b"krc1") {
        return Err(kugou_upstream_error(
            "KuGou KRC content omitted its file header",
        ));
    }
    let mut compressed = bytes[4..].to_vec();
    for (index, byte) in compressed.iter_mut().enumerate() {
        *byte ^= KRC_XOR_KEY[index % KRC_XOR_KEY.len()];
    }
    let mut decoder = ZlibDecoder::new(compressed.as_slice())
        .take(u64::try_from(MAX_LYRIC_TEXT_BYTES + 1).unwrap_or(u64::MAX));
    let mut decoded = Vec::new();
    decoder
        .read_to_end(&mut decoded)
        .map_err(|_| kugou_upstream_error("KuGou KRC content could not be decompressed"))?;
    if decoded.len() > MAX_LYRIC_TEXT_BYTES {
        return Err(kugou_upstream_error(
            "KuGou KRC text exceeded the size limit",
        ));
    }
    let text = String::from_utf8(decoded)
        .map_err(|_| kugou_upstream_error("KuGou KRC content was not valid UTF-8"))?;
    validate_lyric_text(&text)?;
    Ok(text)
}

fn validate_lyric_text(text: &str) -> Result<()> {
    if text.is_empty()
        || text.len() > MAX_LYRIC_TEXT_BYTES
        || text.chars().any(disallowed_text_control)
    {
        return Err(kugou_upstream_error(
            "KuGou lyric content was empty or malformed",
        ));
    }
    Ok(())
}

fn disallowed_text_control(character: char) -> bool {
    character.is_control() && !matches!(character, '\n' | '\r' | '\t')
}

fn map_lyrics(
    album_audio_id: u64,
    candidate: LyricCandidate,
    search_diagnostics: Value,
    krc: Result<DecodedLyric>,
    lrc: Result<DecodedLyric>,
) -> Result<Lyrics> {
    let krc_failed = krc.is_err();
    let lrc_failed = lrc.is_err();
    if krc_failed && lrc_failed {
        return match krc {
            Err(error) => Err(error),
            Ok(_) => unreachable!("both lyric downloads were already checked as failed"),
        };
    }

    let mut word_synced = None;
    let mut plain = None;
    let mut download_diagnostics = Vec::new();
    for (requested, result) in [
        (RequestedLyricFormat::Krc, krc),
        (RequestedLyricFormat::Lrc, lrc),
    ] {
        let Ok(download) = result else {
            download_diagnostics.push(json!({
                "requested_format": requested.as_str(),
                "available": false,
            }));
            continue;
        };
        download_diagnostics.push(json!({
            "requested_format": requested.as_str(),
            "available": true,
            "actual_format": download.format,
            "content_type": download.content_type,
            "source": download.source,
        }));
        if download.format == "krc" {
            if word_synced.is_none() {
                word_synced = Some(download.text);
            }
        } else if plain.is_none() {
            plain = Some(download.text);
        }
    }
    if plain.is_none() {
        plain = word_synced.as_deref().and_then(krc_to_lrc);
    }
    if plain.is_none() && word_synced.is_none() {
        return Err(kugou_upstream_error(
            "KuGou lyric downloads did not contain a supported format",
        ));
    }

    let embedded = word_synced
        .as_deref()
        .map(parse_krc_languages)
        .transpose()?
        .unwrap_or_else(|| EmbeddedLyricLanguages {
            translated: None,
            romanized: None,
            extensions: Vec::new(),
            version: None,
        });
    let track_ref = ResourceRef::new(Platform::Kugou, album_audio_id.to_string())
        .map_err(|_| kugou_upstream_error("KuGou lyric identity was invalid"))?;
    let contributors = lyric_contributors(&candidate);
    let format = if word_synced.is_some() { "krc" } else { "lrc" }.to_owned();
    let mut extensions = Extensions::new();
    extensions.insert("search".to_owned(), search_diagnostics);
    extensions.insert(
        "candidate".to_owned(),
        json!({
            "id": candidate.id,
            "download_id": nonempty(&candidate.download_id),
            "product_from": nonempty(&candidate.product_from),
            "can_score": candidate.can_score,
            "singer": nonempty(&candidate.singer),
            "song": nonempty(&candidate.song),
            "duration_ms": candidate.duration.as_ref().and_then(FlexibleInteger::as_u64),
            "language": nonempty(&candidate.language),
            "krc_type": candidate.krctype.as_ref().and_then(FlexibleInteger::as_u64),
            "hit_layer": candidate.hitlayer.as_ref().and_then(FlexibleInteger::as_u64),
            "hit_case_mask": candidate.hitcasemask.as_ref().and_then(FlexibleInteger::as_u64),
            "adjust": candidate.adjust.as_ref().and_then(FlexibleInteger::as_u64),
            "score": candidate.score.as_ref().and_then(FlexibleInteger::as_u64),
            "content_type": candidate.contenttype.as_ref().and_then(FlexibleInteger::as_u64),
            "content_format": candidate
                .content_format
                .as_ref()
                .and_then(FlexibleInteger::as_u64),
        }),
    );
    extensions.insert("downloads".to_owned(), json!(download_diagnostics));
    if !embedded.extensions.is_empty() {
        extensions.insert(
            "embedded_languages".to_owned(),
            json!({
                "version": embedded.version,
                "sections": embedded.extensions,
            }),
        );
    }
    Ok(Lyrics {
        track_ref,
        plain,
        translated: embedded.translated,
        romanized: embedded.romanized,
        word_synced,
        singing_annotations: None,
        singing_annotations_timestamp: None,
        format,
        contributors,
        extensions,
    })
}

fn parse_krc_languages(text: &str) -> Result<EmbeddedLyricLanguages> {
    let Some(encoded) = text.lines().find_map(|line| {
        line.strip_prefix("[language:")
            .and_then(|value| value.strip_suffix(']'))
    }) else {
        return Ok(EmbeddedLyricLanguages {
            translated: None,
            romanized: None,
            extensions: Vec::new(),
            version: None,
        });
    };
    if encoded.len() > MAX_LYRIC_TEXT_BYTES {
        return Err(kugou_upstream_error(
            "KuGou embedded lyric languages exceeded the size limit",
        ));
    }
    let bytes = BASE64.decode(encoded).map_err(|_| {
        kugou_upstream_error("KuGou embedded lyric languages were not valid base64")
    })?;
    let payload: KrcLanguagePayload = serde_json::from_slice(&bytes).map_err(|json_cause| {
        let mapped = kugou_upstream_error("KuGou embedded lyric languages were malformed");
        mapped.with_json_source(&json_cause)
    })?;
    if payload.content.len() > 16 {
        return Err(kugou_upstream_error(
            "KuGou embedded lyric languages returned too many sections",
        ));
    }
    let mut translated = None;
    let mut romanized = None;
    let mut extensions = Vec::new();
    for section in payload.content {
        if section.lyric_content.len() > 20_000
            || section.lyric_content.iter().any(|line| line.len() > 256)
        {
            return Err(kugou_upstream_error(
                "KuGou embedded lyric language section was too large",
            ));
        }
        let section_type = section
            .section_type
            .as_ref()
            .and_then(FlexibleInteger::as_u64);
        let lines = section
            .lyric_content
            .into_iter()
            .map(|line| line.concat())
            .collect::<Vec<_>>();
        let joined = lines.join("\n");
        if joined.len() > MAX_LYRIC_TEXT_BYTES || joined.chars().any(disallowed_text_control) {
            return Err(kugou_upstream_error(
                "KuGou embedded lyric language section was malformed",
            ));
        }
        match section_type {
            Some(1) if translated.is_none() && !joined.is_empty() => {
                translated = Some(joined.clone());
            }
            Some(0) if romanized.is_none() && !joined.is_empty() => {
                romanized = Some(joined.clone());
            }
            _ => {}
        }
        extensions.push(json!({
            "type": section_type,
            "lines": lines,
        }));
    }
    Ok(EmbeddedLyricLanguages {
        translated,
        romanized,
        extensions,
        version: payload.version.as_ref().and_then(FlexibleInteger::as_u64),
    })
}

fn krc_to_lrc(text: &str) -> Option<String> {
    let mut output = String::new();
    for line in text.lines() {
        if let Some((timing, content)) =
            line.strip_prefix('[').and_then(|line| line.split_once(']'))
            && let Some((start, _duration)) = timing.split_once(',')
            && let Ok(start_ms) = start.parse::<u64>()
        {
            let minutes = start_ms / 60_000;
            let seconds = (start_ms % 60_000) / 1_000;
            let centiseconds = (start_ms % 1_000) / 10;
            let content = strip_krc_word_timings(content);
            output.push_str(&format!(
                "[{minutes:02}:{seconds:02}.{centiseconds:02}]{content}\n"
            ));
        } else if line.starts_with('[')
            && !line.starts_with("[language:")
            && !line.chars().any(disallowed_text_control)
        {
            output.push_str(line);
            output.push('\n');
        }
    }
    (!output.is_empty()).then_some(output)
}

fn strip_krc_word_timings(line: &str) -> String {
    let mut output = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('<') {
        output.push_str(&rest[..start]);
        let Some(end) = rest[start + 1..].find('>') else {
            output.push_str(&rest[start..]);
            return output;
        };
        rest = &rest[start + end + 2..];
    }
    output.push_str(rest);
    output
}

fn lyric_search_keyword(track: &Track) -> String {
    let artists = track
        .artists
        .iter()
        .map(|artist| artist.name.trim())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join("、");
    let keyword = if artists.is_empty() {
        track.name.clone()
    } else {
        format!("{artists} - {}", track.name)
    };
    truncate_utf8(&keyword, 512)
}

fn truncate_utf8(value: &str, maximum_bytes: usize) -> String {
    if value.len() <= maximum_bytes {
        return value.to_owned();
    }
    let boundary = value
        .char_indices()
        .map(|(index, _)| index)
        .take_while(|index| *index <= maximum_bytes)
        .last()
        .unwrap_or_default();
    value[..boundary].to_owned()
}

fn lyric_contributors(candidate: &LyricCandidate) -> Vec<LyricContributor> {
    let mut contributors = Vec::new();
    push_lyric_contributor(
        &mut contributors,
        "uploader",
        &candidate.uid,
        &candidate.nickname,
    );
    push_lyric_contributor(
        &mut contributors,
        "original",
        &candidate.origiuid,
        &candidate.originame,
    );
    push_lyric_contributor(
        &mut contributors,
        "translation",
        &candidate.transuid,
        &candidate.transname,
    );
    push_lyric_contributor(
        &mut contributors,
        "romanization",
        &candidate.sounduid,
        &candidate.soundname,
    );
    contributors
}

fn push_lyric_contributor(
    contributors: &mut Vec<LyricContributor>,
    role: &str,
    id: &str,
    name: &str,
) {
    let name = nonempty(name);
    let resource_ref = canonical_positive_decimal(id)
        .then(|| ResourceRef::new(Platform::Kugou, id.trim().to_owned()).ok())
        .flatten();
    if name.is_some() || resource_ref.is_some() {
        contributors.push(LyricContributor {
            role: role.to_owned(),
            resource_ref,
            name: name.unwrap_or("").to_owned(),
        });
    }
}

fn canonical_positive_decimal(value: &str) -> bool {
    let value = value.trim();
    value
        .parse::<u64>()
        .is_ok_and(|parsed| parsed > 0 && parsed.to_string() == value)
}

fn map_search_track(item: KugouSearchTrack) -> Result<Track> {
    let album_audio_id = item
        .mix_song_id
        .as_ref()
        .and_then(FlexibleInteger::as_resource_id);
    let track_id = album_audio_id
        .clone()
        .or_else(|| item.id.as_ref().and_then(FlexibleInteger::as_resource_id))
        .or_else(|| {
            item.audio_id
                .as_ref()
                .and_then(FlexibleInteger::as_resource_id)
        })
        .or_else(|| nonempty(&item.file_hash).map(str::to_owned))
        .ok_or_else(|| kugou_upstream_error("KuGou search result omitted a stable identity"))?;
    let name = nonempty(&item.song_name)
        .or_else(|| nonempty(&item.original_song_name))
        .or_else(|| nonempty(&item.file_name))
        .ok_or_else(|| kugou_upstream_error("KuGou search result omitted a track name"))?;
    let resource_ref = ResourceRef::new(Platform::Kugou, track_id)
        .map_err(|_| kugou_upstream_error("KuGou search returned an invalid track identity"))?;
    let mut track = Track::new(resource_ref, name);

    for alias in [&item.other_name, &item.suffix, &item.auxiliary]
        .into_iter()
        .filter_map(|value| nonempty(value))
    {
        if alias != track.name && !track.aliases.iter().any(|value| value == alias) {
            track.aliases.push(alias.to_owned());
        }
    }
    track.artists = map_singers(&item.singers, &item.singer_name);
    track.album = map_album(item.album_id.as_ref(), &item.album_name, &item.image);
    track.duration_ms = item
        .duration_seconds
        .as_ref()
        .and_then(FlexibleInteger::as_u64)
        .and_then(|seconds| seconds.checked_mul(1_000));
    track.mv_ref = map_mv(&item.mv_data, &item.mv_hash);

    let standard = quality_asset(
        &item.file_hash,
        item.file_size.as_ref(),
        item.bitrate.as_ref(),
        None,
    );
    let high = merged_quality_asset(
        &item.high_hash,
        item.high_size.as_ref(),
        item.high_bitrate.as_ref(),
        &item.high,
    );
    let lossless = merged_quality_asset(
        &item.lossless_hash,
        item.lossless_size.as_ref(),
        item.lossless_bitrate.as_ref(),
        &item.lossless,
    );
    let hires = merged_quality_asset(
        &item.hires_hash,
        item.hires_size.as_ref(),
        item.hires_bitrate.as_ref(),
        &item.hires,
    );
    let master = quality_asset(
        &item.master_hash,
        item.master_size.as_ref(),
        item.master_bitrate.as_ref(),
        None,
    );
    let mut qualities = BTreeMap::new();
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "standard",
        Quality::Standard,
        standard,
    );
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "high",
        Quality::High,
        high,
    );
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "lossless",
        Quality::Lossless,
        lossless,
    );
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "hires",
        Quality::Hires,
        hires,
    );
    add_quality(
        &mut qualities,
        &mut track.available_qualities,
        "master",
        Quality::Master,
        master,
    );

    insert_optional(
        &mut track.extensions,
        "hash",
        nonempty(&item.file_hash).map(str::to_owned),
    );
    insert_optional(&mut track.extensions, "album_audio_id", album_audio_id);
    insert_optional(
        &mut track.extensions,
        "audio_id",
        item.audio_id
            .as_ref()
            .and_then(FlexibleInteger::as_resource_id),
    );
    insert_optional(
        &mut track.extensions,
        "published_at",
        nonempty(&item.published_at).map(str::to_owned),
    );
    insert_optional(
        &mut track.extensions,
        "extension",
        nonempty(&item.extension).map(str::to_owned),
    );
    insert_optional_u64(
        &mut track.extensions,
        "privilege",
        item.privilege.as_ref().and_then(FlexibleInteger::as_u64),
    );
    insert_optional_u64(
        &mut track.extensions,
        "pay_type",
        item.pay_type.as_ref().and_then(FlexibleInteger::as_u64),
    );
    insert_optional_u64(
        &mut track.extensions,
        "fail_process",
        item.fail_process.as_ref().and_then(FlexibleInteger::as_u64),
    );
    track
        .extensions
        .insert("qualities".to_owned(), json!(qualities));
    track
        .extensions
        .insert("search_backend".to_owned(), json!("song_search_v2"));
    Ok(track)
}

fn map_singers(singers: &[KugouSinger], fallback: &str) -> Vec<ArtistSummary> {
    let mut artists = singers
        .iter()
        .filter_map(|singer| {
            let name = nonempty(&singer.name)?;
            let resource_ref = singer
                .id
                .as_ref()
                .and_then(FlexibleInteger::as_resource_id)
                .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok());
            Some(ArtistSummary {
                resource_ref,
                name: name.to_owned(),
            })
        })
        .collect::<Vec<_>>();
    if artists.is_empty() {
        if let Some(name) = nonempty(fallback) {
            artists.push(ArtistSummary {
                resource_ref: None,
                name: name.to_owned(),
            });
        }
    }
    artists
}

fn map_album(id: Option<&FlexibleInteger>, name: &str, image: &str) -> Option<AlbumSummary> {
    let name = nonempty(name)?;
    let resource_ref = id
        .and_then(FlexibleInteger::as_resource_id)
        .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok());
    Some(AlbumSummary {
        resource_ref,
        name: name.to_owned(),
        cover_url: normalize_image_url(image),
    })
}

fn map_mv(identities: &[KugouMvIdentity], fallback_hash: &str) -> Option<ResourceRef> {
    identities
        .iter()
        .find_map(|identity| {
            identity
                .id
                .as_ref()
                .and_then(FlexibleInteger::as_resource_id)
                .or_else(|| nonempty(&identity.hash).map(|hash| format!("hash:{hash}")))
        })
        .or_else(|| nonempty(fallback_hash).map(|hash| format!("hash:{hash}")))
        .and_then(|id| ResourceRef::new(Platform::Kugou, id).ok())
}

fn merged_quality_asset(
    flat_hash: &str,
    flat_size: Option<&FlexibleInteger>,
    flat_bitrate: Option<&FlexibleInteger>,
    nested: &KugouQualityAsset,
) -> Option<Value> {
    let hash = nonempty(flat_hash).or_else(|| nonempty(&nested.hash))?;
    Some(json!({
        "hash": hash,
        "size": flat_size
            .and_then(FlexibleInteger::as_u64)
            .or_else(|| nested.file_size.as_ref().and_then(FlexibleInteger::as_u64)),
        "bitrate": flat_bitrate
            .and_then(FlexibleInteger::as_u64)
            .or_else(|| nested.bitrate.as_ref().and_then(FlexibleInteger::as_u64)),
        "privilege": nested.privilege.as_ref().and_then(FlexibleInteger::as_u64),
    }))
}

fn quality_asset(
    hash: &str,
    size: Option<&FlexibleInteger>,
    bitrate: Option<&FlexibleInteger>,
    privilege: Option<&FlexibleInteger>,
) -> Option<Value> {
    let hash = nonempty(hash)?;
    Some(json!({
        "hash": hash,
        "size": size.and_then(FlexibleInteger::as_u64),
        "bitrate": bitrate.and_then(FlexibleInteger::as_u64),
        "privilege": privilege.and_then(FlexibleInteger::as_u64),
    }))
}

fn add_quality(
    assets: &mut BTreeMap<&'static str, Value>,
    qualities: &mut Vec<Quality>,
    name: &'static str,
    quality: Quality,
    asset: Option<Value>,
) {
    if let Some(asset) = asset {
        assets.insert(name, asset);
        qualities.push(quality);
    }
}

fn insert_optional(extensions: &mut Extensions, key: &str, value: Option<String>) {
    if let Some(value) = value {
        extensions.insert(key.to_owned(), Value::String(value));
    }
}

fn insert_optional_u64(extensions: &mut Extensions, key: &str, value: Option<u64>) {
    if let Some(value) = value {
        extensions.insert(key.to_owned(), json!(value));
    }
}

pub(crate) fn normalize_image_url(value: &str) -> Option<String> {
    let value = nonempty(value)?;
    let mut value = value.replace("{size}", "400");
    if let Some(rest) = value.strip_prefix("//") {
        value = format!("https://{rest}");
    }
    let parsed = tuneweave_core::validate_upstream_media_url(&value).ok()?;
    if parsed.scheme() == "http"
        && parsed.host_str().is_some_and(|host| {
            ["kugou.com", "kgimg.com"]
                .iter()
                .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
        })
    {
        value = format!("https{}", &value[4..]);
    }
    Some(value)
}

fn nonempty(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

fn kugou_business_error(
    context: &'static str,
    platform_status: i64,
    platform_code: i64,
    message: &str,
) -> TuneWeaveError {
    let mut error = kugou_upstream_error(context)
        .with_details(json!({
            "platform_code": platform_code,
            "platform_status": platform_status,
        }))
        .with_upstream_message(message);
    // Keep the legacy diagnostics field, using only the shared redacted text.
    if let Some(message) = error.details.get("upstream_message") {
        error.details["platform_message"] = message.clone();
    }
    error
}

fn unix_seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn unix_milliseconds_now() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

#[cfg(test)]
fn android_signature(mid: &str, clienttime: u64, body: &[u8]) -> String {
    android_signature_with_identity("-", mid, clienttime, body)
}

fn android_signature_with_identity(dfid: &str, mid: &str, clienttime: u64, body: &[u8]) -> String {
    let parameters = BTreeMap::from([
        ("appid", ANDROID_APP_ID.to_string()),
        ("clienttime", clienttime.to_string()),
        ("clientver", ANDROID_CLIENT_VERSION.to_string()),
        ("dfid", dfid.to_owned()),
        ("mid", mid.to_owned()),
        ("uuid", "-".to_owned()),
    ]);
    android_signature_for_parameters(&parameters, body)
}

fn android_signature_for_parameters(parameters: &BTreeMap<&str, String>, body: &[u8]) -> String {
    crate::signing::android_signature(parameters, body)
}

fn md5_hex(value: impl AsRef<[u8]>) -> String {
    hex::encode(Md5::digest(value.as_ref()))
}

fn random_registration_seed() -> String {
    const CHARACTERS: &[u8] = b"1234567890abcdefghijklmnopqrstuvwxyz";
    (0..6)
        .map(|_| char::from(CHARACTERS[rand::random_range(0..CHARACTERS.len())]))
        .collect()
}

fn device_profile_key_and_iv(seed: &str) -> ([u8; 16], [u8; 16]) {
    let digest = md5_hex(seed);
    let mut key = [0_u8; 16];
    let mut iv = [0_u8; 16];
    key.copy_from_slice(&digest.as_bytes()[..16]);
    iv.copy_from_slice(&digest.as_bytes()[16..]);
    (key, iv)
}

pub(crate) fn encrypt_device_profile(plaintext: &[u8], seed: &str) -> Result<String> {
    let (key, iv) = device_profile_key_and_iv(seed);
    let message_len = plaintext.len();
    let padded_len = message_len
        .checked_div(16)
        .and_then(|blocks| blocks.checked_add(1))
        .and_then(|blocks| blocks.checked_mul(16))
        .ok_or_else(|| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "KuGou device registration profile was too large",
            )
            .with_platform(Platform::Kugou)
        })?;
    let mut buffer = vec![0_u8; padded_len];
    buffer[..message_len].copy_from_slice(plaintext);
    let encrypted = cbc::Encryptor::<Aes128>::new(&key.into(), &iv.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buffer, message_len)
        .map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to encrypt KuGou device registration profile",
            )
            .with_platform(Platform::Kugou)
        })?;
    Ok(BASE64.encode(encrypted))
}

pub(crate) fn decrypt_device_registration_response(
    ciphertext: &[u8],
    seed: &str,
) -> Result<Vec<u8>> {
    let (key, iv) = device_profile_key_and_iv(seed);
    let mut buffer = ciphertext.to_vec();
    cbc::Decryptor::<Aes128>::new(&key.into(), &iv.into())
        .decrypt_padded_mut::<Pkcs7>(&mut buffer)
        .map(<[u8]>::to_vec)
        .map_err(|_| {
            kugou_upstream_error("KuGou device registration returned invalid encrypted data")
        })
}

fn rsa_pkcs1_v15_encrypt_hex(plaintext: &[u8]) -> Result<String> {
    rsa_pkcs1_v15_encrypt_for_client(crate::KugouLoginClient::Standard, plaintext)
}

pub(crate) fn rsa_pkcs1_v15_encrypt_for_client(
    client: crate::KugouLoginClient,
    plaintext: &[u8],
) -> Result<String> {
    let padding_len = DEVICE_RSA_BYTES
        .checked_sub(plaintext.len())
        .and_then(|remaining| remaining.checked_sub(3))
        .filter(|padding_len| *padding_len >= 8)
        .ok_or_else(|| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "KuGou device registration secret was too large",
            )
            .with_platform(Platform::Kugou)
        })?;
    let mut encoded = vec![0_u8; DEVICE_RSA_BYTES];
    encoded[1] = 2;
    for byte in &mut encoded[2..2 + padding_len] {
        *byte = rand::random_range(1..=u8::MAX);
    }
    let separator = 2 + padding_len;
    encoded[separator] = 0;
    encoded[separator + 1..].copy_from_slice(plaintext);

    let modulus = BigUint::parse_bytes(crate::login::crypto::rsa_modulus(client)?.as_bytes(), 16)
        .ok_or_else(|| {
        TuneWeaveError::new(
            ErrorCode::InternalError,
            "KuGou device registration public key is invalid",
        )
        .with_platform(Platform::Kugou)
    })?;
    let encrypted = BigUint::from_bytes_be(&encoded)
        .modpow(&BigUint::from(DEVICE_RSA_EXPONENT), &modulus)
        .to_bytes_be();
    if encrypted.len() > DEVICE_RSA_BYTES {
        return Err(TuneWeaveError::new(
            ErrorCode::InternalError,
            "KuGou device registration encryption overflowed",
        )
        .with_platform(Platform::Kugou));
    }
    let mut output = vec![0_u8; DEVICE_RSA_BYTES];
    let start = DEVICE_RSA_BYTES - encrypted.len();
    output[start..].copy_from_slice(&encrypted);
    Ok(hex::encode(output))
}

fn parse_device_registration_response(
    ciphertext: &[u8],
    seed: &str,
) -> Result<DeviceRegistrationOutcome> {
    let plaintext = decrypt_device_registration_response(ciphertext, seed)?;
    let envelope: DeviceRegistrationEnvelope =
        serde_json::from_slice(&plaintext).map_err(|error| {
            kugou_upstream_error("KuGou device registration returned malformed JSON")
                .with_source(&error)
        })?;
    if envelope.status != 1 || envelope.error_code != 0 {
        let message = nonempty(&envelope.error_msg).or_else(|| nonempty(&envelope.msg));
        return Err(kugou_business_error(
            "KuGou device registration rejected the request",
            envelope.status,
            envelope.error_code,
            message.unwrap_or_default(),
        ));
    }
    Ok(envelope
        .data
        .map(|data| data.dfid)
        .filter(|dfid| !dfid.is_empty())
        .map(DeviceRegistrationOutcome::Registered)
        .unwrap_or(DeviceRegistrationOutcome::ExistingIdentityWithoutDfid))
}

async fn read_bounded_response(
    mut response: reqwest::Response,
    operation: &str,
) -> Result<Vec<u8>> {
    let status = response.status();
    if !status.is_success() {
        return Err(kugou_http_error(status));
    }
    if response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_API_RESPONSE_BYTES)
    {
        return Err(kugou_upstream_error(format!(
            "{operation} response exceeded the size limit"
        )));
    }
    let max_size = usize::try_from(MAX_API_RESPONSE_BYTES).unwrap_or(usize::MAX);
    let initial_capacity = response
        .content_length()
        .and_then(|length| usize::try_from(length).ok())
        .unwrap_or_default()
        .min(max_size);
    let mut bytes = Vec::with_capacity(initial_capacity);
    while let Some(chunk) = response.chunk().await.map_err(kugou_network_error)? {
        if bytes.len().saturating_add(chunk.len()) > max_size {
            return Err(kugou_upstream_error(format!(
                "{operation} response exceeded the size limit"
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn kugou_network_error(error: reqwest::Error) -> TuneWeaveError {
    let code = if error.is_timeout() {
        ErrorCode::UpstreamTimeout
    } else {
        ErrorCode::UpstreamError
    };
    TuneWeaveError::new(code, "KuGou API request failed")
        .with_platform(Platform::Kugou)
        .retryable(true)
        .with_source(&error.without_url())
}

fn kugou_http_error(status: StatusCode) -> TuneWeaveError {
    let code = if status == StatusCode::TOO_MANY_REQUESTS {
        ErrorCode::RateLimited
    } else {
        ErrorCode::UpstreamError
    };
    TuneWeaveError::new(code, format!("KuGou API returned HTTP {status}"))
        .with_platform(Platform::Kugou)
        .retryable(status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS)
        .with_details(json!({"http_status": status.as_u16()}))
}

fn kugou_upstream_error(message: impl Into<String>) -> TuneWeaveError {
    TuneWeaveError::new(ErrorCode::UpstreamError, message).with_platform(Platform::Kugou)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_summary_separates_business_and_transport_failures() {
        assert_eq!(
            kugou_upstream_classification(&Ok::<_, TuneWeaveError>(())),
            (UpstreamBusinessClass::Success, UpstreamOutcome::Success)
        );

        let denied = Err::<(), _>(
            TuneWeaveError::new(ErrorCode::PermissionDenied, "sensitive verification text")
                .with_platform(Platform::Kugou),
        );
        assert_eq!(
            kugou_upstream_classification(&denied),
            (
                UpstreamBusinessClass::RejectedError,
                UpstreamOutcome::Failure {
                    code: ErrorCode::PermissionDenied,
                    retryable: false
                }
            )
        );

        let timeout = Err::<(), _>(
            TuneWeaveError::new(ErrorCode::UpstreamTimeout, "sensitive transport text")
                .with_platform(Platform::Kugou)
                .retryable(true),
        );
        assert_eq!(
            kugou_upstream_classification(&timeout),
            (
                UpstreamBusinessClass::Unavailable,
                UpstreamOutcome::Failure {
                    code: ErrorCode::UpstreamTimeout,
                    retryable: true
                }
            )
        );
    }

    fn lyric_candidate() -> LyricCandidate {
        LyricCandidate {
            id: "274944371".to_owned(),
            product_from: "official".to_owned(),
            accesskey: "2A7B35884B3C20E9D3281686BA59A3F8".to_owned(),
            singer: "artist".to_owned(),
            song: "song".to_owned(),
            duration: Some(FlexibleInteger::Unsigned(269_000)),
            ..LyricCandidate::default()
        }
    }

    fn encode_krc_fixture(text: &str) -> Vec<u8> {
        use std::io::Write as _;

        use flate2::{Compression, write::ZlibEncoder};

        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(text.as_bytes())
            .expect("compress KRC text");
        let compressed = encoder.finish().expect("finish KRC compression");
        let mut bytes = b"krc1".to_vec();
        bytes.extend(
            compressed
                .into_iter()
                .enumerate()
                .map(|(index, byte)| byte ^ KRC_XOR_KEY[index % KRC_XOR_KEY.len()]),
        );
        bytes
    }

    #[test]
    fn configuration_debug_does_not_expose_proxy_credentials() {
        let config = KugouConfig {
            proxy_url: Some("http://secret:password@127.0.0.1:8080".to_owned()),
            ..KugouConfig::default()
        };
        let rendered = format!("{config:?}");
        assert!(rendered.contains("[configured]"));
        assert!(!rendered.contains("secret"));
        assert!(!rendered.contains("password"));
    }

    #[test]
    fn search_response_maps_stable_identity_metadata_and_quality_assets() {
        let response = r#"{
          "status": 1,
          "error_code": 0,
          "error_msg": "",
          "data": {
            "pagesize": 30,
            "page": 1,
            "total": 1,
            "lists": [{
              "MixSongID": "32100650",
              "Audioid": 20505418,
              "FileHash": "BASEHASH",
              "FileSize": 4317292,
              "Bitrate": 128,
              "ExtName": "mp3",
              "SongName": "反方向的钟",
              "OtherName": "Clockwise",
              "SingerName": "周杰伦",
              "Singers": [{"id": 3520, "name": "周杰伦"}],
              "AlbumID": "966846",
              "AlbumName": "Jay",
              "Image": "http://imge.kugou.com/stdmusic/{size}/cover.jpg",
              "Duration": 258,
              "PublishDate": "2000-11-07",
              "Privilege": 10,
              "PayType": 3,
              "FailProcess": 4,
              "HQFileHash": "HIGHHASH",
              "HQFileSize": 10335129,
              "HQBitrate": 320,
              "SQ": {"Hash": "LOSSLESSHASH", "FileSize": 31729524, "BitRate": 940},
              "ResFileHash": "HIRESHASH",
              "ResFileSize": 55296047,
              "ResBitrate": 1639,
              "mvdata": [{"id": "13824228", "hash": "MVHASH"}]
            }]
          }
        }"#;
        let page = parse_search_response(response.as_bytes()).expect("parse search response");
        assert_eq!(page.total, 1);
        let track = &page.tracks[0];
        assert_eq!(track.resource_ref.to_string(), "kugou:32100650");
        assert_eq!(track.name, "反方向的钟");
        assert_eq!(track.aliases, ["Clockwise"]);
        assert_eq!(
            track.artists[0]
                .resource_ref
                .as_ref()
                .expect("artist reference")
                .to_string(),
            "kugou:3520"
        );
        assert_eq!(
            track
                .album
                .as_ref()
                .and_then(|album| album.cover_url.as_deref()),
            Some("https://imge.kugou.com/stdmusic/400/cover.jpg")
        );
        assert_eq!(track.duration_ms, Some(258_000));
        assert_eq!(
            track.mv_ref.as_ref().map(ToString::to_string).as_deref(),
            Some("kugou:13824228")
        );
        assert_eq!(
            track.available_qualities,
            [
                Quality::Standard,
                Quality::High,
                Quality::Lossless,
                Quality::Hires
            ]
        );
        assert_eq!(track.extensions["hash"], "BASEHASH");
        assert_eq!(track.extensions["album_audio_id"], "32100650");
        assert_eq!(
            track.extensions["qualities"]["lossless"]["hash"],
            "LOSSLESSHASH"
        );
        assert!(track.playable.is_none());
    }

    #[test]
    fn search_response_rejects_business_errors_without_echoing_the_body() {
        let error = parse_search_response(
            br#"{"status":1,"error_code":152,"error_msg":"Parameter Error token=fixture-secret","data":{"token":"body-secret"}}"#,
        )
        .expect_err("reject business error");
        let rendered = format!("{error:?}");
        assert_eq!(error.code, ErrorCode::UpstreamError);
        assert_eq!(error.details["platform_code"], 152);
        assert!(!error.retryable);
        assert!(error.message.contains("Parameter Error"));
        assert_eq!(
            error.details["platform_message"],
            error.details["upstream_message"]
        );
        assert!(!rendered.contains("fixture-secret"));
        assert!(!rendered.contains("body-secret"));
        assert!(!rendered.contains("\"data\""));
    }

    #[test]
    fn search_response_rejects_items_without_identity_or_name() {
        let missing_identity = br#"{
          "status":1,"error_code":0,
          "data":{"pagesize":30,"page":1,"total":1,"lists":[{"SongName":"name"}]}
        }"#;
        assert!(parse_search_response(missing_identity).is_err());

        let missing_name = br#"{
          "status":1,"error_code":0,
          "data":{"pagesize":30,"page":1,"total":1,"lists":[{"FileHash":"HASH"}]}
        }"#;
        assert!(parse_search_response(missing_name).is_err());
    }

    #[test]
    fn playlist_detail_maps_public_identity_creator_tags_and_safe_cover() {
        let response = r#"{
          "status":1,"error_code":0,
          "data":[{
            "global_collection_id":"collection_3_1708619358_54_0",
            "parent_global_collection_id":"collection_3_1708619358_54_0",
            "list_create_gid":"collection_3_1708619358_54_0",
            "name":"精选广播剧歌曲",
            "intro":"公开简介",
            "pic":"http://c1.kgimg.com/custom/{size}/cover.jpg",
            "tags":"网络,快乐,国语",
            "musiclib_tags":[
              {"tag_id":35,"parent_id":1,"tag_name":"网络"},
              {"tag_id":49,"parent_id":4,"tag_name":"快乐"}
            ],
            "list_create_userid":1708619358,
            "list_create_username":"残阳",
            "count":91,
            "create_time":1684336222,
            "update_time":1736055717,
            "publish_date":"2023-05-17",
            "status":1,"code":1,"is_pri":0,"is_publish":1,"is_drop":0,
            "collect_total":12,"specialid":6742172,"listid":54,
            "list_create_listid":54,"source":1
          }]
        }"#;
        let playlist =
            parse_playlist_detail_response(response.as_bytes(), "collection_3_1708619358_54_0")
                .expect("map playlist");
        assert_eq!(
            playlist.resource_ref.to_string(),
            "kugou:collection_3_1708619358_54_0"
        );
        assert_eq!(playlist.name, "精选广播剧歌曲");
        assert_eq!(playlist.description, "公开简介");
        assert_eq!(
            playlist.cover_url.as_deref(),
            Some("https://c1.kgimg.com/custom/400/cover.jpg")
        );
        assert_eq!(
            playlist
                .creator
                .as_ref()
                .and_then(|creator| creator.resource_ref.as_ref())
                .map(ToString::to_string)
                .as_deref(),
            Some("kugou:1708619358")
        );
        assert_eq!(playlist.track_count, Some(91));
        assert_eq!(playlist.tags, ["网络", "快乐", "国语"]);
        assert_eq!(playlist.created_at.as_deref(), Some("1684336222"));
        assert_eq!(playlist.extensions["privacy"], 0);

        assert!(
            parse_playlist_detail_response(response.as_bytes(), "collection_3_1708619358_55_0")
                .is_err()
        );
    }

    #[test]
    fn playlist_tracks_preserve_offset_identity_titles_and_media_tiers() {
        let response = r#"{
          "status":1,"error_code":0,"errmsg":"",
          "data":{
            "begin_idx":2,"pagesize":2,"count":5,"userid":0,
            "list_info":{
              "global_collection_id":"collection_3_1708619358_54_0",
              "parent_global_collection_id":"collection_3_1708619358_54_0",
              "list_create_gid":"collection_3_1708619358_54_0",
              "name":"精选广播剧歌曲","count":5
            },
            "songs":[
              {
                "hash":"BASEHASH","audio_id":114485185,
                "mixsongid":329587869,"add_mixsongid":318274148,
                "name":"Kaleido、方觉夏 - Kaleido","brief":"",
                "publish_date":"2021-07-30","remark":"Kaleido",
                "album_id":"47410810",
                "albuminfo":{"id":47410810,"name":"Kaleido","publish":1},
                "timelen":249103,
                "relate_goods":[
                  {"hash":"BASEHASH","size":3986294,"bitrate":128,"privilege":0,"level":2},
                  {"hash":"HIGHHASH","size":9965410,"bitrate":320,"privilege":0,"level":4},
                  {"hash":"FLACHASH","size":31225205,"bitrate":1002,"privilege":0,"level":5},
                  {"hash":"HIRESHASH","size":54733034,"bitrate":1757,"privilege":0,"level":6}
                ],
                "singerinfo":[{"id":7378726,"name":"Kaleido"},{"id":6769527,"name":"方觉夏"}],
                "cover":"http://imge.kugou.com/stdmusic/{size}/cover.jpg",
                "mvhash":"5B7D8AAA26EE12540CC5FB9272C98568",
                "privilege":0,"feetype":0,"fileid":91,"sort":2,
                "bitrate":128,"size":3986294,"extname":"mp3",
                "language":"国语","collecttime":1700630391
              },
              {
                "hash":"SECONDHASH","audio_id":7,
                "mixsongid":329587870,"add_mixsongid":329587870,
                "name":"独唱","timelen":180000,
                "singerinfo":[{"id":8,"name":"歌手"}],
                "albuminfo":{"id":9,"name":"专辑"},
                "bitrate":128,"size":1000,"extname":"mp3"
              }
            ],
            "popularization":[],"server_marker":"kept"
          }
        }"#;
        let page = parse_playlist_tracks_response(
            response.as_bytes(),
            "collection_3_1708619358_54_0",
            2,
            2,
        )
        .expect("map playlist tracks");
        assert_eq!(page.pagination.total, Some(5));
        assert_eq!(page.pagination.next_offset, Some(4));
        assert!(page.pagination.has_more);
        let first = &page.items[0];
        assert_eq!(first.resource_ref.to_string(), "kugou:329587869");
        assert_eq!(first.name, "Kaleido");
        assert_eq!(first.duration_ms, Some(249_103));
        assert_eq!(
            first.available_qualities,
            [
                Quality::Standard,
                Quality::High,
                Quality::Lossless,
                Quality::Hires
            ]
        );
        assert_eq!(first.extensions["playlist_position"], 2);
        assert_eq!(first.extensions["added_album_audio_id"], "318274148");
        assert_eq!(first.extensions["qualities"]["high"]["bitrate"], 320_000);
        assert_eq!(
            first
                .album
                .as_ref()
                .and_then(|album| album.cover_url.as_deref()),
            Some("https://imge.kugou.com/stdmusic/400/cover.jpg")
        );
        assert_eq!(page.items[1].name, "独唱");
        assert_eq!(
            page.pagination.extensions["platform_extra"]["server_marker"],
            "kept"
        );

        assert!(
            parse_playlist_tracks_response(
                response.as_bytes(),
                "collection_3_1708619358_54_0",
                0,
                2
            )
            .is_err()
        );

        let continuation = r#"{
          "status":1,"error_code":0,
          "data":{
            "begin_idx":2,"pagesize":1,"count":3,"list_info":{},
            "songs":[{"hash":"HASH","mixsongid":329587871,"name":"续页歌曲",
                      "timelen":1000,"bitrate":128,"size":100,"extname":"mp3"}]
          }
        }"#;
        let page = parse_playlist_tracks_response(
            continuation.as_bytes(),
            "collection_3_1708619358_54_0",
            2,
            1,
        )
        .expect("accept an intentionally omitted continuation list_info");
        assert!(!page.pagination.has_more);
        assert_eq!(page.items[0].resource_ref.to_string(), "kugou:329587871");
    }

    #[test]
    fn public_playlist_inputs_reject_accounts_and_noncanonical_collection_ids() {
        assert!(validate_collection_id("collection_3_1708619358_54_0").is_ok());
        for invalid in [
            "",
            "54",
            " collection_3_1708619358_54_0 ",
            "collection_3_1/../../secret",
            "collection_3_1?x=1",
        ] {
            assert!(validate_collection_id(invalid).is_err(), "{invalid}");
        }
        assert!(
            validate_public_playlist_page(&PageRequest {
                limit: 30,
                offset: 0,
                account: Some("default".to_owned())
            })
            .is_err()
        );
        assert!(validate_public_playlist_page(&PageRequest::new(0, 0)).is_err());
    }

    #[test]
    fn image_normalization_only_accepts_trusted_https_kugou_hosts() {
        assert_eq!(
            normalize_image_url("//imge.kugou.com/stdmusic/{size}/cover.jpg").as_deref(),
            Some("https://imge.kugou.com/stdmusic/400/cover.jpg")
        );
        assert_eq!(
            normalize_image_url("http://c1.kgimg.com/custom/{size}/cover.jpg").as_deref(),
            Some("https://c1.kgimg.com/custom/400/cover.jpg")
        );
        assert!(normalize_image_url("https://new-cdn.example/cover.jpg").is_some());
        assert!(normalize_image_url("https://user@imge.kugou.com/cover.jpg").is_none());
        assert!(normalize_image_url("https://new-cdn.example:444/cover.jpg").is_some());
    }

    #[test]
    fn android_signature_matches_the_reference_protocol() {
        let body =
            br#"{"data":[{"entity_id":32100650}],"fields":"base,album_info,authors.base,class"}"#;
        assert_eq!(
            android_signature("12345678901234567890", 1_722_222_222, body),
            "da07c52ea6737d8c77b29f75628d55b2"
        );
    }

    #[test]
    fn device_registration_crypto_matches_the_reference_aes_and_rsa_shape() {
        assert_eq!(
            encrypt_device_profile(b"hello", "abc123").expect("encrypt profile"),
            "9371O8ftz4w++8+js6Dd0Q=="
        );
        let ciphertext = BASE64
            .decode("9371O8ftz4w++8+js6Dd0Q==")
            .expect("decode reference ciphertext");
        assert_eq!(
            decrypt_device_registration_response(&ciphertext, "abc123").expect("decrypt profile"),
            b"hello"
        );

        let encrypted = rsa_pkcs1_v15_encrypt_hex(br#"{"aes":"abc123","uid":0,"token":""}"#)
            .expect("encrypt registration secret");
        assert_eq!(encrypted.len(), DEVICE_RSA_BYTES * 2);
        let value = BigUint::parse_bytes(encrypted.as_bytes(), 16).expect("parse encrypted secret");
        let modulus =
            BigUint::parse_bytes(DEVICE_RSA_MODULUS.as_bytes(), 16).expect("parse modulus");
        assert!(value > BigUint::from(0_u8));
        assert!(value < modulus);
    }

    #[test]
    fn lyric_search_prefers_the_platform_proposal_without_exposing_access_key() {
        let response = r#"{
          "status":200,"info":"OK","errcode":200,"errmsg":"OK",
          "keyword":"artist - song","proposal":"20","expire":7200,
          "candidates":[
            {"id":"10","accesskey":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","song":"other"},
            {
              "id":"20","accesskey":"BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
              "product_from":"official","singer":"artist","song":"song",
              "duration":269000,"contenttype":0,"content_format":1
            }
          ]
        }"#;
        let (candidate, diagnostics) =
            parse_lyric_search_response(response.as_bytes()).expect("parse lyric candidates");
        assert_eq!(candidate.id, "20");
        assert_eq!(diagnostics["selected_by_proposal"], true);
        assert_eq!(diagnostics["candidate_count"], 2);
        assert!(!diagnostics.to_string().contains("BBBB"));
    }

    #[test]
    fn krc_decoder_enforces_header_xor_zlib_and_utf8() {
        let text = "[0,1000]<0,500,0>逐<500,500,0>字\n";
        let encoded = encode_krc_fixture(text);
        assert_eq!(decode_krc(&encoded).expect("decode KRC"), text);
        assert!(decode_krc(b"not-krc").is_err());

        let mut corrupt = encoded;
        corrupt[4] ^= 0xff;
        assert!(decode_krc(&corrupt).is_err());
    }

    #[test]
    fn lyric_download_detects_actual_content_instead_of_trusting_requested_format() {
        let candidate = lyric_candidate();
        let krc = encode_krc_fixture("[0,1000]<0,1000,0>word\n");
        let response = json!({
            "status": 200,
            "info": "OK",
            "error_code": 0,
            "fmt": "krc",
            "contenttype": 0,
            "_source": "bss",
            "content": BASE64.encode(krc),
            "id": candidate.id,
        });
        let decoded = parse_lyric_download_response(
            response.to_string().as_bytes(),
            &candidate,
            RequestedLyricFormat::Krc,
        )
        .expect("decode lyric response");
        assert_eq!(decoded.format, "krc");
        assert!(decoded.text.contains("<0,1000,0>"));

        let fallback = json!({
            "status": 200,
            "info": "OK",
            "error_code": 0,
            "fmt": "krc",
            "contenttype": 1,
            "_source": "bss",
            "content": BASE64.encode("[00:00.00]line"),
            "id": candidate.id,
        });
        let decoded = parse_lyric_download_response(
            fallback.to_string().as_bytes(),
            &candidate,
            RequestedLyricFormat::Krc,
        )
        .expect("decode LRC fallback");
        assert_eq!(decoded.format, "lrc");
    }

    #[test]
    fn rich_krc_remains_primary_when_plain_lrc_is_also_available() {
        let languages = BASE64.encode(
            br#"{"version":1,"content":[{"type":1,"lyricContent":[["translated"]]},{"type":0,"lyricContent":[["romanized"]]}]}"#,
        );
        let krc = format!("[language:{languages}]\n[1000,1000]<0,500,0>逐<500,500,0>字\n");
        let lyrics = map_lyrics(
            32_100_650,
            lyric_candidate(),
            json!({"candidate_count": 1}),
            Ok(DecodedLyric {
                text: krc,
                format: "krc",
                content_type: Some(0),
                source: Some("bss".to_owned()),
            }),
            Ok(DecodedLyric {
                text: "[00:01.00]逐字\n".to_owned(),
                format: "lrc",
                content_type: Some(1),
                source: Some("bss".to_owned()),
            }),
        )
        .expect("map lyrics");
        assert_eq!(lyrics.format, "krc");
        assert_eq!(lyrics.plain.as_deref(), Some("[00:01.00]逐字\n"));
        assert!(
            lyrics
                .word_synced
                .as_deref()
                .is_some_and(|text| text.contains("<0,500,0>"))
        );
        assert_eq!(lyrics.translated.as_deref(), Some("translated"));
        assert_eq!(lyrics.romanized.as_deref(), Some("romanized"));
    }

    #[test]
    fn krc_can_produce_a_plain_lrc_fallback_without_losing_word_timing() {
        let krc = "[ti:song]\n[1000,1200]<0,500,0>逐<500,700,0>字\n";
        assert_eq!(
            krc_to_lrc(krc).as_deref(),
            Some("[ti:song]\n[00:01.00]逐字\n")
        );
    }

    #[test]
    fn media_selection_falls_back_by_quality_without_confusing_requested_quality() {
        let mut track = Track::new(
            ResourceRef::new(Platform::Kugou, "32100650").expect("track reference"),
            "track",
        );
        track.album = Some(AlbumSummary {
            resource_ref: Some(
                ResourceRef::new(Platform::Kugou, "966846").expect("album reference"),
            ),
            name: "album".to_owned(),
            cover_url: None,
        });
        track.extensions.insert(
            "qualities".to_owned(),
            json!({
                "standard": {
                    "hash": "B3A52A7A958BF0AED0EBFBA2E9A818B7",
                    "size": 4317292,
                    "bitrate": 128,
                    "duration_ms": 269000,
                    "format": "mp3"
                }
            }),
        );
        let request = StreamRequest {
            quality: Quality::Hires,
            ..StreamRequest::default()
        };
        let selected = select_media_spec(&track, &request).expect("select lower media");
        assert_eq!(selected.requested_quality, Quality::Hires);
        assert_eq!(selected.actual_quality, Quality::Standard);
        assert_eq!(selected.tracker_quality, "128");
        assert_eq!(selected.bitrate, Some(128_000));
    }

    #[test]
    fn tracker_urls_upgrade_only_trusted_kugou_hosts_and_deduplicate_backups() {
        let tracker = TrackerEnvelope {
            status: 1,
            hash: "HASH".to_owned(),
            url: vec![
                "http://fsandroid.kugou.com/path/audio.mp3".to_owned(),
                "http://fsmobile.tx.kugou.com/path/audio.mp3".to_owned(),
            ],
            backup_url: vec!["http://fsandroid.kugou.com/path/audio.mp3".to_owned()],
            ..TrackerEnvelope::default()
        };
        let (primary, backups) = map_tracker_urls(&tracker).expect("map tracker URLs");
        assert_eq!(
            primary.as_deref(),
            Some("https://fsandroid.kugou.com/path/audio.mp3")
        );
        assert_eq!(backups, ["https://fsmobile.tx.kugou.com/path/audio.mp3"]);

        let mut untrusted = tracker;
        untrusted.url =
            vec!["https://new-cdn.example:8443/media/audio.mp3?signature=opaque".to_owned()];
        assert!(map_tracker_urls(&untrusted).is_ok());
        untrusted.url = vec!["https://user:password@new-cdn.example/audio.mp3".to_owned()];
        assert!(map_tracker_urls(&untrusted).is_err());
    }

    #[test]
    fn new_producer_cdn_protocol_and_query_are_not_rewritten() {
        let media = "http://new-cdn.example:8080/audio.mp3?signature=opaque";
        assert_eq!(normalize_media_url(media).unwrap(), media);
        assert_eq!(normalize_image_url(media).as_deref(), Some(media));
    }

    #[test]
    fn privilege_and_trial_parsers_keep_media_identities_and_byte_window_exact() {
        let response = r#"{
          "status":1,"error_code":0,"message":"",
          "data":[{
            "type":"audio","id":"20505418","album_id":"966846",
            "album_audio_id":"32100650","hash":"BASEHASH","name":"track",
            "quality":"128","privilege":10,"status":0,"fail_process":12,"pay_type":3,
            "info":{"duration":269000,"filesize":4317292,"bitrate":128,"extname":"mp3"},
            "trans_param":{"hash_offset":{
              "start_byte":0,"end_byte":960115,"start_ms":0,"end_ms":60000,
              "offset_hash":"OFFSET","clip_hash":"CLIP","file_type":0
            }}
          }]
        }"#;
        let privilege =
            parse_privilege_response(response.as_bytes(), 32_100_650, 966_846, "basehash")
                .expect("parse privilege");
        let offset = privilege
            .trans_param
            .hash_offset
            .as_ref()
            .expect("trial offsets");
        assert_eq!(
            trial_from_offsets(Some(offset)),
            Some(TrialWindow {
                start_ms: 0,
                end_ms: 60_000
            })
        );
        assert_eq!(trial_size_from_offsets(Some(offset)), Some(960_116));
        assert!(parse_privilege_response(response.as_bytes(), 1, 966_846, "basehash").is_err());
    }

    #[test]
    fn detail_resolves_separate_identities_and_preserves_every_quality_tier() {
        let metadata = r#"{
          "msg":"","status":1,"error_code":0,
          "data":[{
            "__status":1,
            "authors":[{
              "sisp":1,"identity":1,
              "base":{
                "author_id":3520,"author_name":"周杰伦","is_publish":1,
                "language":"华语","avatar":"http://singerimg.kugou.com/head/{size}/jay.jpg",
                "identity":1135,"type":1,"country":"中国","birthday":"1979-01-18"
              }
            }],
            "album_info":{
              "album_id":966846,"album_name":"叶惠美","publish_date":"2003-07-31",
              "is_publish":1,"cover":"http://imge.kugou.com/stdmusic/{size}/cover.jpg",
              "category":1
            },
            "class":[{"status":0,"usage":0,"type":3,"level":1}],
            "base":{
              "album_id":966846,"songname":"晴天","author_name":"周杰伦",
              "album_name":"叶惠美","version":1,"language":"国语",
              "publish_date":"2003-07-31","wide_audio_id":20505418,
              "is_publish":1,"provider":0,"big_pack_id":6540815,"final_id":0,
              "audio_id":20505418,"similar_audio_id":20505418,
              "album_audio_id":32100650,"audio_group_id":689
            }
          }]
        }"#;
        let audio = r#"{
          "status":1,"error_code":0,"errcode":0,"errmsg":"",
          "data":[{
            "timelength":"269000","audio_group_id":"689",
            "audio_name":"周杰伦 - 晴天","audio_id":"20505418","is_publish":"1",
            "language":"国语","hash":"BASE","hash_128":"BASE",
            "filesize":"4317292","filesize_128":"4317292","bitrate":"128",
            "timelength_128":"269000","hash_320":"HIGH","filesize_320":"10792943",
            "timelength_320":"269000","hash_flac":"FLAC","filesize_flac":"31729524",
            "bitrate_flac":"940","timelength_flac":"269000","hash_ape":"APE",
            "filesize_ape":"32000000","bitrate_ape":"950","timelength_ape":"269000",
            "hash_high":"HIRES","filesize_high":"55296047","bitrate_high":"1639",
            "timelength_high":"269000","hash_super":"MASTER",
            "filesize_super":"70000000","bitrate_super":"2100",
            "timelength_super":"269000"
          }]
        }"#;
        let metadata = parse_track_metadata(metadata.as_bytes(), 32_100_650)
            .expect("parse track metadata response");
        let audio = parse_audio_metadata(audio.as_bytes(), "20505418")
            .expect("parse audio metadata response");
        let track = map_track_detail(32_100_650, metadata, audio).expect("map detail");

        assert_eq!(track.resource_ref.to_string(), "kugou:32100650");
        assert_eq!(track.name, "晴天");
        assert_eq!(track.duration_ms, Some(269_000));
        assert_eq!(
            track
                .album
                .as_ref()
                .and_then(|album| album.cover_url.as_deref()),
            Some("https://imge.kugou.com/stdmusic/400/cover.jpg")
        );
        assert_eq!(
            track.available_qualities,
            [
                Quality::Standard,
                Quality::High,
                Quality::Lossless,
                Quality::Hires,
                Quality::Master
            ]
        );
        assert_eq!(track.extensions["album_audio_id"], "32100650");
        assert_eq!(track.extensions["audio_id"], "20505418");
        assert_eq!(track.extensions["qualities"]["lossless"]["hash"], "FLAC");
        assert_eq!(track.extensions["qualities"]["lossless_ape"]["hash"], "APE");
        assert!(track.playable.is_none());
    }

    #[test]
    fn detail_rejects_mismatched_album_audio_and_audio_identities() {
        let wrong_album_audio = r#"{
          "status":1,"error_code":0,
          "data":[{"__status":1,"base":{"album_audio_id":1,"audio_id":20505418}}]
        }"#;
        assert!(parse_track_metadata(wrong_album_audio.as_bytes(), 32_100_650).is_err());

        let wrong_audio = r#"{
          "status":1,"error_code":0,"errcode":0,
          "data":[{"audio_id":"32100650","audio_name":"wrong","hash":"HASH"}]
        }"#;
        assert!(parse_audio_metadata(wrong_audio.as_bytes(), "20505418").is_err());
    }

    #[tokio::test]
    #[ignore = "requires live KuGou network access"]
    async fn live_public_track_search_returns_stable_results() {
        let client = KugouClient::new(&KugouConfig::default()).expect("create client");
        let page = client
            .search_tracks_page("周杰伦", 1, 3)
            .await
            .expect("live KuGou search");
        assert!(page.total > 0);
        assert!(!page.tracks.is_empty());
        assert!(
            page.tracks
                .iter()
                .all(|track| track.platform == Platform::Kugou)
        );
    }

    #[tokio::test]
    #[ignore = "requires live KuGou access"]
    async fn live_new_account_auth_does_not_issue_anonymous_authorization() {
        let client = KugouClient::new(&KugouConfig::default()).unwrap();
        let identity = client.registered_device().await.unwrap();
        let now = unix_seconds_now();
        let mut parameters = BTreeMap::from([
            ("appid", ANDROID_APP_ID.to_string()),
            ("clientver", ANDROID_CLIENT_VERSION.to_string()),
            ("clienttime", now.to_string()),
            ("dfid", identity.dfid().to_owned()),
            ("mid", identity.mid.clone()),
            ("module_id", "51".to_owned()),
            ("uuid", "-".to_owned()),
        ]);
        let signature = android_signature_for_parameters(&parameters, &[]);
        parameters.insert("signature", signature);
        let response = client
            .android_get(
                "https://trackercdngz.kugou.com/v1/user_verify",
                now,
                &identity,
            )
            .query(&parameters)
            .send()
            .await
            .unwrap();
        let bytes = read_bounded_response(response, "KuGou anonymous Auth audit")
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["status"], 0);
        assert_eq!(body["error_code"], 35002);
        assert!(
            body.pointer("/data/auth")
                .is_none_or(|value| value.as_str().is_none_or(str::is_empty))
        );
    }

    #[tokio::test]
    #[ignore = "requires live KuGou network access"]
    async fn live_public_track_detail_preserves_album_audio_identity() {
        let client = KugouClient::new(&KugouConfig::default()).expect("create client");
        let track = client
            .track_detail(32_100_650)
            .await
            .expect("live KuGou track detail");
        assert_eq!(track.resource_ref.to_string(), "kugou:32100650");
        assert_eq!(track.extensions["audio_id"], "20505418");
        assert!(track.available_qualities.contains(&Quality::Standard));
    }

    #[tokio::test]
    #[ignore = "requires live KuGou network access"]
    async fn live_public_playlist_supports_non_aligned_offsets() {
        let client = KugouClient::new(&KugouConfig::default()).expect("create client");
        let collection_id = "collection_3_1708619358_54_0";
        let playlist = client
            .playlist_detail(collection_id)
            .await
            .expect("live KuGou playlist detail");
        assert_eq!(playlist.resource_ref.id(), collection_id);
        assert!(playlist.track_count.is_some_and(|count| count > 2));

        let page = client
            .playlist_tracks(collection_id, &PageRequest::new(2, 1))
            .await
            .expect("live KuGou playlist continuation");
        assert_eq!(page.pagination.offset, 1);
        assert_eq!(page.items.len(), 2);
        assert_eq!(page.items[0].extensions["playlist_position"], 1);
    }

    #[tokio::test]
    #[ignore = "requires live KuGou network access"]
    async fn live_anonymous_device_registration_persists_and_refreshes_invalid_dfid() {
        let path = std::env::temp_dir().join(format!(
            "tuneweave-kugou-live-device-{}-{}.json",
            std::process::id(),
            rand::random::<u64>()
        ));
        let config = KugouConfig {
            device_path: Some(path.clone()),
            ..KugouConfig::default()
        };
        let first_client = KugouClient::new(&config).expect("create first client");
        let first = first_client
            .registered_device()
            .await
            .expect("register live device");
        assert_eq!(first.dfid().len(), 24);
        drop(first_client);

        let second_client = KugouClient::new(&config).expect("reopen client");
        let cached = second_client
            .device_identity()
            .expect("read cached identity");
        assert_eq!(cached.guid, first.guid);
        assert_eq!(cached.mid, first.mid);
        assert_eq!(cached.dfid, first.dfid);
        drop(second_client);

        let mut stored: Value =
            serde_json::from_slice(&std::fs::read(&path).expect("read device state"))
                .expect("decode device state");
        stored["dfid"] = json!("invalid");
        std::fs::write(
            &path,
            serde_json::to_vec(&stored).expect("encode invalid device state"),
        )
        .expect("write invalid device state");

        let refreshed_client = KugouClient::new(&config).expect("reopen invalid client");
        let refreshed = refreshed_client
            .registered_device()
            .await
            .expect("refresh live device registration");
        assert_ne!(refreshed.guid, first.guid);
        assert_ne!(refreshed.mid, first.mid);
        assert_eq!(refreshed.dfid().len(), 24);
        assert_ne!(refreshed.dfid(), "invalid");

        let track = refreshed_client
            .track_detail(100_063_739)
            .await
            .expect("load track with refreshed device");
        let stream = refreshed_client
            .stream(&track, &StreamRequest::default())
            .await
            .expect("resolve media with refreshed device");
        assert_eq!(stream.resolved_track.to_string(), "kugou:100063739");
        assert!(stream.url.starts_with("https://"));
        assert!(stream.trial.is_none());

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    #[ignore = "requires live KuGou network access"]
    async fn live_public_lyrics_preserve_krc_over_lrc() {
        let client = KugouClient::new(&KugouConfig::default()).expect("create client");
        let lyrics = client.lyrics(32_100_650).await.expect("live KuGou lyrics");
        assert_eq!(lyrics.track_ref.to_string(), "kugou:32100650");
        assert_eq!(lyrics.format, "krc");
        assert!(
            lyrics.word_synced.as_deref().is_some_and(|text| {
                text.contains("[249072,3848]") && text.contains("<0,200,0>")
            })
        );
        assert!(
            lyrics
                .plain
                .as_deref()
                .is_some_and(|text| text.contains("[04:09.07]"))
        );
    }
}
