#[path = "client/neapi.rs"]
mod neapi_requests;
use std::{
    collections::BTreeMap,
    fmt,
    net::Ipv4Addr,
    process,
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::identity::{Identities, cookie_value};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use md5::{Digest, Md5};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{Client, ClientBuilder, Proxy, RequestBuilder, StatusCode, header, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tuneweave_core::{
    AccountCredentialStore, AntiCheatTokenVersion, ErrorCode, Platform, Result, TuneWeaveError,
    UpstreamBusinessClass, UpstreamOutcome, UpstreamRequestSummary,
};
use url::Url;

use crate::crypto::{
    build_xeapi_plaintext, decrypt_eapi_response, decrypt_xeapi_public_key, encode_form,
    encrypt_eapi, encrypt_linuxapi, encrypt_weapi, encrypt_xeapi, xeapi_sign,
};

const DEFAULT_BASE_URL: &str = "https://interface.music.163.com";
const DEFAULT_XEAPI_BASE_URL: &str = "https://interface3.music.163.com";
const DEFAULT_WEB_BASE_URL: &str = "https://music.163.com";
const DEFAULT_ANTI_CHEAT_V2_URL: &str = "";
const DEFAULT_ANTI_CHEAT_V3_URL: &str = "https://ac.dun.163yun.com/v3/b?pn=YD00000558929251";
const IMAGE_UPLOAD_BASE_URL: &str = "https://nosup-hz1.127.net/yyimgs";
const VOICE_UPLOAD_BASE_URL: &str = "https://ymusic.nos-hz.163yun.com";
const VOICE_UPLOAD_PART_BYTES: usize = 10 * 1024 * 1024;
const CLOUD_UPLOAD_LBS_URL: &str = "https://wanproxy.127.net/lbs";
const MAX_VOICE_LYRIC_DOCUMENT_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_USER_AGENT: &str = "NeteaseMusic 9.0.90/5038 (iPhone; iOS 16.2; zh_CN)";
const DEFAULT_WEB_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) \
AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36 Edg/124.0.0.0";
const LINUXAPI_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
(KHTML, like Gecko) Chrome/60.0.3112.90 Safari/537.36";
const XEAPI_USER_AGENT: &str = "NeteaseMusic/9.1.65.240927161425(9001065);Dalvik/2.1.0 \
(Linux; U; Android 14; 23013RK75C Build/UKQ1.230804.001)";
const JAVASCRIPT_ENCODE_URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'!')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'*')
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
static REQUEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct NeteaseConfig {
    /// Server-controlled endpoint for encrypted listening logs.
    pub clientlog_base_url: String,
    pub base_url: String,
    pub xeapi_base_url: String,
    pub web_base_url: String,
    /// Loopback Watchman SDK adapter endpoint. Empty disables V2 acquisition.
    pub anti_cheat_v2_url: String,
    /// Backward-compatible v3 registration URL override.
    pub anti_cheat_url: String,
    pub cookie: Option<String>,
    pub timeout: Duration,
    pub user_agent: String,
    pub web_user_agent: String,
    /// A server-controlled forward proxy. It is never accepted from an API request.
    pub proxy_url: Option<String>,
    /// A fixed server-controlled IPv4 identity sent as X-Real-IP and X-Forwarded-For.
    pub real_ip: Option<Ipv4Addr>,
    /// Select one Chinese IPv4 identity when the client starts and reuse it for all requests.
    pub random_cn_ip: bool,
    pub credential_store: Option<Arc<dyn AccountCredentialStore>>,
}

impl Default for NeteaseConfig {
    fn default() -> Self {
        Self {
            clientlog_base_url: "https://clientlog3.music.163.com".to_owned(),
            base_url: DEFAULT_BASE_URL.to_owned(),
            xeapi_base_url: DEFAULT_XEAPI_BASE_URL.to_owned(),
            web_base_url: DEFAULT_WEB_BASE_URL.to_owned(),
            anti_cheat_v2_url: DEFAULT_ANTI_CHEAT_V2_URL.to_owned(),
            anti_cheat_url: DEFAULT_ANTI_CHEAT_V3_URL.to_owned(),
            cookie: None,
            timeout: Duration::from_secs(15),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            web_user_agent: DEFAULT_WEB_USER_AGENT.to_owned(),
            proxy_url: None,
            real_ip: None,
            random_cn_ip: false,
            credential_store: None,
        }
    }
}

#[derive(Clone)]
pub struct NeteaseClient {
    clientlog_base_url: String,
    http: Client,
    asset_http: Client,
    base_url: String,
    xeapi_base_url: String,
    web_base_url: String,
    anti_cheat_v2_url: String,
    anti_cheat_v3_url: String,
    web_user_agent: String,
    cookie: Option<String>,
    session_marker: Arc<()>,
    #[cfg(test)]
    cloud_servers_test_url: Option<String>,
    identities: Arc<Identities>,
    identity_scope: String,
    vivid_profile: bool,
    device_id: String,
    web_client_id: String,
    real_ip: Option<Ipv4Addr>,
    xeapi_state: Arc<RwLock<XeapiState>>,
    neapi_config: neapi_requests::ConfigurationCache,
    anti_cheat_v3_token: Arc<RwLock<Option<(String, Instant)>>>,
    base_upstream_host: &'static str,
    web_upstream_host: &'static str,
    xeapi_upstream_host: &'static str,
    proxy_configured: bool,
}

#[derive(Clone, Default)]
struct XeapiState {
    public_key: Option<XeapiPublicKey>,
    session_id: String,
    session_key: String,
}

#[derive(Clone)]
struct XeapiPublicKey {
    public_key: [u8; 32],
    version: String,
    server_key: String,
}

#[derive(Deserialize)]
struct XeapiPublicKeyWire {
    #[serde(rename = "publicKey")]
    public_key: String,
    version: String,
    sk: String,
}

#[derive(Serialize)]
struct LinuxApiPayload<'a> {
    method: &'static str,
    url: String,
    params: &'a Map<String, Value>,
}

#[derive(Clone)]
pub struct NeteaseResponse {
    pub status: StatusCode,
    pub body: Value,
    pub cookies: Vec<String>,
}

#[derive(Clone)]
pub struct NeteaseAnonymousRegistration {
    pub device_id: String,
    pub body: Value,
    session_cookie: String,
}

impl fmt::Debug for NeteaseAnonymousRegistration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NeteaseAnonymousRegistration")
            .field("device_id", &self.device_id)
            .field("code", &response_code(&self.body))
            .field("has_session_cookie", &true)
            .finish()
    }
}

impl NeteaseAnonymousRegistration {
    #[must_use]
    pub fn session_cookie(&self) -> &str {
        &self.session_cookie
    }

    #[must_use]
    pub fn into_session_cookie(self) -> String {
        self.session_cookie
    }
}

impl fmt::Debug for NeteaseResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NeteaseResponse")
            .field("status", &self.status)
            .field("code", &response_code(&self.body))
            .field("cookie_count", &self.cookies.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NeteaseQrLogin {
    pub key: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NeteaseQrState {
    Waiting,
    Scanned,
    Confirmed,
    Expired,
    Failed,
}

#[derive(Clone, Eq, PartialEq)]
pub struct NeteaseQrCheck {
    pub code: i64,
    pub state: NeteaseQrState,
    pub message: Option<String>,
    session_cookie: Option<String>,
}

impl fmt::Debug for NeteaseQrCheck {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NeteaseQrCheck")
            .field("code", &self.code)
            .field("state", &self.state)
            .field("message", &self.message)
            .field("has_session_cookie", &self.session_cookie.is_some())
            .finish()
    }
}

impl NeteaseQrCheck {
    #[must_use]
    pub fn session_cookie(&self) -> Option<&str> {
        self.session_cookie.as_deref()
    }

    #[must_use]
    pub fn into_session_cookie(self) -> Option<String> {
        self.session_cookie
    }
}

#[derive(Serialize)]
struct EapiHeader<'a> {
    osver: &'a str,
    #[serde(rename = "deviceId")]
    device_id: &'a str,
    os: &'a str,
    appver: &'a str,
    versioncode: &'a str,
    mobilename: &'a str,
    buildver: String,
    resolution: &'a str,
    __csrf: &'a str,
    channel: &'a str,
    #[serde(rename = "requestId")]
    request_id: String,
    #[serde(rename = "MUSIC_U", skip_serializing_if = "Option::is_none")]
    music_u: Option<&'a str>,
    #[serde(rename = "MUSIC_A", skip_serializing_if = "Option::is_none")]
    music_a: Option<&'a str>,
    #[serde(rename = "NMTID", skip_serializing_if = "Option::is_none")]
    nmtid: Option<&'a str>,
}

impl NeteaseClient {
    pub fn new(config: NeteaseConfig) -> Result<Self> {
        if config.random_cn_ip && config.real_ip.is_some() {
            return Err(TuneWeaveError::invalid_request(
                "NetEase fixed and random network identities are mutually exclusive",
            )
            .with_platform(Platform::Netease));
        }
        let proxy_configured = config
            .proxy_url
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| !value.is_empty());
        let base_upstream_host =
            configured_upstream_host(&config.base_url, "interface.music.163.com");
        let web_upstream_host = configured_upstream_host(&config.web_base_url, "music.163.com");
        let xeapi_upstream_host =
            configured_upstream_host(&config.xeapi_base_url, "interface3.music.163.com");
        let http = configure_proxy(
            Client::builder()
                .timeout(config.timeout)
                .retry(reqwest::retry::never())
                .connect_timeout(Duration::from_secs(8))
                .user_agent(config.user_agent)
                .redirect(Policy::none()),
            config.proxy_url.as_deref(),
        )?
        .build()
        .map_err(|error| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                format!("failed to build NetEase HTTP client: {error}"),
            )
            .with_platform(Platform::Netease)
        })?;
        let asset_http = configure_proxy(
            Client::builder()
                .timeout(config.timeout)
                .connect_timeout(Duration::from_secs(8))
                .user_agent(&config.web_user_agent)
                .redirect(Policy::none()),
            config.proxy_url.as_deref(),
        )?
        .build()
        .map_err(|error| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                format!("failed to build NetEase asset HTTP client: {error}"),
            )
            .with_platform(Platform::Netease)
        })?;

        let seed = format!(
            "{}:{}:{}",
            process::id(),
            unix_time_millis(),
            REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        );
        let device_id = hex::encode(Md5::digest(seed.as_bytes()));
        let web_client_id = format!(
            "{}.{}.01.0",
            (0..6)
                .map(|_| char::from(b'a' + rand::random_range(0_u8..26)))
                .collect::<String>(),
            unix_time_millis()
        );

        let real_ip = if config.random_cn_ip {
            Some(random_chinese_ipv4())
        } else {
            config.real_ip
        };

        let identities = Arc::new(Identities::new(config.credential_store.clone())?);
        Ok(Self {
            clientlog_base_url: config.clientlog_base_url.trim_end_matches('/').to_owned(),
            http,
            asset_http,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            xeapi_base_url: config.xeapi_base_url.trim_end_matches('/').to_owned(),
            web_base_url: config.web_base_url.trim_end_matches('/').to_owned(),
            anti_cheat_v2_url: config.anti_cheat_v2_url,
            anti_cheat_v3_url: config.anti_cheat_url,
            web_user_agent: config.web_user_agent,
            cookie: config.cookie,
            session_marker: Arc::new(()),
            #[cfg(test)]
            cloud_servers_test_url: None,
            identities,
            identity_scope: "anonymous".to_owned(),
            vivid_profile: false,
            device_id,
            web_client_id,
            real_ip,
            xeapi_state: Arc::new(RwLock::new(XeapiState::default())),
            neapi_config: Arc::new(tokio::sync::Mutex::new(None)),
            anti_cheat_v3_token: Arc::new(RwLock::new(None)),
            base_upstream_host,
            web_upstream_host,
            xeapi_upstream_host,
            proxy_configured,
        })
    }

    pub async fn request_eapi(&self, path: &str, payload: Value) -> Result<NeteaseResponse> {
        self.request_eapi_inner(path, payload, None, None).await
    }

    pub(crate) async fn submit_listening_log(&self, record: &[u8]) -> Result<()> {
        use crate::scrobble::{LogIdentity, UploadResponse};
        let cookie = self.cookie.as_deref();
        let session = cookie_value(cookie, "MUSIC_U")
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                TuneWeaveError::new(
                    ErrorCode::AuthenticationRequired,
                    "NetEase scrobble requires a logged-in session",
                )
                .with_platform(Platform::Netease)
            })?;
        let nmtid = self.identities.current(&self.identity_scope, cookie)?;
        let metadata = LogIdentity {
            session,
            session_id: cookie_value(cookie, "JSESSIONID-WYYY").unwrap_or(""),
            nmtid: nmtid.as_deref().unwrap_or(""),
            namespace: "1.0.0",
            client_id: &self.web_client_id,
            csrf: cookie_value(cookie, "__csrf").unwrap_or(""),
            device_id: &self.device_id,
            appver: "3.1.35.205293",
            channel: "netease",
            os: "pc",
            osver: "Microsoft-Windows-10-Professional-build-19045-64bit",
        };
        let metadata = serde_json::to_vec(&metadata).map_err(json_error)?;
        let encrypted = crate::scrobble::encrypt(&metadata, record)?;
        let name = format!("op_{}_0_{}", process::id(), rand::random::<u32>());
        let boundary = hex::encode(rand::random::<[u8; 16]>());
        let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: multipart/form-data\r\n\r\n").into_bytes();
        body.extend_from_slice(&encrypted);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let endpoint = format!(
            "{}/api/clientlog/encrypt/upload?multiupload=true",
            self.clientlog_base_url
        );
        let request = self
            .apply_network_identity(self.http.post(endpoint))
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .header(header::REFERER, "https://music.163.com/di")
            .header(header::USER_AGENT, "NeteaseMusicDesktop/3.1.35")
            // Credentials are encoded in the protocol metadata. A minimal cookie
            // retains the selected session without forwarding unrelated cookies.
            .header(
                header::COOKIE,
                format!("MUSIC_U={session}; os=pc; appver=3.1.35.205293"),
            )
            .body(body);
        let started = Instant::now();
        let mut status = None;
        let outcome = async {
            let response = request.send().await.map_err(|_| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase listening log transport failed",
                )
                .with_platform(Platform::Netease)
            })?;
            status = Some(response.status());
            if !response.status().is_success() {
                let code = match response.status().as_u16() {
                    401 => ErrorCode::AuthenticationRequired,
                    403 => ErrorCode::PermissionDenied,
                    429 => ErrorCode::RateLimited,
                    _ => ErrorCode::UpstreamError,
                };
                return Err(
                    TuneWeaveError::new(code, "NetEase listening log HTTP request failed")
                        .with_platform(Platform::Netease)
                        .with_details(json!({"upstream_status":response.status().as_u16(),"upstream_http_status":response.status().as_u16()})),
                );
            }
            // Do not include arbitrary upstream text: it may echo encrypted
            // metadata or credentials. Keep only the typed acknowledgement.
            let receipt = response.json::<UploadResponse>().await.map_err(|_| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "invalid NetEase listening log receipt",
                )
                .with_platform(Platform::Netease)
            })?;
            crate::scrobble::check_receipt(receipt, &name)
        }
        .await;
        self.log_uninspected_upstream_request(
            "scrobble_upload",
            "clientlog3.music.163.com",
            "/api/clientlog/encrypt/upload",
            status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn request_eapi_with_check_token_v2(
        &self,
        path: &str,
        payload: Value,
    ) -> Result<NeteaseResponse> {
        let (token, _) = self
            .anti_cheat_token(AntiCheatTokenVersion::V2, false)
            .await?;
        self.request_eapi_inner(path, payload, Some(&token), None)
            .await
    }

    pub async fn request_eapi_with_nos_token(
        &self,
        path: &str,
        payload: Value,
        nos_token: &str,
    ) -> Result<NeteaseResponse> {
        self.request_eapi_inner(path, payload, None, Some(nos_token))
            .await
    }

    async fn request_eapi_inner(
        &self,
        path: &str,
        payload: Value,
        anti_cheat_token: Option<&str>,
        nos_token: Option<&str>,
    ) -> Result<NeteaseResponse> {
        if !path.starts_with("/api/") {
            return Err(TuneWeaveError::invalid_request(
                "NetEase EAPI paths must start with /api/",
            )
            .with_platform(Platform::Netease));
        }

        let cookie = CookieValues::parse(self.cookie.as_deref());
        let nmtid = self
            .identities
            .current(&self.identity_scope, self.cookie.as_deref())?;
        let header = EapiHeader {
            osver: "Microsoft-Windows-10-Professional-build-19045-64bit",
            device_id: &self.device_id,
            os: if self.vivid_profile { "android" } else { "pc" },
            appver: if self.vivid_profile {
                "9.5.61"
            } else {
                "3.1.17.204416"
            },
            versioncode: "140",
            mobilename: "",
            buildver: unix_time_seconds().to_string(),
            resolution: "1920x1080",
            __csrf: cookie.csrf.unwrap_or(""),
            channel: "netease",
            request_id: request_id(),
            music_u: cookie.music_u,
            music_a: cookie.music_a,
            nmtid: nmtid.as_deref(),
        };
        let mut payload = payload_object(payload)?;
        let encrypted_response = encrypted_response_requested(&payload);
        payload
            .entry("e_r".to_owned())
            .or_insert(Value::Bool(false));
        payload.insert(
            "header".to_owned(),
            serde_json::to_value(&header).map_err(json_error)?,
        );
        let payload = serde_json::to_string(&payload).map_err(json_error)?;
        let params = encrypt_eapi(path, &payload);
        let endpoint = format!(
            "{}/eapi/{}",
            self.base_url,
            path.trim_start_matches("/api/")
        );
        let mut request = self.apply_network_identity(
            self.http
                .post(endpoint)
                .header(header::COOKIE, encode_cookie_header(&header)),
        );
        if let Some(token) = anti_cheat_token {
            request = request.header("X-antiCheatToken", token);
        }
        if let Some(token) = nos_token {
            let token = token.parse::<header::HeaderValue>().map_err(|_| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase returned an invalid voice upload token",
                )
                .with_platform(Platform::Netease)
            })?;
            request = request.header("x-nos-token", token);
        }
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request
                .form(&[("params", params)])
                .send()
                .await
                .map_err(request_error)?;
            http_status = Some(response.status());
            let response = parse_response_with_encryption(response, encrypted_response).await?;
            self.identities.observe(
                &self.identity_scope,
                self.cookie.as_deref(),
                &response.cookies,
            )?;
            Ok(response)
        }
        .await;
        self.log_uninspected_upstream_request(
            "eapi_request",
            self.base_upstream_host,
            "/eapi/{path}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn request_weapi(&self, path: &str, payload: Value) -> Result<NeteaseResponse> {
        if !path.starts_with("/api/") {
            return Err(TuneWeaveError::invalid_request(
                "NetEase WeAPI paths must start with /api/",
            )
            .with_platform(Platform::Netease));
        }

        let cookie = CookieValues::parse(self.cookie.as_deref());
        let mut payload = payload_object(payload)?;
        let encrypted_response = encrypted_response_requested(&payload);
        payload
            .entry("e_r".to_owned())
            .or_insert(Value::Bool(false));
        payload.insert(
            "csrf_token".to_owned(),
            Value::String(cookie.csrf.unwrap_or("").to_owned()),
        );
        let payload = serde_json::to_string(&payload).map_err(json_error)?;
        let encrypted = encrypt_weapi(&payload);
        let endpoint = format!(
            "{}/weapi/{}",
            self.web_base_url,
            path.trim_start_matches("/api/")
        );
        let request = self.apply_network_identity(
            self.http
                .post(endpoint)
                .header(header::REFERER, &self.web_base_url)
                .header(header::USER_AGENT, &self.web_user_agent)
                .header(
                    header::COOKIE,
                    weapi_cookie_header(
                        Some(&self.cookie_with_identity()?),
                        &self.device_id,
                        &self.web_client_id,
                        path,
                    ),
                )
                .form(&[
                    ("params", encrypted.params),
                    ("encSecKey", encrypted.enc_sec_key),
                ]),
        );
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response_with_encryption(response, encrypted_response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "weapi_request",
            self.web_upstream_host,
            "/weapi/{path}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn request_api(&self, path: &str, payload: Value) -> Result<NeteaseResponse> {
        validate_api_path(path, "API")?;
        let cookie = CookieValues::parse(self.cookie.as_deref());
        let nmtid = self
            .identities
            .current(&self.identity_scope, self.cookie.as_deref())?;
        let header = EapiHeader {
            osver: "Microsoft-Windows-10-Professional-build-19045-64bit",
            device_id: &self.device_id,
            os: "pc",
            appver: "3.1.17.204416",
            versioncode: "140",
            mobilename: "",
            buildver: unix_time_seconds().to_string(),
            resolution: "1920x1080",
            __csrf: cookie.csrf.unwrap_or(""),
            channel: "netease",
            request_id: request_id(),
            music_u: cookie.music_u,
            music_a: cookie.music_a,
            nmtid: nmtid.as_deref(),
        };
        let mut payload = payload_object(payload)?;
        payload
            .entry("e_r".to_owned())
            .or_insert(Value::Bool(false));
        let request = self.apply_network_identity(
            self.http
                .post(format!("{}{}", self.base_url, path))
                .header(header::COOKIE, encode_cookie_header(&header))
                .header(
                    header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded;charset=utf-8",
                )
                .body(encode_form(&payload, false)),
        );
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response(response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "api_request",
            self.base_upstream_host,
            "/api/{path}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn match_audio(
        &self,
        fingerprint: &str,
        duration_seconds: u32,
    ) -> Result<NeteaseResponse> {
        let duration = duration_seconds.to_string();
        let fingerprint = utf8_percent_encode(fingerprint, NON_ALPHANUMERIC);
        let endpoint = format!(
            "{}/api/music/audio/match?sessionId=0123456789abcdef&algorithmCode=shazam_v2&duration={duration}&rawdata={fingerprint}&times=1&decrypt=1",
            self.base_url
        );
        let request = self.apply_network_identity(self.http.get(endpoint));
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response(response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "audio_fingerprint_match",
            self.base_upstream_host,
            "/api/music/audio/match",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn fetch_voice_lyric_document(&self, url: &str) -> Result<Value> {
        let url = validate_voice_lyric_url(url)?;
        let upstream_host = voice_lyric_upstream_host(&url);
        let request = self.asset_http.get(url);
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let mut response = request.send().await.map_err(request_error)?;
            let status = response.status();
            http_status = Some(status);
            if !status.is_success() {
                return Err(TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    format!("NetEase voice lyric asset returned HTTP {status}"),
                )
                .with_platform(Platform::Netease)
                .retryable(status.is_server_error())
                .with_details(
                    json!({ "status": status.as_u16(), "upstream_http_status": status.as_u16() }),
                ));
            }
            if response.content_length().is_some_and(|length| {
                length > u64::try_from(MAX_VOICE_LYRIC_DOCUMENT_BYTES).unwrap_or(u64::MAX)
            }) {
                return Err(voice_lyric_document_too_large());
            }

            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(request_error)? {
                let next_length = bytes.len().checked_add(chunk.len()).ok_or_else(|| {
                    TuneWeaveError::new(
                        ErrorCode::UpstreamError,
                        "NetEase voice lyric asset size overflowed",
                    )
                    .with_platform(Platform::Netease)
                })?;
                if next_length > MAX_VOICE_LYRIC_DOCUMENT_BYTES {
                    return Err(voice_lyric_document_too_large());
                }
                bytes.extend_from_slice(&chunk);
            }
            serde_json::from_slice(&bytes).map_err(|error| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase voice lyric asset returned invalid JSON",
                )
                .with_platform(Platform::Netease)
                .with_json_source(&error)
            })
        }
        .await;
        self.log_uninspected_upstream_request(
            "voice_lyric_asset",
            upstream_host,
            "/{voice_lyric_asset}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn allocate_image_upload(&self, filename: &str) -> Result<NeteaseResponse> {
        self.request_weapi(
            "/api/nos/token/alloc",
            json!({
                "bucket": "yyimgs",
                "ext": "jpg",
                "filename": filename,
                "local": false,
                "nos_product": 0,
                "return_body": r#"{"code":200,"size":"$(ObjectSize)"}"#,
                "type": "other"
            }),
        )
        .await
    }

    pub async fn upload_image(
        &self,
        object_key: &str,
        token: &str,
        content_type: &str,
        data: &[u8],
    ) -> Result<NeteaseResponse> {
        let object_key = object_key.trim();
        if object_key.is_empty() || object_key.contains(['?', '#']) {
            return Err(TuneWeaveError::new(
                ErrorCode::UpstreamError,
                "NetEase returned an invalid image upload object key",
            )
            .with_platform(Platform::Netease));
        }
        let token = token.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::UpstreamError,
                "NetEase returned an invalid image upload token",
            )
            .with_platform(Platform::Netease)
        })?;
        let content_type = content_type.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::invalid_request("image content type is not a valid HTTP header")
                .with_platform(Platform::Netease)
        })?;
        let endpoint =
            format!("{IMAGE_UPLOAD_BASE_URL}/{object_key}?offset=0&complete=true&version=1.0");
        let request = self
            .http
            .post(endpoint)
            .header("x-nos-token", token)
            .header(header::CONTENT_TYPE, content_type)
            .body(data.to_vec());
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response(response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "image_upload",
            "nosup-hz1.127.net",
            "/yyimgs/{object_key}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn upload_voice_audio(
        &self,
        object_key: &str,
        token: &str,
        content_type: &str,
        data: &[u8],
    ) -> Result<Value> {
        if data.is_empty() {
            return Err(
                TuneWeaveError::invalid_request("voice upload body must not be empty")
                    .with_platform(Platform::Netease),
            );
        }
        let object_url = voice_upload_object_url(object_key)?;
        let token = token.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::UpstreamError,
                "NetEase returned an invalid voice upload token",
            )
            .with_platform(Platform::Netease)
        })?;
        let content_type = content_type.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::invalid_request("voice content type is not a valid HTTP header")
                .with_platform(Platform::Netease)
        })?;

        let initiate_request = self
            .http
            .post(format!("{object_url}?uploads"))
            .timeout(Duration::from_secs(300))
            .header("x-nos-token", token.clone())
            .header("X-Nos-Meta-Content-Type", content_type.clone());
        let started = Instant::now();
        let mut http_status = None;
        let initiate_outcome = async {
            let response = initiate_request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            ensure_voice_upload_http_success(response.status(), "multipart initiation")?;
            let initiate_xml = response.text().await.map_err(request_error)?;
            xml_element_text(&initiate_xml, "UploadId").ok_or_else(|| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase voice upload initiation did not return an upload id",
                )
                .with_platform(Platform::Netease)
            })
        }
        .await;
        self.log_validated_upstream_request(
            "voice_upload_initiate",
            "ymusic.nos-hz.163yun.com",
            "/{object_key}",
            http_status,
            started,
            &initiate_outcome,
        );
        let upload_id = initiate_outcome?;

        let mut etags = Vec::new();
        for (index, chunk) in data.chunks(VOICE_UPLOAD_PART_BYTES).enumerate() {
            let part_number = index + 1;
            let mut part_url = Url::parse(&object_url).map_err(|_| {
                TuneWeaveError::new(
                    ErrorCode::InternalError,
                    "failed to construct the NetEase voice upload URL",
                )
                .with_platform(Platform::Netease)
            })?;
            part_url
                .query_pairs_mut()
                .append_pair("partNumber", &part_number.to_string())
                .append_pair("uploadId", &upload_id);
            let request = self
                .http
                .put(part_url)
                .timeout(Duration::from_secs(300))
                .header("x-nos-token", token.clone())
                .header(header::CONTENT_TYPE, content_type.clone())
                .header(header::CONTENT_LENGTH, chunk.len())
                .body(chunk.to_vec());
            let started = Instant::now();
            let mut http_status = None;
            let part_outcome = async {
                let response = request.send().await.map_err(request_error)?;
                http_status = Some(response.status());
                ensure_voice_upload_http_success(response.status(), "multipart part upload")?;
                response
                    .headers()
                    .get(header::ETAG)
                    .and_then(|value| value.to_str().ok())
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        TuneWeaveError::new(
                            ErrorCode::UpstreamError,
                            "NetEase voice upload part did not return an ETag",
                        )
                        .with_platform(Platform::Netease)
                    })
            }
            .await;
            self.log_validated_upstream_request(
                "voice_upload_part",
                "ymusic.nos-hz.163yun.com",
                "/{object_key}",
                http_status,
                started,
                &part_outcome,
            );
            etags.push(part_outcome?);
        }

        let completion_xml = voice_upload_completion_xml(&etags);
        let mut completion_url = Url::parse(&object_url).map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to construct the NetEase voice upload completion URL",
            )
            .with_platform(Platform::Netease)
        })?;
        completion_url
            .query_pairs_mut()
            .append_pair("uploadId", &upload_id);
        let completion_request = self
            .http
            .post(completion_url)
            .timeout(Duration::from_secs(300))
            .header("x-nos-token", token)
            .header(header::CONTENT_TYPE, "text/plain;charset=UTF-8")
            .header("X-Nos-Meta-Content-Type", content_type)
            .body(completion_xml);
        let started = Instant::now();
        let mut http_status = None;
        let completion_outcome = async {
            let response = completion_request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            ensure_voice_upload_http_success(response.status(), "multipart completion")?;
            response.text().await.map_err(request_error)
        }
        .await;
        self.log_validated_upstream_request(
            "voice_upload_complete",
            "ymusic.nos-hz.163yun.com",
            "/{object_key}",
            http_status,
            started,
            &completion_outcome,
        );
        let completion_body = completion_outcome?;
        Ok(json!({
            "part_count": etags.len(),
            "part_bytes": VOICE_UPLOAD_PART_BYTES,
            "completion_body": completion_body
        }))
    }

    pub async fn update_account_avatar(&self, image_id: Value) -> Result<NeteaseResponse> {
        self.request_eapi("/api/user/avatar/upload/v1", json!({ "imgid": image_id }))
            .await
    }

    pub async fn cloud_upload_servers(&self, bucket: &str) -> Result<NeteaseResponse> {
        let discovery_url = CLOUD_UPLOAD_LBS_URL;
        #[cfg(test)]
        let discovery_url = self
            .cloud_servers_test_url
            .as_deref()
            .unwrap_or(discovery_url);
        let mut url = Url::parse(discovery_url).map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::InternalError,
                "failed to construct the NetEase cloud upload discovery URL",
            )
            .with_platform(Platform::Netease)
        })?;
        url.query_pairs_mut()
            .append_pair("version", "1.0")
            .append_pair("bucketname", bucket);
        let request = self.http.get(url);
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response(response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "cloud_upload_discovery",
            "wanproxy.127.net",
            "/lbs",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn upload_cloud_audio(
        &self,
        upload_url: &str,
        token: &str,
        md5: &str,
        content_type: &str,
        data: &[u8],
    ) -> Result<NeteaseResponse> {
        let upload_url = validate_cloud_upload_url(upload_url)?;
        let token = token.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::new(
                ErrorCode::UpstreamError,
                "NetEase returned an invalid cloud upload token",
            )
            .with_platform(Platform::Netease)
        })?;
        let md5 = md5.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::invalid_request("cloud audio MD5 is not a valid HTTP header")
                .with_platform(Platform::Netease)
        })?;
        let content_type = content_type.parse::<header::HeaderValue>().map_err(|_| {
            TuneWeaveError::invalid_request("cloud audio content type is not a valid HTTP header")
                .with_platform(Platform::Netease)
        })?;
        let request = self
            .http
            .post(upload_url)
            .timeout(Duration::from_secs(300))
            .header("x-nos-token", token)
            .header("Content-MD5", md5)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::CONTENT_LENGTH, data.len())
            .body(data.to_vec());
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response(response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "cloud_audio_upload",
            "127.net",
            "/{bucket}/{object_key}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn request_linuxapi(&self, path: &str, payload: Value) -> Result<NeteaseResponse> {
        validate_api_path(path, "LinuxAPI")?;
        let mut payload = payload_object(payload)?;
        payload
            .entry("e_r".to_owned())
            .or_insert(Value::Bool(false));
        let wrapper = LinuxApiPayload {
            method: "POST",
            url: format!("{}{}", self.web_base_url, path),
            params: &payload,
        };
        let plaintext = serde_json::to_string(&wrapper).map_err(json_error)?;
        let request = self.apply_network_identity(
            self.http
                .post(format!("{}/api/linux/forward", self.web_base_url))
                .header(header::USER_AGENT, LINUXAPI_USER_AGENT)
                .header(
                    header::COOKIE,
                    weapi_cookie_header(
                        Some(&self.cookie_with_identity()?),
                        &self.device_id,
                        &self.web_client_id,
                        path,
                    ),
                )
                .form(&[("eparams", encrypt_linuxapi(&plaintext))]),
        );
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            parse_response(response).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "linuxapi_request",
            self.web_upstream_host,
            "/api/linux/forward",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn anti_cheat_token(
        &self,
        version: AntiCheatTokenVersion,
        refresh: bool,
    ) -> Result<(String, bool)> {
        if version == AntiCheatTokenVersion::V2 {
            let endpoint = Url::parse(&self.anti_cheat_v2_url)
                .ok()
                .filter(|url| {
                    url.scheme() == "http"
                        && matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
                        && url.username().is_empty()
                        && url.password().is_none()
                        && url.query().is_none()
                        && url.fragment().is_none()
                })
                .ok_or_else(|| {
                    TuneWeaveError::new(
                        ErrorCode::PlatformUnavailable,
                        "NetEase V2 requires a configured loopback Watchman SDK adapter",
                    )
                    .with_platform(Platform::Netease)
                })?;
            // This client has no platform cookies, proxy, or redirect behavior.
            let http = Client::builder()
                .no_proxy()
                .redirect(Policy::none())
                .timeout(Duration::from_secs(45))
                .build()
                .map_err(|_| anti_cheat_state_error())?;
            let mut response = http.post(endpoint).send().await.map_err(request_error)?;
            if !response.status().is_success() {
                return Err(anti_cheat_registration_error());
            }
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(request_error)? {
                if bytes.len().saturating_add(chunk.len()) > 16_384 {
                    return Err(anti_cheat_registration_error());
                }
                bytes.extend_from_slice(&chunk);
            }
            let body = std::str::from_utf8(&bytes).map_err(|_| anti_cheat_registration_error())?;
            return Ok((parse_anti_cheat_token_v2(body)?, true));
        }
        let url = &self.anti_cheat_v3_url;
        let cache = &self.anti_cheat_v3_token;
        if !refresh
            && let Some((token, acquired)) =
                cache.read().map_err(|_| anti_cheat_state_error())?.clone()
            && acquired.elapsed() < Duration::from_secs(120)
        {
            return Ok((token, false));
        }

        let (operation, upstream_host, endpoint) = anti_cheat_upstream_summary(version, url);
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = self.http.get(url).send().await.map_err(request_error)?;
            let status = response.status();
            http_status = Some(status);
            let body = response.text().await.map_err(request_error)?;
            if !status.is_success() {
                return Err(TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase anti-cheat token registration failed",
                )
                .with_platform(Platform::Netease)
                .retryable(status.is_server_error())
                .with_details(json!({ "http_status": status.as_u16() })));
            }
            let token = match version {
                AntiCheatTokenVersion::V2 => parse_anti_cheat_token_v2(&body)?,
                AntiCheatTokenVersion::V3 => parse_anti_cheat_token_v3(&body)?,
            };
            token.parse::<header::HeaderValue>().map_err(|_| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase anti-cheat service returned a token that is not safe for an HTTP header",
                )
                .with_platform(Platform::Netease)
            })?;
            *cache.write().map_err(|_| anti_cheat_state_error())? = Some((token.clone(), Instant::now()));
            Ok((token, true))
        }
        .await;
        self.log_validated_upstream_request(
            operation,
            upstream_host,
            endpoint,
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn request_xeapi(&self, path: &str, payload: Value) -> Result<NeteaseResponse> {
        self.request_xeapi_inner(path, payload, None).await
    }

    pub async fn register_anonymous(&self) -> Result<NeteaseAnonymousRegistration> {
        let device_id = generate_anonymous_device_id();
        let client = self.without_cookie().with_device_id(device_id.clone());
        let response = client
            .request_xeapi(
                "/api/register/anonimous",
                json!({ "username": anonymous_username(&device_id) }),
            )
            .await?;
        ensure_response_code(&response.body, 200, "anonymous registration")?;
        let session_cookie = merge_cookie_headers(None, &response.cookies)
            .filter(|cookie| has_anonymous_cookie(Some(cookie)))
            .ok_or_else(|| {
                TuneWeaveError::new(
                    ErrorCode::UpstreamError,
                    "NetEase anonymous registration did not return MUSIC_A",
                )
                .with_platform(Platform::Netease)
            })?;
        Ok(NeteaseAnonymousRegistration {
            device_id,
            body: response.body,
            session_cookie,
        })
    }

    pub async fn request_xeapi_with_check_token(
        &self,
        path: &str,
        payload: Value,
    ) -> Result<NeteaseResponse> {
        let (token, _) = self
            .anti_cheat_token(AntiCheatTokenVersion::V3, false)
            .await?;
        self.request_xeapi_inner(path, payload, Some(&token)).await
    }

    async fn request_xeapi_inner(
        &self,
        path: &str,
        payload: Value,
        anti_cheat_token: Option<&str>,
    ) -> Result<NeteaseResponse> {
        validate_api_path(path, "XEAPI")?;
        let payload = payload_object(payload)?;
        let public_key = self.xeapi_public_key().await?;
        let session = {
            let state = self.xeapi_state.read().map_err(|_| xeapi_state_error())?;
            (!state.session_key.is_empty())
                .then(|| (state.session_id.clone(), state.session_key.clone()))
        };
        let plaintext = build_xeapi_plaintext(path, &payload);
        let encrypted = encrypt_xeapi(
            &plaintext,
            &public_key.public_key,
            &public_key.version,
            &public_key.server_key,
            session
                .as_ref()
                .map(|(id, key)| (id.as_str(), key.as_str())),
        )
        .map_err(|error| xeapi_crypto_error("encrypt request", error))?;
        let build_version = unix_time_seconds().to_string();
        let cookie = CookieValues::parse(self.cookie.as_deref());
        let xeapi_cookie = self.xeapi_cookie(&build_version)?;
        let mut request = self.apply_network_identity(
            self.http
                .post(format!(
                    "{}/xeapi/{}",
                    self.xeapi_base_url,
                    path.trim_start_matches("/api/")
                ))
                .header(header::USER_AGENT, XEAPI_USER_AGENT)
                .header("x-client-enc-state", "ENCRYPTED")
                .header("x-aeapi", "true")
                .header("x-os", "android")
                .header("x-osver", "16")
                .header(
                    "x-appver",
                    if self.vivid_profile {
                        "9.5.61"
                    } else {
                        "9.1.65"
                    },
                )
                .header("x-buildver", &build_version),
        );
        for (name, key) in [("x-deviceid", "deviceId"), ("x-sdeviceid", "sDeviceId")] {
            if let Some(id) = cookie_value(Some(&xeapi_cookie), key) {
                request = request.header(name, id);
            }
        }
        request = request.header(header::COOKIE, xeapi_cookie);
        if let Some(music_u) = cookie.music_u {
            request = request.header("x-music-u", music_u);
        }
        if let Some(token) = anti_cheat_token {
            request = request.header("X-antiCheatToken", token);
        }
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request
                .form(&[("C", encrypted.c), ("S", encrypted.s), ("R", encrypted.r)])
                .send()
                .await
                .map_err(request_error)?;
            http_status = Some(response.status());
            let next_session = response
                .headers()
                .get("x-encr-ssid")
                .and_then(|value| value.to_str().ok())
                .zip(
                    response
                        .headers()
                        .get("x-encr-sskey")
                        .and_then(|value| value.to_str().ok()),
                )
                .map(|(id, key)| (id.to_owned(), key.to_owned()));
            if let Some((session_id, session_key)) = next_session
                && session_key.len() == 16
            {
                let mut state = self.xeapi_state.write().map_err(|_| xeapi_state_error())?;
                state.session_id = session_id;
                state.session_key = session_key;
            }
            parse_response_with_encryption(response, true).await
        }
        .await;
        self.log_uninspected_upstream_request(
            "xeapi_request",
            self.xeapi_upstream_host,
            "/xeapi/{path}",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    async fn xeapi_public_key(&self) -> Result<XeapiPublicKey> {
        if let Some(key) = self
            .xeapi_state
            .read()
            .map_err(|_| xeapi_state_error())?
            .public_key
            .clone()
        {
            return Ok(key);
        }

        let registered = self.register_xeapi_public_key().await?;
        let mut state = self.xeapi_state.write().map_err(|_| xeapi_state_error())?;
        Ok(state.public_key.get_or_insert(registered).clone())
    }

    async fn register_xeapi_public_key(&self) -> Result<XeapiPublicKey> {
        let nonce = (0..16)
            .map(|_| char::from(b'0' + rand::random_range(0_u8..10)))
            .collect::<String>();
        let timestamp = unix_time_millis().to_string();
        let signature = xeapi_sign(&timestamp, &nonce);
        let form = [
            ("appVersion", "9.1.65".to_owned()),
            ("currentKeyVersion", String::new()),
            ("deviceId", self.device_id.clone()),
            ("nonce", nonce.clone()),
            ("os", "android".to_owned()),
            ("requestType", "active".to_owned()),
            ("signature", signature),
            ("t1", String::new()),
            ("t2", String::new()),
            ("timestamp", timestamp),
            ("uid", String::new()),
        ];
        let request = self.apply_network_identity(
            self.http
                .post(format!("{}/api/bsr/sk/get", self.base_url))
                .header(header::USER_AGENT, XEAPI_USER_AGENT)
                .header(header::COOKIE, format!("deviceId={}", self.device_id))
                .form(&form),
        );
        let started = Instant::now();
        let mut http_status = None;
        let outcome = async {
            let response = request.send().await.map_err(request_error)?;
            http_status = Some(response.status());
            let response = parse_response(response).await?;
            parse_xeapi_public_key_registration(response, &nonce)
        }
        .await;
        self.log_validated_upstream_request(
            "xeapi_public_key",
            self.base_upstream_host,
            "/api/bsr/sk/get",
            http_status,
            started,
            &outcome,
        );
        outcome
    }

    pub async fn create_qr_login(&self) -> Result<NeteaseQrLogin> {
        let response = self
            .request_eapi("/api/login/qrcode/unikey", json!({ "type": 3 }))
            .await?;
        ensure_response_code(&response.body, 200, "create QR login")?;
        let key = qr_login_key(&response.body).ok_or_else(|| {
            TuneWeaveError::new(
                ErrorCode::UpstreamError,
                "NetEase QR login response did not contain a key",
            )
            .with_platform(Platform::Netease)
        })?;
        let url = format!("https://music.163.com/login?codekey={key}");
        Ok(NeteaseQrLogin { key, url })
    }

    pub async fn check_qr_login(&self, key: &str) -> Result<NeteaseQrCheck> {
        let key = key.trim();
        if key.is_empty() {
            return Err(
                TuneWeaveError::invalid_request("NetEase QR login key cannot be empty")
                    .with_platform(Platform::Netease),
            );
        }
        let response = self
            .request_eapi(
                "/api/login/qrcode/client/login",
                json!({ "key": key, "type": 3 }),
            )
            .await?;
        let code = response_code(&response.body).ok_or_else(|| {
            TuneWeaveError::new(
                ErrorCode::UpstreamError,
                "NetEase QR login check did not contain a status code",
            )
            .with_platform(Platform::Netease)
        })?;
        let state = qr_state(code);
        let session_cookie = (state == NeteaseQrState::Confirmed)
            .then(|| merge_cookie_headers(None, &response.cookies))
            .flatten();
        let message = response
            .body
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(NeteaseQrCheck {
            code,
            state,
            message,
            session_cookie,
        })
    }

    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        has_authenticated_cookie(self.cookie.as_deref())
    }

    fn apply_network_identity(&self, request: RequestBuilder) -> RequestBuilder {
        let Some(ip) = self.real_ip else {
            return request;
        };
        let ip = ip.to_string();
        request
            .header("X-Real-IP", &ip)
            .header("X-Forwarded-For", ip)
    }

    #[cfg(test)]
    pub(crate) fn with_cloud_servers_test_url(mut self, url: String) -> Self {
        self.cloud_servers_test_url = Some(url);
        self
    }

    pub(crate) fn same_upload_session(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.session_marker, &other.session_marker) && self.cookie == other.cookie
    }

    pub(crate) fn configured_cookie(&self) -> Option<&str> {
        self.cookie.as_deref()
    }

    pub(crate) fn for_vivid(&self, enabled: bool) -> Self {
        let mut client = self.clone();
        client.vivid_profile = enabled;
        client
    }

    fn xeapi_cookie(&self, build_version: &str) -> Result<String> {
        let cookie = self.cookie_with_identity()?;
        let cookie = if self.vivid_profile {
            let mut pairs = BTreeMap::new();
            for pair in cookie.split(';') {
                insert_cookie_pair(&mut pairs, pair);
            }
            pairs.insert("os".to_owned(), "android".to_owned());
            pairs.insert("appver".to_owned(), "9.5.61".to_owned());
            pairs
                .into_iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join("; ")
        } else {
            cookie
        };
        Ok(xeapi_cookie_header(
            Some(&cookie),
            &self.device_id,
            build_version,
        ))
    }

    fn cookie_with_identity(&self) -> Result<String> {
        let mut cookie = self.cookie.clone().unwrap_or_default();
        let identity = self
            .identities
            .current(&self.identity_scope, self.cookie.as_deref())?;
        if cookie_value(Some(&cookie), "NMTID").is_none()
            && let Some(value) = identity
        {
            if !cookie.is_empty() {
                cookie.push_str("; ");
            }
            cookie.push_str("NMTID=");
            cookie.push_str(&value);
        }
        Ok(cookie)
    }

    pub(crate) fn with_cookie(&self, cookie: String) -> Self {
        let mut client = self.clone();
        if self.cookie.as_deref() != Some(cookie.as_str()) {
            client.xeapi_state = Arc::new(RwLock::new(XeapiState::default()));
        }
        if cookie_value(Some(&cookie), "MUSIC_U") != cookie_value(self.cookie.as_deref(), "MUSIC_U")
            || cookie_value(Some(&cookie), "MUSIC_A")
                != cookie_value(self.cookie.as_deref(), "MUSIC_A")
        {
            client.anti_cheat_v3_token = Arc::new(RwLock::new(None));
        }
        if cookie_value(Some(&cookie), "MUSIC_U") != cookie_value(self.cookie.as_deref(), "MUSIC_U")
        {
            client.identity_scope = format!(
                "cookie:{}",
                hex::encode(Md5::digest(
                    cookie_value(Some(&cookie), "MUSIC_U")
                        .unwrap_or_default()
                        .as_bytes()
                ))
            );
        }
        client.session_marker = Arc::new(());
        client.cookie = Some(cookie);
        client
    }

    pub(crate) fn with_account_scope(mut self, account: &str) -> Self {
        let scope = format!("account:{account}");
        if self.identity_scope != scope {
            self.xeapi_state = Arc::new(RwLock::new(XeapiState::default()));
        }
        self.identity_scope = scope;
        self.anti_cheat_v3_token = Arc::new(RwLock::new(None));
        self
    }

    pub(crate) fn remove_account_identity(&self, account: &str) -> Result<()> {
        self.identities.remove(&format!("account:{account}"))
    }

    pub(crate) fn with_device_id(&self, device_id: String) -> Self {
        let mut client = self.clone();
        if self.device_id != device_id {
            client.xeapi_state = Arc::new(RwLock::new(XeapiState::default()));
        }
        client.device_id = device_id;
        client
    }

    pub(crate) fn device_id(&self) -> &str {
        &self.device_id
    }

    pub(crate) fn without_cookie(&self) -> Self {
        let mut client = self.clone();
        if self.cookie.is_some() {
            client.xeapi_state = Arc::new(RwLock::new(XeapiState::default()));
        }
        client.cookie = None;
        client.identities = Arc::new(Identities::ephemeral());
        client.anti_cheat_v3_token = Arc::new(RwLock::new(None));
        client.identity_scope = "anonymous".to_owned();
        client
    }

    #[allow(clippy::too_many_arguments)]
    fn log_uninspected_upstream_request<T>(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        outcome: &Result<T>,
    ) {
        self.log_upstream_request(
            operation,
            upstream_host,
            endpoint,
            http_status,
            started,
            UpstreamBusinessClass::NotInspected,
            outcome,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn log_validated_upstream_request<T>(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        outcome: &Result<T>,
    ) {
        self.log_upstream_request(
            operation,
            upstream_host,
            endpoint,
            http_status,
            started,
            UpstreamBusinessClass::Success,
            outcome,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn log_upstream_request<T>(
        &self,
        operation: &'static str,
        upstream_host: &'static str,
        endpoint: &'static str,
        http_status: Option<StatusCode>,
        started: Instant,
        success_class: UpstreamBusinessClass,
        outcome: &Result<T>,
    ) {
        let (business_class, upstream_outcome) = match outcome {
            Ok(_) => (success_class, UpstreamOutcome::Success),
            Err(error) => netease_upstream_classification(error),
        };
        UpstreamRequestSummary {
            provider: Platform::Netease,
            operation,
            upstream_host,
            endpoint,
            http_status: http_status.map(|status| status.as_u16()),
            business_class,
            duration: started.elapsed(),
            batch_size: None,
            retry_count: 0,
            proxy: self.proxy_configured,
            fallback: false,
            outcome: upstream_outcome,
        }
        .emit();
    }
}

async fn parse_response(response: reqwest::Response) -> Result<NeteaseResponse> {
    parse_response_with_encryption(response, false).await
}

async fn parse_response_with_encryption(
    response: reqwest::Response,
    encrypted: bool,
) -> Result<NeteaseResponse> {
    let status = response.status();
    let cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    let mut bytes = response.bytes().await.map_err(request_error)?.to_vec();
    if !status.is_success() {
        let mut error = TuneWeaveError::new(
            ErrorCode::UpstreamError,
            format!("NetEase returned HTTP {status}"),
        )
        .with_platform(Platform::Netease)
        .retryable(status.is_server_error())
        .with_details(
            json!({ "status": status.as_u16(), "upstream_http_status": status.as_u16() }),
        );
        // An HTTP failure may still have a small JSON business envelope. Never
        // copy the body, HTML, or an encrypted buffer into diagnostics.
        if bytes.len() <= 64 * 1024
            && let Ok(body) = serde_json::from_slice::<Value>(&bytes)
        {
            if let Some(code) = response_code(&body) {
                error.details["upstream_code"] = json!(code);
            }
            error = with_response_message(error, &body);
        }
        return Err(error);
    }

    if encrypted {
        bytes = decrypt_eapi_response(&bytes).map_err(|error| {
            TuneWeaveError::new(
                ErrorCode::UpstreamError,
                format!("failed to decrypt NetEase response: {error}"),
            )
            .with_platform(Platform::Netease)
        })?;
    }
    let body = serde_json::from_slice(&bytes).map_err(|error| {
        TuneWeaveError::new(ErrorCode::UpstreamError, "NetEase returned invalid JSON")
            .with_platform(Platform::Netease)
            .with_json_source(&error)
            .with_details(json!({ "response_bytes": bytes.len() }))
    })?;
    Ok(NeteaseResponse {
        status,
        body,
        cookies,
    })
}

fn parse_xeapi_public_key_registration(
    response: NeteaseResponse,
    nonce: &str,
) -> Result<XeapiPublicKey> {
    let code = response_code(&response.body);
    if code != Some(200) {
        let mut error = TuneWeaveError::new(
            ErrorCode::UpstreamError,
            "NetEase XEAPI public key registration failed",
        )
        .with_platform(Platform::Netease)
        .with_details(json!({ "code": code }));
        if let Some(code) = code {
            error.details["upstream_code"] = json!(code);
        }
        return Err(with_response_message(error, &response.body));
    }
    let data = response
        .body
        .get("data")
        .ok_or_else(|| xeapi_registration_error("response did not contain data", &response.body))?;
    let response_timestamp = scalar_string(data.get("timestamp")).ok_or_else(|| {
        xeapi_registration_error("response did not contain a timestamp", &response.body)
    })?;
    let response_signature = data
        .get("signature")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            xeapi_registration_error("response did not contain a signature", &response.body)
        })?;
    if xeapi_sign(&response_timestamp, nonce) != response_signature {
        return Err(xeapi_registration_error(
            "response signature did not match",
            &response.body,
        ));
    }
    let encrypted = data
        .get("encryptedData")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            xeapi_registration_error(
                "response did not contain encrypted key data",
                &response.body,
            )
        })?;
    let plaintext = decrypt_xeapi_public_key(encrypted)
        .map_err(|error| xeapi_crypto_error("decrypt public key", error))?;
    let wire: XeapiPublicKeyWire = serde_json::from_str(&plaintext).map_err(|error| {
        TuneWeaveError::new(
            ErrorCode::UpstreamError,
            format!("NetEase XEAPI public key is invalid: {error}"),
        )
        .with_platform(Platform::Netease)
    })?;
    if wire.sk.is_empty() {
        return Err(xeapi_registration_error(
            "decrypted public key did not contain sk",
            &response.body,
        ));
    }
    let public_key: [u8; 32] = BASE64
        .decode(wire.public_key)
        .map_err(|_| xeapi_registration_error("public key is not valid base64", &response.body))?
        .try_into()
        .map_err(|_| {
            xeapi_registration_error("public key must contain 32 bytes", &response.body)
        })?;
    Ok(XeapiPublicKey {
        public_key,
        version: wire.version,
        server_key: wire.sk,
    })
}

pub(crate) fn response_code(body: &Value) -> Option<i64> {
    [body.get("code"), body.pointer("/data/code")]
        .into_iter()
        .flatten()
        .find_map(|value| {
            value
                .as_i64()
                .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
        })
}

fn qr_login_key(body: &Value) -> Option<String> {
    [body.get("unikey"), body.pointer("/data/unikey")]
        .into_iter()
        .flatten()
        .find_map(|value| {
            value
                .as_str()
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
        })
}

pub(crate) fn with_response_message(error: TuneWeaveError, body: &Value) -> TuneWeaveError {
    match ["message", "msg"].into_iter().find_map(|name| {
        body.get(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
    }) {
        Some(message) => error.with_upstream_message(message),
        None => error,
    }
}

pub(crate) fn ensure_response_code(body: &Value, expected: i64, operation: &str) -> Result<()> {
    let code = response_code(body).ok_or_else(|| {
        TuneWeaveError::new(
            ErrorCode::UpstreamError,
            format!("NetEase {operation} response did not contain a status code"),
        )
        .with_platform(Platform::Netease)
    })?;
    if code == expected {
        return Ok(());
    }
    Err(with_response_message(
        TuneWeaveError::new(
            ErrorCode::UpstreamError,
            format!("NetEase {operation} failed with code {code}"),
        )
        .with_platform(Platform::Netease)
        .with_details(json!({ "code": code, "upstream_code": code })),
        body,
    ))
}

fn qr_state(code: i64) -> NeteaseQrState {
    match code {
        800 => NeteaseQrState::Expired,
        801 => NeteaseQrState::Waiting,
        802 => NeteaseQrState::Scanned,
        803 => NeteaseQrState::Confirmed,
        _ => NeteaseQrState::Failed,
    }
}

pub(crate) fn merge_cookie_headers(base: Option<&str>, set_cookie: &[String]) -> Option<String> {
    let mut cookies = BTreeMap::new();
    for part in base.unwrap_or_default().split(';') {
        insert_cookie_pair(&mut cookies, part);
    }
    for header in set_cookie {
        if let Some(pair) = header.split(';').next() {
            insert_cookie_pair(&mut cookies, pair);
        }
    }
    (!cookies.is_empty()).then(|| {
        cookies
            .into_iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ")
    })
}

pub(crate) fn has_authenticated_cookie(cookie: Option<&str>) -> bool {
    CookieValues::parse(cookie)
        .music_u
        .is_some_and(|music_u| !music_u.is_empty())
}

pub(crate) fn has_anonymous_cookie(cookie: Option<&str>) -> bool {
    CookieValues::parse(cookie)
        .music_a
        .is_some_and(|music_a| !music_a.is_empty())
}

fn insert_cookie_pair(cookies: &mut BTreeMap<String, String>, pair: &str) {
    let Some((name, value)) = pair.trim().split_once('=') else {
        return;
    };
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let value = value.trim();
    if value.is_empty() {
        cookies.remove(name);
    } else {
        cookies.insert(name.to_owned(), value.to_owned());
    }
}

struct CookieValues<'a> {
    csrf: Option<&'a str>,
    music_u: Option<&'a str>,
    music_a: Option<&'a str>,
}

impl<'a> CookieValues<'a> {
    fn parse(cookie: Option<&'a str>) -> Self {
        let mut values = Self {
            csrf: None,
            music_u: None,
            music_a: None,
        };
        for part in cookie.unwrap_or_default().split(';') {
            let Some((name, value)) = part.trim().split_once('=') else {
                continue;
            };
            match name {
                "__csrf" => values.csrf = Some(value),
                "MUSIC_U" => values.music_u = Some(value),
                "MUSIC_A" => values.music_a = Some(value),
                _ => {}
            }
        }
        values
    }
}

fn payload_object(payload: Value) -> Result<Map<String, Value>> {
    payload.as_object().cloned().ok_or_else(|| {
        TuneWeaveError::invalid_request("NetEase API payload must be a JSON object")
            .with_platform(Platform::Netease)
    })
}

fn validate_api_path(path: &str, protocol: &str) -> Result<()> {
    if path.starts_with("/api/") {
        return Ok(());
    }
    Err(
        TuneWeaveError::invalid_request(format!("NetEase {protocol} paths must start with /api/"))
            .with_platform(Platform::Netease),
    )
}

fn validate_cloud_upload_url(upload_url: &str) -> Result<Url> {
    let url = Url::parse(upload_url).map_err(|_| {
        TuneWeaveError::new(
            ErrorCode::UpstreamError,
            "NetEase returned an invalid cloud upload URL",
        )
        .with_platform(Platform::Netease)
    })?;
    let host = url.host_str().unwrap_or_default();
    let query_pairs = url.query_pairs().collect::<Vec<_>>();
    let query = query_pairs.iter().cloned().collect::<BTreeMap<_, _>>();
    let valid_query = query_pairs.len() == 3
        && query.len() == 3
        && query.get("offset").is_some_and(|value| value == "0")
        && query.get("complete").is_some_and(|value| value == "true")
        && query.get("version").is_some_and(|value| value == "1.0");
    if !matches!(url.scheme(), "http" | "https")
        || !host.ends_with(".127.net")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
        || !valid_query
    {
        return Err(TuneWeaveError::new(
            ErrorCode::UpstreamError,
            "NetEase cloud upload URL is outside the allowed NOS destination",
        )
        .with_platform(Platform::Netease));
    }
    Ok(url)
}

fn voice_upload_object_url(object_key: &str) -> Result<String> {
    let object_key = object_key.trim();
    if object_key.is_empty() || object_key.chars().any(char::is_control) {
        return Err(TuneWeaveError::new(
            ErrorCode::UpstreamError,
            "NetEase returned an invalid voice upload object key",
        )
        .with_platform(Platform::Netease));
    }
    Ok(format!(
        "{VOICE_UPLOAD_BASE_URL}/{}",
        utf8_percent_encode(object_key, NON_ALPHANUMERIC)
    ))
}

fn xml_element_text(document: &str, name: &str) -> Option<String> {
    let start_tag = format!("<{name}>");
    let end_tag = format!("</{name}>");
    let start = document.find(&start_tag)? + start_tag.len();
    let end = document[start..].find(&end_tag)? + start;
    let value = document[start..end].trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn voice_upload_completion_xml(etags: &[String]) -> String {
    let mut document = String::from("<CompleteMultipartUpload>");
    for (index, etag) in etags.iter().enumerate() {
        document.push_str("<Part><PartNumber>");
        document.push_str(&(index + 1).to_string());
        document.push_str("</PartNumber><ETag>");
        for character in etag.chars() {
            match character {
                '&' => document.push_str("&amp;"),
                '<' => document.push_str("&lt;"),
                '>' => document.push_str("&gt;"),
                _ => document.push(character),
            }
        }
        document.push_str("</ETag></Part>");
    }
    document.push_str("</CompleteMultipartUpload>");
    document
}

fn ensure_voice_upload_http_success(status: StatusCode, operation: &str) -> Result<()> {
    if status.is_success() {
        return Ok(());
    }
    Err(TuneWeaveError::new(
        ErrorCode::UpstreamError,
        format!("NetEase voice upload {operation} returned HTTP {status}"),
    )
    .with_platform(Platform::Netease)
    .with_details(json!({"upstream_http_status":status.as_u16()})))
}

fn validate_voice_lyric_url(lyric_url: &str) -> Result<Url> {
    let url = Url::parse(lyric_url).map_err(|_| voice_lyric_url_error())?;
    let host = url.host_str().unwrap_or_default();
    let valid_host = ["music.126.net", "music.163.com"]
        .into_iter()
        .any(|domain| host == domain || host.ends_with(&format!(".{domain}")));
    if !matches!(url.scheme(), "http" | "https")
        || !valid_host
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
    {
        return Err(voice_lyric_url_error());
    }
    Ok(url)
}

fn voice_lyric_upstream_host(url: &Url) -> &'static str {
    let host = url.host_str().unwrap_or_default();
    if host == "music.126.net" || host.ends_with(".music.126.net") {
        "music.126.net"
    } else {
        "music.163.com"
    }
}

fn voice_lyric_url_error() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::UpstreamError,
        "NetEase voice lyric URL is outside the allowed asset destinations",
    )
    .with_platform(Platform::Netease)
}

fn voice_lyric_document_too_large() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::UpstreamError,
        "NetEase voice lyric asset exceeds the 16 MiB limit",
    )
    .with_platform(Platform::Netease)
}

fn encrypted_response_requested(payload: &Map<String, Value>) -> bool {
    match payload.get("e_r") {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(value)) => value.as_i64().is_some_and(|value| value != 0),
        Some(Value::String(value)) => value.eq_ignore_ascii_case("true") || value == "1",
        _ => false,
    }
}

fn scalar_string(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn parse_anti_cheat_token_v2(body: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct SdkToken {
        code: u16,
        registered: bool,
        token: String,
    }
    let response: SdkToken = serde_json::from_str(body).map_err(|json_cause| {
        let mapped = anti_cheat_registration_error();
        mapped.with_json_source(&json_cause)
    })?;
    if response.code != 200
        || !response.registered
        || response.token.is_empty()
        || response.token.len() > 8192
        || !response
            .token
            .bytes()
            .all(|byte| (33..=126).contains(&byte))
    {
        return Err(anti_cheat_registration_error());
    }
    Ok(response.token)
}

fn parse_anti_cheat_token_v3(body: &str) -> Result<String> {
    let body = body.trim();
    if !body.starts_with("null(") || !body.ends_with(')') {
        return Err(anti_cheat_registration_error());
    }
    let start = body.find('[').ok_or_else(anti_cheat_registration_error)?;
    let end = body.rfind(']').ok_or_else(anti_cheat_registration_error)?;
    if end <= start {
        return Err(anti_cheat_registration_error());
    }
    let response = serde_json::from_str::<Value>(&body[start..=end]).map_err(|json_cause| {
        let mapped = anti_cheat_registration_error();
        mapped.with_json_source(&json_cause)
    })?;
    let values = response
        .as_array()
        .filter(|values| values.len() >= 3)
        .ok_or_else(anti_cheat_registration_error)?;
    let code = values[0]
        .as_i64()
        .or_else(|| values[0].as_str().and_then(|value| value.parse().ok()));
    let token = values[2]
        .as_str()
        .map(str::trim)
        .filter(|token| !token.is_empty());
    match (code, token) {
        (Some(200), Some(token)) => Ok(token.to_owned()),
        _ => Err(anti_cheat_registration_error()),
    }
}

fn anti_cheat_registration_error() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::UpstreamError,
        "NetEase anti-cheat token response is invalid",
    )
    .with_platform(Platform::Netease)
}

fn anti_cheat_state_error() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::InternalError,
        "NetEase anti-cheat token state lock is poisoned",
    )
    .with_platform(Platform::Netease)
}

fn xeapi_registration_error(message: &str, body: &Value) -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::UpstreamError,
        format!("NetEase XEAPI public key {message}"),
    )
    .with_platform(Platform::Netease)
    .with_details(json!({ "code": response_code(body) }))
}

fn xeapi_crypto_error(operation: &str, message: &str) -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::UpstreamError,
        format!("failed to {operation} for NetEase XEAPI: {message}"),
    )
    .with_platform(Platform::Netease)
}

fn xeapi_state_error() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::InternalError,
        "NetEase XEAPI state lock is poisoned",
    )
    .with_platform(Platform::Netease)
}

fn encode_cookie_header(header: &EapiHeader<'_>) -> String {
    let value = serde_json::to_value(header).expect("EAPI header always serializes");
    value
        .as_object()
        .expect("serialized EAPI header is an object")
        .iter()
        .filter_map(|(name, value)| value.as_str().map(|value| (name, value)))
        .map(|(name, value)| {
            format!(
                "{}={}",
                utf8_percent_encode(name, JAVASCRIPT_ENCODE_URI_COMPONENT),
                utf8_percent_encode(value, JAVASCRIPT_ENCODE_URI_COMPONENT)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn weapi_cookie_header(
    cookie: Option<&str>,
    device_id: &str,
    web_client_id: &str,
    _path: &str,
) -> String {
    let mut cookies = BTreeMap::new();
    for part in cookie.unwrap_or_default().split(';') {
        insert_cookie_pair(&mut cookies, part);
    }
    cookies.insert("__remember_me".to_owned(), "true".to_owned());
    cookies.insert("ntes_kaola_ad".to_owned(), "1".to_owned());
    let nuid = cookies
        .entry("_ntes_nuid".to_owned())
        .or_insert_with(|| hex::encode(rand::random::<[u8; 32]>()))
        .clone();
    cookies
        .entry("_ntes_nnid".to_owned())
        .or_insert_with(|| format!("{nuid},{}", unix_time_millis()));
    cookies
        .entry("WNMCID".to_owned())
        .or_insert_with(|| web_client_id.to_owned());
    cookies
        .entry("WEVNSM".to_owned())
        .or_insert_with(|| "1.0.0".to_owned());
    cookies
        .entry("appver".to_owned())
        .or_insert_with(|| "3.1.17.204416".to_owned());
    cookies
        .entry("channel".to_owned())
        .or_insert_with(|| "netease".to_owned());
    cookies
        .entry("deviceId".to_owned())
        .or_insert_with(|| device_id.to_owned());
    cookies
        .entry("os".to_owned())
        .or_insert_with(|| "pc".to_owned());
    cookies
        .entry("osver".to_owned())
        .or_insert_with(|| "Microsoft-Windows-10-Professional-build-19045-64bit".to_owned());
    cookies
        .into_iter()
        .map(|(name, value)| {
            format!(
                "{}={}",
                utf8_percent_encode(&name, JAVASCRIPT_ENCODE_URI_COMPONENT),
                utf8_percent_encode(&value, JAVASCRIPT_ENCODE_URI_COMPONENT)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn xeapi_cookie_header(cookie: Option<&str>, device_id: &str, build_version: &str) -> String {
    let mut cookies = BTreeMap::from([
        ("appver".to_owned(), "9.1.65".to_owned()),
        ("buildver".to_owned(), build_version.to_owned()),
        ("deviceId".to_owned(), device_id.to_owned()),
        ("os".to_owned(), "android".to_owned()),
        ("osver".to_owned(), "16".to_owned()),
    ]);
    for part in cookie.unwrap_or_default().split(';') {
        insert_cookie_pair(&mut cookies, part);
    }
    // Registration uses the client device. A separate secondary device ID
    // may be supplied by the account, otherwise inherit the active device.
    if let Some(primary) = cookies.get("deviceId").cloned().filter(|id| !id.is_empty()) {
        cookies.entry("sDeviceId".into()).or_insert(primary);
    } else {
        cookies.remove("deviceId");
    }
    cookies
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn request_error(error: reqwest::Error) -> TuneWeaveError {
    let code = if error.is_timeout() {
        ErrorCode::UpstreamTimeout
    } else {
        ErrorCode::UpstreamError
    };
    let message = if error.is_timeout() {
        "NetEase upstream request timed out"
    } else if error.is_connect() {
        "NetEase upstream connection failed"
    } else if error.is_body() || error.is_decode() {
        "NetEase upstream response body failed"
    } else if error.is_request() {
        "NetEase upstream request could not be sent"
    } else {
        "NetEase upstream request failed"
    };
    TuneWeaveError::new(code, message)
        .with_platform(Platform::Netease)
        .retryable(true)
        .with_source(&error.without_url())
}

fn configured_upstream_host(value: &str, official_host: &'static str) -> &'static str {
    Url::parse(value)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .filter(|host| host.eq_ignore_ascii_case(official_host))
        .map_or("configured", |_| official_host)
}

fn anti_cheat_upstream_summary(
    version: AntiCheatTokenVersion,
    value: &str,
) -> (&'static str, &'static str, &'static str) {
    let (operation, official_host, official_path) = match version {
        AntiCheatTokenVersion::V2 => (
            "anti_cheat_v2_registration",
            "ac.dun.163.com",
            "/v2/config/js",
        ),
        AntiCheatTokenVersion::V3 => ("anti_cheat_v3_registration", "ac.dun.163yun.com", "/v3/b"),
    };
    let official = Url::parse(value).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| host == official_host)
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == official_path
            && url.fragment().is_none()
    });
    if official {
        (operation, official_host, official_path)
    } else {
        (operation, "configured", "/{configured}")
    }
}

fn netease_upstream_classification(
    error: &TuneWeaveError,
) -> (UpstreamBusinessClass, UpstreamOutcome) {
    let business_class = if matches!(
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

fn configure_proxy(builder: ClientBuilder, proxy_url: Option<&str>) -> Result<ClientBuilder> {
    let Some(proxy_url) = proxy_url.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(builder);
    };
    let url = Url::parse(proxy_url).map_err(|_| proxy_configuration_error())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return Err(proxy_configuration_error());
    }
    let proxy = Proxy::all(proxy_url).map_err(|_| proxy_configuration_error())?;
    Ok(builder.proxy(proxy))
}

fn proxy_configuration_error() -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::InvalidRequest,
        "NetEase server proxy must be an HTTP(S) proxy URL without a path, query, or fragment",
    )
    .with_platform(Platform::Netease)
}

fn json_error(error: serde_json::Error) -> TuneWeaveError {
    TuneWeaveError::new(
        ErrorCode::InternalError,
        format!("failed to serialize NetEase request: {error}"),
    )
    .with_platform(Platform::Netease)
}

fn request_id() -> String {
    let sequence = REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed) % 10_000;
    format!("{}_{sequence:04}", unix_time_millis())
}

fn generate_anonymous_device_id() -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    (0..52)
        .map(|_| char::from(HEX[rand::random_range(0_usize..HEX.len())]))
        .collect()
}

fn random_chinese_ipv4() -> Ipv4Addr {
    // Compact fallback range retained from the reference implementation. Keeping the generator
    // avoids embedding its 4,000+ entry CIDR data file in TuneWeave's binary or package.
    Ipv4Addr::new(
        116,
        rand::random_range(25_u8..=94),
        rand::random_range(1_u8..=255),
        rand::random_range(1_u8..=255),
    )
}

fn anonymous_username(device_id: &str) -> String {
    const XOR_KEY: &[u8] = b"3go8&$8*3*3h0k(2)2";
    let xored = device_id
        .as_bytes()
        .iter()
        .enumerate()
        .map(|(index, byte)| byte ^ XOR_KEY[index % XOR_KEY.len()])
        .collect::<Vec<_>>();
    // Only the inner digest uses the URL-safe alphabet, with padding.
    let digest = base64::engine::general_purpose::URL_SAFE.encode(Md5::digest(&xored));
    BASE64.encode(format!("{device_id} {digest}"))
}

fn unix_time_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

fn unix_time_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_summary_uses_stable_hosts_and_failure_classes() {
        assert_eq!(
            configured_upstream_host(DEFAULT_BASE_URL, "interface.music.163.com"),
            "interface.music.163.com"
        );
        assert_eq!(
            configured_upstream_host("https://example.test/private", "interface.music.163.com"),
            "configured"
        );
        assert_eq!(
            anti_cheat_upstream_summary(AntiCheatTokenVersion::V2, DEFAULT_ANTI_CHEAT_V2_URL),
            ("anti_cheat_v2_registration", "configured", "/{configured}")
        );
        assert_eq!(
            anti_cheat_upstream_summary(AntiCheatTokenVersion::V3, DEFAULT_ANTI_CHEAT_V3_URL),
            ("anti_cheat_v3_registration", "ac.dun.163yun.com", "/v3/b")
        );
        assert_eq!(
            anti_cheat_upstream_summary(
                AntiCheatTokenVersion::V2,
                "https://ac.dun.163.com/private?credential=secret"
            ),
            ("anti_cheat_v2_registration", "configured", "/{configured}")
        );

        let denied = TuneWeaveError::new(ErrorCode::PermissionDenied, "denied")
            .with_platform(Platform::Netease);
        assert_eq!(
            netease_upstream_classification(&denied),
            (
                UpstreamBusinessClass::RejectedError,
                UpstreamOutcome::Failure {
                    code: ErrorCode::PermissionDenied,
                    retryable: false,
                },
            )
        );
        let timeout = TuneWeaveError::new(ErrorCode::UpstreamTimeout, "timeout")
            .with_platform(Platform::Netease)
            .retryable(true);
        assert_eq!(
            netease_upstream_classification(&timeout),
            (
                UpstreamBusinessClass::Unavailable,
                UpstreamOutcome::Failure {
                    code: ErrorCode::UpstreamTimeout,
                    retryable: true,
                },
            )
        );

        let registration_error = xeapi_registration_error(
            "response did not contain data",
            &json!({
                "code": 500,
                "data": {
                    "encryptedData": "private-encrypted-material",
                    "signature": "private-signature"
                }
            }),
        );
        let debug = format!("{registration_error:?}");
        assert!(!debug.contains("private-encrypted-material"));
        assert!(!debug.contains("private-signature"));
        assert_eq!(registration_error.details, json!({ "code": 500 }));
    }

    #[test]
    fn voice_lyric_assets_only_allow_netease_media_hosts() {
        for url in [
            "http://d1.music.126.net/voice/lyric.json?token=opaque",
            "https://music.163.com/voice/lyric.json",
            "https://cdn.music.163.com/voice/lyric.json",
        ] {
            assert!(validate_voice_lyric_url(url).is_ok(), "{url}");
        }
        for url in [
            "file:///private/lyric.json",
            "http://127.0.0.1/lyric.json",
            "https://music.126.net.evil.test/lyric.json",
            "https://user@d1.music.126.net/lyric.json",
            "https://d1.music.126.net:8443/lyric.json",
            "https://d1.music.126.net/lyric.json#fragment",
        ] {
            assert!(validate_voice_lyric_url(url).is_err(), "{url}");
        }
        assert_eq!(
            voice_lyric_upstream_host(
                &validate_voice_lyric_url(
                    "http://d1.music.126.net/voice/private.json?token=secret"
                )
                .expect("valid 126 asset")
            ),
            "music.126.net"
        );
        assert_eq!(
            voice_lyric_upstream_host(
                &validate_voice_lyric_url(
                    "https://cdn.music.163.com/voice/private.json?token=secret"
                )
                .expect("valid 163 asset")
            ),
            "music.163.com"
        );
    }

    #[test]
    fn extracts_only_authentication_cookie_values() {
        let values = CookieValues::parse(Some(
            "MUSIC_U=music-user; __csrf=csrf-token; ignored=value; MUSIC_A=anonymous",
        ));
        assert_eq!(values.music_u, Some("music-user"));
        assert_eq!(values.csrf, Some("csrf-token"));
        assert_eq!(values.music_a, Some("anonymous"));
    }

    #[test]
    fn distinguishes_account_and_anonymous_cookies() {
        let account = NeteaseClient::new(NeteaseConfig {
            cookie: Some("MUSIC_U=account-session".to_owned()),
            ..NeteaseConfig::default()
        })
        .expect("build account client");
        let anonymous = NeteaseClient::new(NeteaseConfig {
            cookie: Some("MUSIC_A=anonymous-session".to_owned()),
            ..NeteaseConfig::default()
        })
        .expect("build anonymous client");
        assert!(account.is_authenticated());
        assert!(!anonymous.is_authenticated());
    }

    #[test]
    fn anonymous_registration_identity_matches_the_reference_encoding() {
        let device_id = "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123";
        assert_eq!(
            anonymous_username(device_id),
            "MDEyMzQ1Njc4OUFCQ0RFRjAxMjM0NTY3ODlBQkNERUYwMTIzNDU2Nzg5QUJDREVGMDEyMyBYa2pIc2o5dnlXcTVRNDdCdXYyVWNnPT0="
        );
        let device_id = "0".repeat(52);
        assert_eq!(
            BASE64.decode(anonymous_username(&device_id)).unwrap(),
            format!("{device_id} n38B6--x1JyE8DL_mQ-Z3Q==").as_bytes()
        );
        for _ in 0..16 {
            let generated = generate_anonymous_device_id();
            assert_eq!(generated.len(), 52);
            assert!(
                generated
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
            );
        }
    }

    #[test]
    fn anonymous_registration_debug_output_redacts_the_cookie() {
        let registration = NeteaseAnonymousRegistration {
            device_id: "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123".to_owned(),
            body: json!({"code": 200}),
            session_cookie: "MUSIC_A=must-not-appear".to_owned(),
        };
        let debug = format!("{registration:?}");
        assert!(debug.contains("has_session_cookie: true"));
        assert!(!debug.contains("must-not-appear"));
    }

    #[test]
    fn maps_qr_status_codes_without_treating_waiting_as_an_error() {
        assert_eq!(qr_state(800), NeteaseQrState::Expired);
        assert_eq!(qr_state(801), NeteaseQrState::Waiting);
        assert_eq!(qr_state(802), NeteaseQrState::Scanned);
        assert_eq!(qr_state(803), NeteaseQrState::Confirmed);
        assert_eq!(qr_state(500), NeteaseQrState::Failed);
    }

    #[test]
    fn qr_login_and_response_codes_skip_empty_primary_aliases() {
        assert_eq!(
            qr_login_key(&json!({
                "unikey": " ",
                "data": {"unikey": "fallback-key"}
            }))
            .as_deref(),
            Some("fallback-key")
        );
        assert_eq!(
            response_code(&json!({"code": null, "data": {"code": "200"}})),
            Some(200)
        );
    }

    #[test]
    fn debug_output_redacts_response_and_qr_cookies() {
        let response = NeteaseResponse {
            status: StatusCode::OK,
            body: json!({ "code": 200, "cookie": "body-secret" }),
            cookies: vec!["MUSIC_U=header-secret".to_owned()],
        };
        let check = NeteaseQrCheck {
            code: 803,
            state: NeteaseQrState::Confirmed,
            message: None,
            session_cookie: Some("MUSIC_U=qr-secret".to_owned()),
        };
        let output = format!("{response:?} {check:?}");
        assert!(!output.contains("body-secret"));
        assert!(!output.contains("header-secret"));
        assert!(!output.contains("qr-secret"));
        assert!(output.contains("has_session_cookie: true"));
    }

    #[test]
    fn extracts_cookie_pairs_and_ignores_set_cookie_attributes() {
        let cookie = merge_cookie_headers(
            Some("MUSIC_A=anonymous; stale=remove-me"),
            &[
                "MUSIC_U=account-token==; Path=/; Domain=.music.163.com; HttpOnly".to_owned(),
                "__csrf=csrf-token; Max-Age=1296000".to_owned(),
                "stale=; Max-Age=0".to_owned(),
            ],
        )
        .expect("merged cookie");
        assert_eq!(
            cookie,
            "MUSIC_A=anonymous; MUSIC_U=account-token==; __csrf=csrf-token"
        );
    }

    #[test]
    fn weapi_cookie_header_keeps_session_values_and_device_defaults() {
        let cookie = weapi_cookie_header(
            Some("MUSIC_U=account=session/+_; __csrf=csrf-token; os=android"),
            "device-id",
            "client.1784194692000.01.0",
            "/api/cloud/del",
        );
        assert!(cookie.contains("MUSIC_U=account%3Dsession%2F%2B_"));
        assert!(cookie.contains("__csrf=csrf-token"));
        assert!(cookie.contains("deviceId=device-id"));
        assert!(cookie.contains("os=android"));
        assert!(cookie.contains("__remember_me=true"));
        assert!(cookie.contains("ntes_kaola_ad=1"));
        assert!(cookie.contains("WNMCID=client.1784194692000.01.0"));
        assert!(cookie.contains("WEVNSM=1.0.0"));
        assert!(cookie.contains("channel=netease"));
        assert!(cookie.contains("_ntes_nuid="));
        assert!(cookie.contains("_ntes_nnid="));
        assert!(!cookie.contains("NMTID="));
    }

    #[test]
    fn eapi_cookie_header_matches_javascript_encode_uri_component() {
        let header = EapiHeader {
            nmtid: Some("server_identity"),
            osver: "Windows 10",
            device_id: "device_id",
            os: "pc",
            appver: "3.1.17.204416",
            versioncode: "140",
            mobilename: "",
            buildver: "1784194692".to_owned(),
            resolution: "1920x1080",
            __csrf: "csrf_token",
            channel: "netease",
            request_id: "1784194692000_0001".to_owned(),
            music_u: Some("token=_-!~*'() /+"),
            music_a: None,
        };
        let cookie = encode_cookie_header(&header);

        assert!(cookie.contains("__csrf=csrf_token"));
        assert!(cookie.contains("deviceId=device_id"));
        assert!(cookie.contains("MUSIC_U=token%3D_-!~*'()%20%2F%2B"));
        assert!(!cookie.contains("%5F"));
    }

    #[test]
    fn xeapi_uses_fixed_netease_domains_and_android_cookie_defaults() {
        let config = NeteaseConfig::default();
        assert_eq!(config.base_url, "https://interface.music.163.com");
        assert_eq!(config.xeapi_base_url, "https://interface3.music.163.com");
        assert_eq!(config.web_base_url, "https://music.163.com");
        assert_eq!(config.anti_cheat_v2_url, "");
        assert_eq!(
            config.anti_cheat_url,
            "https://ac.dun.163yun.com/v3/b?pn=YD00000558929251"
        );
        assert!(config.proxy_url.is_none());
        assert!(config.real_ip.is_none());
        assert!(!config.random_cn_ip);

        let cookie = xeapi_cookie_header(
            Some("MUSIC_U=account-session; os=pc"),
            "device-id",
            "1784194692",
        );
        assert!(cookie.contains("MUSIC_U=account-session"));
        assert!(cookie.contains("deviceId=device-id"));
        assert!(cookie.contains("sDeviceId=device-id"));
        assert!(cookie.contains("buildver=1784194692"));
        assert!(cookie.contains("os=pc"));
    }

    #[test]
    fn xeapi_secondary_device_respects_account_identity_and_empty_fields() {
        for (input, expected) in [
            ("deviceId=imported", Some("imported")),
            ("deviceId=imported;sDeviceId=secondary", Some("secondary")),
            ("sDeviceId=", Some("local")),
            ("deviceId=;sDeviceId=", None),
        ] {
            let cookie = xeapi_cookie_header(Some(input), "local", "123");
            assert_eq!(cookie_value(Some(&cookie), "sDeviceId"), expected);
        }
    }

    #[test]
    fn server_controlled_network_identity_sets_both_headers_without_client_input() {
        let fixed = NeteaseClient::new(NeteaseConfig {
            real_ip: Some(Ipv4Addr::new(116, 25, 1, 2)),
            ..NeteaseConfig::default()
        })
        .expect("build fixed-IP client");
        let request = fixed
            .apply_network_identity(fixed.http.get("https://example.test/api"))
            .build()
            .expect("build fixed-IP request");
        assert_eq!(request.headers()["X-Real-IP"], "116.25.1.2");
        assert_eq!(request.headers()["X-Forwarded-For"], "116.25.1.2");

        let plain = NeteaseClient::new(NeteaseConfig::default()).expect("build plain client");
        let request = plain
            .apply_network_identity(plain.http.get("https://example.test/api"))
            .build()
            .expect("build plain request");
        assert!(!request.headers().contains_key("X-Real-IP"));
        assert!(!request.headers().contains_key("X-Forwarded-For"));
    }

    #[tokio::test]
    async fn http_failures_keep_verified_status_and_only_json_business_diagnostics() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let fixture = tokio::spawn(async move {
            for (status, body) in [
                (
                    "429 Too Many Requests",
                    r#"{"code":"45001","message":"hold on token=private-echo","data":"private-body"}"#,
                ),
                ("502 Bad Gateway", "<html>private-upstream-page</html>"),
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                let mut chunk = [0; 1024];
                while !bytes.windows(4).any(|part| part == b"\r\n\r\n") {
                    let n = socket.read(&mut chunk).await.unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&chunk[..n]);
                }
                socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            }
        });
        let client = NeteaseClient::new(NeteaseConfig {
            base_url,
            ..Default::default()
        })
        .unwrap();
        let error = client
            .request_api("/api/test/diagnostics", json!({}))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::UpstreamError);
        assert!(!error.retryable);
        assert_eq!(error.details["upstream_http_status"], 429);
        assert_eq!(error.details["upstream_code"], 45001);
        assert!(error.message.contains("hold on"));
        assert!(!format!("{error:?}").contains("private-"));

        let error = client
            .request_api("/api/test/diagnostics", json!({}))
            .await
            .unwrap_err();
        assert_eq!(error.details["upstream_http_status"], 502);
        assert!(error.retryable);
        assert!(error.details.get("upstream_message").is_none());
        assert!(!format!("{error:?}").contains("private-"));
        fixture.await.unwrap();
    }

    #[tokio::test]
    async fn fixed_network_identity_reaches_the_actual_platform_http_request() {
        use std::io::{Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind test server");
        let address = listener.local_addr().expect("test server address");
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept platform request");
            let mut request = [0_u8; 16 * 1024];
            let length = stream.read(&mut request).expect("read platform request");
            let request = String::from_utf8_lossy(&request[..length]).to_ascii_lowercase();
            assert!(request.contains("x-real-ip: 116.25.1.2\r\n"));
            assert!(request.contains("x-forwarded-for: 116.25.1.2\r\n"));
            let body = r#"{"code":200}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .expect("write platform response");
        });
        let client = NeteaseClient::new(NeteaseConfig {
            base_url: format!("http://{address}"),
            real_ip: Some(Ipv4Addr::new(116, 25, 1, 2)),
            ..NeteaseConfig::default()
        })
        .expect("build fixed-IP client");
        let response = client
            .request_api("/api/header/test", json!({"value": 1}))
            .await
            .expect("send fixed-IP platform request");
        assert_eq!(response_code(&response.body), Some(200));
        server.join().expect("join test server");
    }

    #[tokio::test]
    async fn eapi_acquires_identity_and_reuses_it_in_both_wire_headers() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for expected in [None, Some("issued_identity")] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = Vec::new();
                let (headers, body) = loop {
                    let mut chunk = [0_u8; 4096];
                    let count = stream.read(&mut chunk).unwrap();
                    assert_ne!(count, 0);
                    bytes.extend_from_slice(&chunk[..count]);
                    let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") else {
                        continue;
                    };
                    let headers = String::from_utf8(bytes[..end].to_vec()).unwrap();
                    let length: usize = headers
                        .lines()
                        .find_map(|line| {
                            let (key, value) = line.split_once(':')?;
                            key.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse().unwrap())
                        })
                        .unwrap();
                    if bytes.len() >= end + 4 + length {
                        break (headers, bytes[end + 4..end + 4 + length].to_vec());
                    }
                };
                let cookie = headers
                    .lines()
                    .find_map(|line| {
                        let (key, value) = line.split_once(':')?;
                        key.eq_ignore_ascii_case("cookie").then_some(value.trim())
                    })
                    .unwrap();
                let params = url::form_urlencoded::parse(&body)
                    .find(|(key, _)| key == "params")
                    .unwrap()
                    .1
                    .into_owned();
                let plaintext = decrypt_eapi_response(&hex::decode(params).unwrap()).unwrap();
                let plaintext = String::from_utf8(plaintext).unwrap();
                let payload: Value =
                    serde_json::from_str(plaintext.split("-36cd479b6b5-").nth(1).unwrap()).unwrap();
                assert_eq!(cookie_value(Some(cookie), "NMTID"), expected);
                assert_eq!(payload["header"]["NMTID"].as_str(), expected);
                let body = r#"{"code":200}"#;
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nSet-Cookie: NMTID=issued_identity; Path=/; HttpOnly\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let client = NeteaseClient::new(NeteaseConfig {
            base_url: format!("http://{address}"),
            ..NeteaseConfig::default()
        })
        .unwrap();
        for _ in 0..2 {
            client
                .request_eapi("/api/identity/test", json!({}))
                .await
                .unwrap();
        }
        assert!(
            client
                .cookie_with_identity()
                .unwrap()
                .contains("NMTID=issued_identity")
        );
        assert!(
            !client
                .without_cookie()
                .cookie_with_identity()
                .unwrap()
                .contains("NMTID=")
        );
        server.join().unwrap();
    }

    #[test]
    fn random_chinese_network_identity_is_selected_once_per_client() {
        let client = NeteaseClient::new(NeteaseConfig {
            random_cn_ip: true,
            ..NeteaseConfig::default()
        })
        .expect("build random-IP client");
        let mut selected = None;
        for _ in 0..256 {
            let request = client
                .apply_network_identity(client.http.get("https://example.test/api"))
                .build()
                .expect("build random-IP request");
            let real = request.headers()["X-Real-IP"]
                .to_str()
                .expect("ASCII IP header")
                .parse::<Ipv4Addr>()
                .expect("IPv4 header");
            let forwarded = request.headers()["X-Forwarded-For"]
                .to_str()
                .expect("ASCII forwarded header");
            assert_eq!(forwarded, real.to_string());
            let octets = real.octets();
            assert_eq!(octets[0], 116);
            assert!((25..=94).contains(&octets[1]));
            assert_ne!(octets[2], 0);
            assert_ne!(octets[3], 0);
            assert_eq!(*selected.get_or_insert(real), real);
        }
    }

    #[test]
    fn network_identity_conflicts_and_unsafe_proxy_urls_fail_without_echoing_secrets() {
        let conflict = NeteaseClient::new(NeteaseConfig {
            real_ip: Some(Ipv4Addr::new(116, 25, 1, 2)),
            random_cn_ip: true,
            ..NeteaseConfig::default()
        })
        .err()
        .expect("conflicting network identity");
        assert_eq!(conflict.code, ErrorCode::InvalidRequest);

        let proxy_secret = "super-secret-proxy-password";
        let invalid = NeteaseClient::new(NeteaseConfig {
            proxy_url: Some(format!(
                "http://user:{proxy_secret}@proxy.example.test/unexpected-path"
            )),
            ..NeteaseConfig::default()
        })
        .err()
        .expect("invalid proxy URL");
        assert_eq!(invalid.code, ErrorCode::InvalidRequest);
        assert!(!format!("{invalid:?}").contains(proxy_secret));

        NeteaseClient::new(NeteaseConfig {
            proxy_url: Some("http://user:password@127.0.0.1:8080".to_owned()),
            ..NeteaseConfig::default()
        })
        .expect("valid server proxy configuration");
    }

    #[test]
    fn anti_cheat_token_parsers_accept_both_versions_and_reject_malformed_values() {
        assert_eq!(
            parse_anti_cheat_token_v2(r#"{"code":200,"registered":true,"token":"v2-token"}"#)
                .expect("parse v2 anti-cheat token"),
            "v2-token"
        );
        assert_eq!(
            parse_anti_cheat_token_v2(r#"{"code":200,"registered":true,"token":"token-2"}"#)
                .expect("parse compatible v2 anti-cheat token"),
            "token-2"
        );
        assert_eq!(
            parse_anti_cheat_token_v3("null([200,1784194692,\"opaque-token\"])")
                .expect("parse anti-cheat token"),
            "opaque-token"
        );
        assert_eq!(
            parse_anti_cheat_token_v3(" null([\"200\",0,\"token-2\",\"ignored\"]) ")
                .expect("parse compatible anti-cheat token"),
            "token-2"
        );
        for body in [
            "",
            "[200,0,\"token\"]",
            "null([500,0,\"token\"])",
            "null([200,0,\"\"])",
            "null({\"code\":200})",
            "null([200])",
        ] {
            assert_eq!(
                parse_anti_cheat_token_v3(body)
                    .expect_err("malformed anti-cheat response")
                    .code,
                ErrorCode::UpstreamError,
                "{body}"
            );
        }
        for body in [
            "",
            r#"{"code":500,"result":{"conf":"token"}}"#,
            r#"{"code":200,"result":{"conf":""}}"#,
            r#"{"code":200,"result":{}}"#,
            r#"{"code":200,"result":{"conf":1}}"#,
            r#"{"result":{"conf":"token"}}"#,
        ] {
            assert_eq!(
                parse_anti_cheat_token_v2(body)
                    .expect_err("malformed v2 anti-cheat response")
                    .code,
                ErrorCode::UpstreamError,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn anti_cheat_token_cache_is_session_scoped_and_v2_requires_sdk() {
        let client = NeteaseClient::new(NeteaseConfig::default()).unwrap();
        *client.anti_cheat_v3_token.write().unwrap() =
            Some(("cached-v3-token".to_owned(), Instant::now()));
        let (token, refreshed) = client
            .clone()
            .anti_cheat_token(AntiCheatTokenVersion::V3, false)
            .await
            .unwrap();
        assert_eq!(token, "cached-v3-token");
        assert!(!refreshed);
        assert!(
            client
                .with_cookie("MUSIC_U=another-session".to_owned())
                .anti_cheat_v3_token
                .read()
                .unwrap()
                .is_none()
        );
        assert!(
            client
                .without_cookie()
                .anti_cheat_v3_token
                .read()
                .unwrap()
                .is_none()
        );
        assert_eq!(
            client
                .anti_cheat_token(AntiCheatTokenVersion::V2, false)
                .await
                .unwrap_err()
                .code,
            ErrorCode::PlatformUnavailable
        );
        assert!(
            parse_anti_cheat_token_v2(
                r#"{"code":200,"result":{"conf":"configuration-not-token"}}"#
            )
            .is_err()
        );
        for body in [
            r#"{"code":200,"registered":false,"token":"token"}"#,
            r#"{"code":200,"registered":true,"token":""}"#,
            r#"{"code":200,"registered":true,"token":"bad\r\nheader"}"#,
        ] {
            assert!(parse_anti_cheat_token_v2(body).is_err());
        }
    }
    #[tokio::test]
    async fn v2_sdk_adapter_uses_fresh_tokens_without_platform_credentials() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for token in ["first", "second"] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = [0; 4096];
                let length = stream.read(&mut request).unwrap();
                let request = String::from_utf8_lossy(&request[..length]).to_ascii_lowercase();
                assert!(request.starts_with("post /token "));
                assert!(!request.contains("cookie:") && !request.contains("authorization:"));
                let body = json!({"code":200, "registered":true, "token":token}).to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let client = NeteaseClient::new(NeteaseConfig {
            anti_cheat_v2_url: format!("http://{address}/token"),
            cookie: Some("MUSIC_U=private".to_owned()),
            ..NeteaseConfig::default()
        })
        .unwrap();
        for token in ["first", "second"] {
            assert_eq!(
                client
                    .anti_cheat_token(AntiCheatTokenVersion::V2, false)
                    .await
                    .unwrap(),
                (token.to_owned(), true)
            );
        }
        server.join().unwrap();
    }

    #[tokio::test]
    #[ignore = "requires running local Watchman SDK adapter"]
    async fn live_v2_sdk_adapter_returns_fresh_business_token() {
        let client = NeteaseClient::new(NeteaseConfig {
            anti_cheat_v2_url: std::env::var("TUNEWEAVE_NETEASE_WATCHMAN_URL")
                .expect("configured SDK adapter"),
            ..NeteaseConfig::default()
        })
        .unwrap();
        let (token, refreshed) = client
            .anti_cheat_token(AntiCheatTokenVersion::V2, false)
            .await
            .unwrap();
        assert!(!token.is_empty());
        assert!(refreshed);
    }

    #[tokio::test]
    #[ignore = "requires live NetEase anti-cheat access"]
    async fn live_anti_cheat_v3_token_registration_returns_and_refreshes() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        for version in [AntiCheatTokenVersion::V3] {
            let (first, refreshed) = client
                .anti_cheat_token(version, false)
                .await
                .expect("register anti-cheat token");
            assert!(refreshed);
            assert!(!first.is_empty());
            first
                .parse::<header::HeaderValue>()
                .expect("safe token header");

            let (cached, refreshed) = client
                .anti_cheat_token(version, false)
                .await
                .expect("read cached anti-cheat token");
            assert_eq!(cached, first);
            assert!(!refreshed);

            let (second, refreshed) = client
                .anti_cheat_token(version, true)
                .await
                .expect("refresh anti-cheat token");
            assert!(refreshed);
            assert!(!second.is_empty());
        }
    }

    #[tokio::test]
    #[ignore = "requires live NetEase cloud upload discovery access"]
    async fn live_cloud_upload_discovery_returns_a_nos_endpoint() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let response = client
            .cloud_upload_servers("jd-musicrep-privatecloud-audio-public")
            .await
            .expect("discover cloud upload servers");
        assert!(response.status.is_success());
        let upload = response
            .body
            .get("upload")
            .and_then(Value::as_array)
            .and_then(|servers| servers.first())
            .and_then(Value::as_str)
            .expect("first cloud upload server");
        let url = Url::parse(upload).expect("valid cloud upload server URL");
        assert!(
            url.host_str()
                .is_some_and(|host| host.ends_with(".127.net"))
        );
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_anonymous_registration_issues_only_a_guest_cookie() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let registration = client.register_anonymous().await.expect("register guest");
        assert_eq!(response_code(&registration.body), Some(200));
        assert_eq!(registration.device_id.len(), 52);
        assert!(has_anonymous_cookie(Some(registration.session_cookie())));
        assert!(!has_authenticated_cookie(Some(
            registration.session_cookie()
        )));
    }

    #[test]
    fn encrypted_response_flag_accepts_reference_boolean_forms() {
        assert!(encrypted_response_requested(
            json!({ "e_r": true }).as_object().expect("object")
        ));
        assert!(encrypted_response_requested(
            json!({ "e_r": "true" }).as_object().expect("object")
        ));
        assert!(encrypted_response_requested(
            json!({ "e_r": 1 }).as_object().expect("object")
        ));
        assert!(!encrypted_response_requested(
            json!({ "e_r": false }).as_object().expect("object")
        ));
    }

    #[test]
    fn cloud_upload_urls_are_restricted_to_exact_nos_destinations() {
        for valid in [
            "http://nosup-jd1.127.net/bucket/folder%2Fsong?offset=0&complete=true&version=1.0",
            "https://nosup-hz1.127.net/bucket/song?version=1.0&complete=true&offset=0",
        ] {
            validate_cloud_upload_url(valid).expect("valid NOS upload URL");
        }

        for invalid in [
            "ftp://nosup-jd1.127.net/bucket/song?offset=0&complete=true&version=1.0",
            "https://127.net/bucket/song?offset=0&complete=true&version=1.0",
            "https://nosup-jd1.127.net.evil.test/bucket/song?offset=0&complete=true&version=1.0",
            "https://user@nosup-jd1.127.net/bucket/song?offset=0&complete=true&version=1.0",
            "https://nosup-jd1.127.net:8443/bucket/song?offset=0&complete=true&version=1.0",
            "https://nosup-jd1.127.net/bucket/song?offset=0&complete=true",
            "https://nosup-jd1.127.net/bucket/song?offset=0&offset=0&complete=true&version=1.0",
            "https://nosup-jd1.127.net/bucket/song?offset=1&complete=true&version=1.0",
            "https://nosup-jd1.127.net/bucket/song?offset=0&complete=true&version=1.0#fragment",
        ] {
            let error = validate_cloud_upload_url(invalid).expect_err("invalid NOS upload URL");
            assert_eq!(error.code, ErrorCode::UpstreamError, "{invalid}");
        }
    }

    #[test]
    fn voice_upload_helpers_keep_object_scope_xml_ids_and_ordered_parts() {
        assert_eq!(
            voice_upload_object_url("folder/一期.mp3").expect("voice upload object URL"),
            "https://ymusic.nos-hz.163yun.com/folder%2F%E4%B8%80%E6%9C%9F%2Emp3"
        );
        assert_eq!(
            voice_upload_object_url("\n")
                .expect_err("invalid voice object key")
                .code,
            ErrorCode::UpstreamError
        );
        assert_eq!(
            xml_element_text(
                "<InitiateMultipartUploadResult><UploadId> upload-1 </UploadId></InitiateMultipartUploadResult>",
                "UploadId"
            )
            .as_deref(),
            Some("upload-1")
        );
        assert!(xml_element_text("<UploadId></UploadId>", "UploadId").is_none());
        assert_eq!(
            voice_upload_completion_xml(&["\"etag-1\"".to_owned(), "a&<b>".to_owned()]),
            "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>\"etag-1\"</ETag></Part><Part><PartNumber>2</PartNumber><ETag>a&amp;&lt;b&gt;</ETag></Part></CompleteMultipartUpload>"
        );
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_eapi_search_returns_songs() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let response = client
            .request_eapi(
                "/api/search/get",
                json!({
                    "s": "反方向的钟",
                    "type": 1,
                    "limit": 2,
                    "offset": 0
                }),
            )
            .await
            .expect("live search succeeds");
        assert_eq!(response.body["code"], 200);
        assert!(
            response.body["result"]["songs"]
                .as_array()
                .is_some_and(|songs| !songs.is_empty())
        );
        assert!(
            client
                .identities
                .current(&client.identity_scope, None)
                .unwrap()
                .is_some(),
            "live EAPI response did not issue NMTID"
        );
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_eapi_encrypted_response_is_decrypted() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let response = client
            .request_eapi(
                "/api/search/get",
                json!({
                    "s": "TuneWeave",
                    "type": 1,
                    "limit": 1,
                    "offset": 0,
                    "e_r": true
                }),
            )
            .await
            .expect("live encrypted response succeeds");
        assert_eq!(response_code(&response.body), Some(200));
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_plain_api_search_returns_a_business_response() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let response = client
            .request_api(
                "/api/search/get",
                json!({ "s": "TuneWeave", "type": 1, "limit": 1, "offset": 0 }),
            )
            .await
            .expect("live plaintext API request succeeds");
        assert!(response_code(&response.body).is_some());
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_linuxapi_search_returns_songs() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let response = client
            .request_linuxapi(
                "/api/search/get",
                json!({ "s": "TuneWeave", "type": 1, "limit": 1, "offset": 0 }),
            )
            .await
            .expect("live LinuxAPI search succeeds");
        assert_eq!(response_code(&response.body), Some(200));
        assert!(
            response.body["result"]["songs"]
                .as_array()
                .is_some_and(|songs| !songs.is_empty())
        );
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_xeapi_registers_a_key_and_returns_a_business_response() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let public_key = client
            .xeapi_public_key()
            .await
            .expect("register XEAPI public key");
        assert!(!public_key.version.is_empty());
        assert!(!public_key.server_key.is_empty());

        let response = client
            .request_xeapi(
                "/api/search/get",
                json!({ "s": "TuneWeave", "type": 1, "limit": 1, "offset": 0 }),
            )
            .await
            .expect("live XEAPI request succeeds");
        assert!(response_code(&response.body).is_some());
    }

    #[test]
    fn xeapi_session_state_does_not_cross_cookie_account_or_device_scopes() {
        let client = NeteaseClient::new(NeteaseConfig {
            cookie: Some("MUSIC_U=fixture-session-a".to_owned()),
            ..NeteaseConfig::default()
        })
        .unwrap();
        client.xeapi_state.write().unwrap().session_id = "fixture-xeapi-session".to_owned();

        for same in [
            client.clone(),
            client.with_cookie("MUSIC_U=fixture-session-a".to_owned()),
            client.with_device_id(client.device_id().to_owned()),
        ] {
            assert_eq!(
                same.xeapi_state.read().unwrap().session_id,
                "fixture-xeapi-session"
            );
        }
        for different in [
            client.without_cookie(),
            client.with_cookie("MUSIC_U=fixture-session-b".to_owned()),
            client.with_device_id("fixture-other-device".to_owned()),
            client.clone().with_account_scope("other"),
        ] {
            assert!(different.xeapi_state.read().unwrap().session_id.is_empty());
        }
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_weapi_login_status_returns_a_business_code() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let status = client
            .session_status()
            .await
            .expect("live session status succeeds");
        assert!(!status.authenticated);
    }

    #[tokio::test]
    #[ignore = "requires live NetEase access"]
    async fn live_qr_login_starts_in_a_non_terminal_state() {
        let client = NeteaseClient::new(NeteaseConfig::default()).expect("build client");
        let login = client.create_qr_login().await.expect("create QR login");
        assert!(!login.key.is_empty());
        assert!(login.url.contains(&login.key));
        let check = client
            .check_qr_login(&login.key)
            .await
            .expect("check QR login");
        assert!(matches!(
            check.state,
            NeteaseQrState::Waiting | NeteaseQrState::Scanned
        ));
        assert!(check.session_cookie().is_none());
    }
}
