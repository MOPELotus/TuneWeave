//! Read-only catalogue extensions. Operation names never become request URLs.
use super::*;
use std::num::NonZeroU64;
use tuneweave_core::PlatformApiRequest;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Lookup {
    AlbumAudios {
        id: NonZeroU64,
        page: Option<u32>,
        limit: Option<u32>,
    },
    ArtistInfo {
        id: NonZeroU64,
    },
    ArtistProfile {
        id: NonZeroU64,
    },
    ArtistWords {
        id: NonZeroU64,
    },
    ArtistWordSongs {
        id: NonZeroU64,
        word: String,
        page: Option<u32>,
        limit: Option<u32>,
    },
    SongIndex {
        id: NonZeroU64,
    },
    SongTrend {
        id: NonZeroU64,
        days: Option<u32>,
    },
    SongRank {
        id: NonZeroU64,
    },
    Related {
        id: NonZeroU64,
        artist_id: Option<NonZeroU64>,
    },
    KtvVideo {
        id: NonZeroU64,
    },
    Comments {
        id: NonZeroU64,
        order: Order,
        hash: Option<String>,
        page: Option<u32>,
        limit: Option<u32>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Order {
    Main,
    Newest,
    MostLiked,
}

#[derive(Default)]
struct Request {
    host: &'static str,
    path: &'static str,
    web: bool,
    milliseconds: bool,
    post: bool,
    query: BTreeMap<&'static str, String>,
    body: Vec<u8>,
}

fn invalid() -> TuneWeaveError {
    TuneWeaveError::invalid_request("Invalid KuGou discovery operation or parameters")
        .with_platform(Platform::Kugou)
}

pub(super) fn parameters(request: &PlatformApiRequest) -> Result<Value> {
    let mut data = request.data.clone();
    let fields = data.as_object_mut().ok_or_else(invalid)?;
    for key in ["id", "artist_id", "cid"] {
        if let Some(value) = fields.get_mut(key) {
            let n = super::dto::Number::try_from(value.take()).map_err(|_| invalid())?;
            *value = Value::from(n.0);
        }
    }
    Ok(json!({(request.uri.as_str()): data}))
}

impl Request {
    fn page(&mut self, name: &'static str, page: Option<u32>, limit: Option<u32>) -> Result<()> {
        let page = page.unwrap_or(1);
        let limit = limit.unwrap_or(20);
        if page == 0 || !(1..=100).contains(&limit) || page.checked_mul(limit).is_none() {
            return Err(invalid());
        }
        self.query.insert(name, page.to_string());
        self.query.insert("pagesize", limit.to_string());
        Ok(())
    }

    fn json(&mut self, body: Value) {
        self.post = true;
        self.body = body.to_string().into_bytes();
    }

    fn build(request: &PlatformApiRequest) -> Result<Self> {
        if request.account.is_some() || request.protocol.is_some() {
            return Err(invalid());
        }
        let lookup: Lookup = serde_json::from_value(parameters(request)?).map_err(|_| invalid())?;
        let mut r = Self {
            host: "gateway.kugou.com",
            ..Self::default()
        };
        match lookup {
            Lookup::AlbumAudios { id, page, limit } => {
                r.path = "/openapi/v1/union/album/audios";
                r.query.insert("album_id", id.to_string());
                r.query.insert("is_buy", "0".into());
                for key in [
                    "area_code",
                    "show_album_info",
                    "show_album_tags",
                    "show_short_intro_v2",
                    "show_dycover",
                    "show_classical_author",
                    "show_album_audios_timelength",
                    "show_awards",
                ] {
                    r.query.insert(key, "1".into());
                }
                r.page("page", page, limit)?;
            }
            Lookup::ArtistInfo { id } => {
                r.web = true;
                r.milliseconds = true;
                r.path = "/mobiles/api/v3/singer/info";
                r.query.extend([
                    ("singerid", id.to_string()),
                    ("version", "1".into()),
                    ("with_listener_index", "1".into()),
                    ("with_long_intro", "1".into()),
                    ("with_res_tag", "0".into()),
                ]);
            }
            Lookup::ArtistProfile { id } => {
                r.web = true;
                r.path = "/kmrservicep2/v2/author";
                r.json(json!({"data":[{"author_id":id.to_string()}],"query":"authorPage"}));
            }
            Lookup::ArtistWords { id } | Lookup::ArtistWordSongs { id, .. } => {
                r.host = "miniyueku.kugou.com";
                r.post = true;
                r.query.insert("singer_id", id.to_string());
                if let Lookup::ArtistWordSongs {
                    word, page, limit, ..
                } = lookup
                {
                    if word.trim().is_empty()
                        || word.len() > 512
                        || word.chars().any(char::is_control)
                    {
                        return Err(invalid());
                    }
                    r.path = "/v1/singer/word_song";
                    r.query.insert("word", word);
                    r.page("page", page, limit)?;
                } else {
                    r.path = "/v1/singer/word_freq";
                }
            }
            Lookup::SongIndex { id } => {
                r.path = "/count/v1/rank_audio/exponent";
                r.query.insert("mixsongid", id.to_string());
                r.query.insert("scid", "0".into());
            }
            Lookup::SongTrend { id, days } => {
                r.web = true;
                r.path = "/count/v1/audio/exponent";
                r.query.insert("mixsongid", id.to_string());
                let days = days.unwrap_or(30);
                if !(1..=365).contains(&days) {
                    return Err(invalid());
                }
                r.query.insert("lastday", days.to_string());
            }
            Lookup::SongRank { id } => {
                r.web = true;
                r.path = "/ocean/v6/song/rank_data";
                r.query.insert("album_audio_id", id.to_string());
                r.query.insert("is_get_all", "1".into());
                r.json(json!({"stats_keys":"song_kg_rank_cn_style"}));
            }
            Lookup::Related { id, artist_id } => {
                r.web = true;
                r.milliseconds = true;
                r.path = "/listeningc/play_page_left/v1/related_data";
                r.query.insert("mixsongid", id.to_string());
                if let Some(artist) = artist_id {
                    r.query.insert("singerid", artist.to_string());
                }
                for (k, v) in [
                    ("play_quality", "1"),
                    ("quality_bit_index", "2"),
                    ("sound_eq_id", "A1"),
                    ("sound_eq_type", "1"),
                    ("plat", "1"),
                    ("data_type", "0"),
                    ("data_ver", "3"),
                    ("system_return_all", "1"),
                    ("immerse_package_version", "1"),
                    ("change_version3", "0"),
                    ("change_api_version2", "0"),
                    ("immerse_version1", "0"),
                ] {
                    r.query.insert(k, v.into());
                }
            }
            Lookup::KtvVideo { id } => {
                r.path = "/openapi/v1/batch/audio_mv_play";
                r.json(json!({"userid":0,"token":"","data":[{"album_audio_id":id,"quality":2,"video_id":0}]}));
            }
            Lookup::Comments {
                id,
                order,
                hash,
                page,
                limit,
            } => {
                if !matches!(order, Order::Main) {
                    if hash.is_none() {
                        return Err(TuneWeaveError::invalid_request(
                            "KuGou newest and most_liked comments require the track hash",
                        )
                        .with_platform(Platform::Kugou));
                    }
                    r.host = RANK_HOST;
                }
                r.path = match order {
                    Order::Main => {
                        r.query.insert("tag", "5".into());
                        for key in [
                            "ret_cmt_card_media_info",
                            "show_star_cmts",
                            "show_diversion",
                            "empty_local_cache",
                            "page_source",
                            "area_code",
                            "config_version",
                            "is_show_hot_word",
                            "show_classify",
                            "show_subject",
                        ] {
                            r.query.insert(key, "1".into());
                        }
                        "/commentmain/v1/cmtlist"
                    }
                    Order::Newest => "/r/v1/rank/newest",
                    Order::MostLiked => "/r/v1/rank/topliked",
                };
                r.page("p", page, limit)?;
                r.query.insert("mixsongid", id.to_string());
                for (k, v) in [
                    ("ver", "10"),
                    ("ret_relativity_label", "1"),
                    ("ret_images", "1"),
                    ("hidden_cmt", "1"),
                    ("reply_version", "3"),
                ] {
                    r.query.insert(k, v.into());
                }
                r.query
                    .insert("code", "fc4be23b4e972707f36b8a828a93ba8a".into());
                if let Some(hash) = hash {
                    if hash.len() != 32 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err(invalid());
                    }
                    r.query.insert("extdata", hash.clone());
                    r.query.insert("schash", hash);
                }
            }
        }
        Ok(r)
    }
}

const RANK_HOST: &str = "m.comment.service.kugou.com";

impl KugouClient {
    pub(crate) async fn discovery(&self, request: &PlatformApiRequest) -> Result<Value> {
        if request.uri == "playlist_share" {
            return self.resolve_playlist_share(request).await;
        }
        let mut r = Request::build(request)?;
        // The public ranking service uses HTTP. Never forward a stored device or session.
        let device = if r.host == RANK_HOST {
            crate::device::KugouDevice::default().identity()
        } else {
            self.device_identity()?
        };
        let now = crate::account::now_ms()?;
        let time = if r.milliseconds { now } else { now / 1000 }.to_string();
        let q = &mut r.query;
        q.extend([
            ("clienttime", time.clone()),
            ("mid", device.mid.clone()),
            ("dfid", device.dfid().to_owned()),
            ("uuid", device.guid.clone()),
        ]);
        let signature = if r.web {
            q.extend([
                ("appid", "1014".into()),
                ("clientver", "1000".into()),
                ("srcappid", "2919".into()),
            ]);
            crate::signing::web_signature(q, &r.body)
        } else {
            q.extend([
                ("appid", ANDROID_APP_ID.to_string()),
                ("clientver", ANDROID_CLIENT_VERSION.to_string()),
                ("userid", "0".into()),
                ("token", String::new()),
            ]);
            crate::signing::android_signature(q, &r.body)
        };
        q.insert("signature", signature);
        let scheme = if r.host == RANK_HOST { "http" } else { "https" };
        let url = format!("{scheme}://{}{}", r.host, r.path);
        #[cfg(test)]
        let url = self
            .login_test_origin
            .as_ref()
            .map(|o| o.join(r.path).unwrap().to_string())
            .unwrap_or(url);
        let started = Instant::now();
        let mut status = None;
        let result = async {
            let builder = if r.post {
                self.http.post(url).body(r.body)
            } else {
                self.http.get(url)
            };
            let response = builder
                .query(q)
                .header(
                    "user-agent",
                    if r.web {
                        WEB_USER_AGENT
                    } else {
                        ANDROID_USER_AGENT
                    },
                )
                .header(CONTENT_TYPE, "application/json")
                .header("mid", &device.mid)
                .header("dfid", device.dfid())
                .header("clienttime", time)
                .send()
                .await
                .map_err(kugou_network_error)?;
            status = Some(response.status());
            if response.headers().contains_key("ssa-code") {
                return Err(TuneWeaveError::new(
                    ErrorCode::PermissionDenied,
                    "KuGou requires additional verification",
                )
                .with_platform(Platform::Kugou));
            }
            let bytes = read_bounded_response(response, "KuGou discovery").await?;
            parse(&bytes)
        }
        .await;
        self.log_upstream_request(
            "discovery",
            r.host,
            r.path,
            status,
            started,
            0,
            false,
            &result,
        );
        result
    }
}

fn parse(bytes: &[u8]) -> Result<Value> {
    let body: Value = serde_json::from_slice(bytes).map_err(|e| {
        kugou_upstream_error("Invalid KuGou discovery response").with_json_source(&e)
    })?;
    let status = body["status"]
        .as_i64()
        .ok_or_else(|| kugou_upstream_error("Missing KuGou discovery status"))?;
    let code = ["error_code", "errcode", "err_code"]
        .iter()
        .filter_map(|key| body[key].as_i64())
        .find(|v| *v != 0)
        .unwrap_or_default();
    if status != 1 || code != 0 {
        let message = ["errmsg", "error", "msg"]
            .iter()
            .find_map(|k| body[k].as_str())
            .unwrap_or_default();
        return Err(kugou_business_error(
            "KuGou discovery request failed",
            status,
            code,
            message,
        ));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(operation: &str, data: Value) -> PlatformApiRequest {
        PlatformApiRequest {
            uri: operation.to_string(),
            data,
            protocol: None,
            account: None,
        }
    }

    #[test]
    fn fixed_catalogue_requests_preserve_wire_ids_and_pages() {
        let album = Request::build(&request(
            "album_audios",
            json!({"id":960399,"limit":3,"page":2}),
        ))
        .unwrap();
        assert_eq!(album.path, "/openapi/v1/union/album/audios");
        assert_eq!(album.query["album_id"], "960399");
        assert_eq!(album.query["pagesize"], "3");
        assert_eq!(album.query["page"], "2");
        let author = Request::build(&request("artist_profile", json!({"id":3520}))).unwrap();
        assert!(author.web && author.post);
        assert_eq!(
            serde_json::from_slice::<Value>(&author.body).unwrap()["data"][0]["author_id"],
            "3520"
        );
        let songs = Request::build(&request(
            "artist_word_songs",
            json!({"id":3520,"word":"我 & 你"}),
        ))
        .unwrap();
        assert_eq!(songs.query["word"], "我 & 你");
        assert_eq!(songs.host, "miniyueku.kugou.com");
        assert!(songs.post);
        for (order, path) in [
            ("main", "/commentmain/v1/cmtlist"),
            ("newest", "/r/v1/rank/newest"),
            ("most_liked", "/r/v1/rank/topliked"),
        ] {
            let comments = Request::build(&request(
                "comments",
                json!({"id":"1","order":order,"hash":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}),
            ))
            .unwrap();
            assert_eq!(comments.path, path);
            assert_eq!(comments.query["p"], "1");
            assert_eq!(comments.host == RANK_HOST, order != "main");
        }
    }

    #[test]
    fn malformed_parameters_cannot_override_the_public_transport() {
        for (name, params) in [
            ("https://example.org", json!({"id":1})),
            ("artist_info", json!({"id":0})),
            ("artist_info", json!({"id":1,"token":"secret"})),
            ("song_index", json!({"id":4,"host":"example.org"})),
            ("album_audios", json!({"id":1,"limit":101})),
            ("album_audios", json!({"id":1,"page":0})),
            ("artist_word_songs", json!({"id":1,"word":" "})),
            ("comments", json!({"id":1,"order":"newest","hash":"oops"})),
            ("comments", json!({"id":1,"order":"most_liked"})),
        ] {
            assert!(Request::build(&request(name, params)).is_err());
        }
        let mut input = request("artist_info", json!({"id":1}));
        input.protocol = Some("custom".into());
        assert!(Request::build(&input).is_err());
        input.protocol = None;
        input.account = Some("default".into());
        assert!(Request::build(&input).is_err());
    }

    #[test]
    fn discovery_preserves_optional_payloads_and_reports_platform_errors() {
        let v = json!({"status":1,"errcode":0,"data":{"list":[],"new_field":true}});
        assert_eq!(parse(v.to_string().as_bytes()).unwrap(), v);
        for key in ["err_code", "errcode", "error_code"] {
            let body = json!({"status":0,(key):10002,"msg":"invalid parameter"});
            let e = parse(body.to_string().as_bytes()).unwrap_err();
            assert_eq!(e.details["platform_code"], 10002);
            assert_eq!(e.details["platform_message"], "invalid parameter");
        }
        assert!(parse(br#"{"status":1,"error_code":0,"errcode":3}"#).is_err());
        assert!(parse(b"{}").is_err());
    }
}
