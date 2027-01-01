//! Resolve public shares to canonical playlist references. Only the two short
//! link services are contacted at a user-supplied URL, with redirects disabled.
use super::*;
use tuneweave_core::PlatformApiRequest;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShareRequest {
    url: String,
}

#[derive(Debug, PartialEq)]
enum Share {
    Short(Url),
    Collection(String),
    Special(u64),
    Mobile(String),
}

fn invalid() -> TuneWeaveError {
    kugou_invalid_media_request("Expected an official KuGou playlist share URL")
}

fn missing() -> TuneWeaveError {
    kugou_upstream_error("KuGou share did not identify a public playlist")
}

fn positive(value: &str) -> Option<u64> {
    value
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == value)
}

fn identifier(id: &str) -> Result<Share> {
    if validate_collection_id(id).is_ok() {
        return Ok(Share::Collection(id.to_owned()));
    }
    if let Some(key) = id.strip_prefix("gcid_")
        && !key.is_empty()
        && key.len() <= 160
        && key.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Ok(Share::Mobile(id.to_owned()));
    }
    positive(id).map(Share::Special).ok_or_else(invalid)
}

fn classify(mut url: Url) -> Result<Share> {
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.as_str().len() > 4096
    {
        return Err(invalid());
    }
    match url.host_str() {
        Some("t1.kugou.com" | "t.kugou.com") => {
            url.set_scheme("https").map_err(|()| invalid())?;
            url.set_fragment(None);
            return Ok(Share::Short(url));
        }
        Some("kugou.com" | "www.kugou.com" | "activity.kugou.com" | "m.kugou.com") => {}
        _ => return Err(invalid()),
    }
    let path = url.path().trim_end_matches('/');
    if let Some(id) = path.strip_prefix("/songlist/") {
        return identifier(id);
    }
    if let Some(id) = path
        .strip_prefix("/yy/special/single/")
        .and_then(|s| s.strip_suffix(".html"))
    {
        return identifier(id);
    }
    let mut global = None;
    let mut special = None;
    for (name, value) in url.query_pairs() {
        if matches!(value.as_ref(), "" | "0") {
            continue;
        }
        let slot = match name.as_ref() {
            "global_collection_id" | "global_specialid" => &mut global,
            "specialid" => &mut special,
            _ => continue,
        };
        let parsed = identifier(&value)?;
        if slot.as_ref().is_some_and(|s| s != &parsed) {
            return Err(invalid());
        }
        *slot = Some(parsed);
    }
    global.or(special).ok_or_else(invalid)
}

fn mobile_target(bytes: &[u8], expected: &str) -> Result<Share> {
    // Parse the JSON assignment only, never execute mobile page scripts or
    // treat the limited preview rows as a complete playlist.
    let page = std::str::from_utf8(bytes).map_err(|_| missing())?;
    let (_, tail) = page.split_once("window.$output").ok_or_else(missing)?;
    let json = tail.trim_start().strip_prefix('=').ok_or_else(missing)?;
    let data =
        Value::deserialize(&mut serde_json::Deserializer::from_str(json)).map_err(|_| missing())?;
    if let Some(actual) = data["encode_gic"].as_str()
        && actual != expected
    {
        return Err(missing());
    }
    let info = &data["info"]["listinfo"];
    for value in [&data["global_collection_id"], &info["global_collection_id"]] {
        if let Some(id) = value.as_str()
            && validate_collection_id(id).is_ok()
        {
            return Ok(Share::Collection(id.to_owned()));
        }
    }
    let id = dto::Number::try_from(info["specialid"].clone())
        .map_err(|_| missing())?
        .0;
    (id != 0).then_some(Share::Special(id)).ok_or_else(missing)
}

fn special_playlist(bytes: &[u8], special: u64) -> Result<Playlist> {
    let info = playlist_track_data(bytes)?.list_info.ok_or_else(missing)?;
    if info.specialid.as_ref().and_then(FlexibleInteger::as_u64) != Some(special) {
        return Err(missing());
    }
    let id = validate_collection_id(&info.global_collection_id)
        .map_err(|_| missing())?
        .to_owned();
    map_playlist_info(info, &id)
}

impl KugouClient {
    pub(super) async fn resolve_playlist_share(
        &self,
        request: &PlatformApiRequest,
    ) -> Result<Value> {
        if request.account.is_some() || request.protocol.is_some() {
            return Err(invalid());
        }
        let input: ShareRequest =
            serde_json::from_value(request.data.clone()).map_err(|_| invalid())?;
        let mut share = classify(Url::parse(&input.url).map_err(|_| invalid())?)?;
        for _ in 0..3 {
            let Share::Short(url) = &share else { break };
            let r = self
                .http
                .get(url.clone())
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(kugou_network_error)?;
            if !r.status().is_redirection() {
                return Err(missing());
            }
            let target = r
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(missing)?;
            share = classify(url.join(target).map_err(|_| missing())?).map_err(|_| missing())?;
        }
        if let Share::Mobile(id) = &share {
            let r = self
                .http
                .get(format!("https://m.kugou.com/songlist/{id}/"))
                .header(REFERER, "https://m.kugou.com/")
                .header(
                    "user-agent",
                    "Mozilla/5.0 (Linux; Android 13) AppleWebKit/537.36 Mobile Safari/537.36",
                )
                .send()
                .await
                .map_err(kugou_network_error)?;
            share = mobile_target(&read_bounded_response(r, "KuGou mobile share").await?, id)?;
        }
        let playlist = match share {
            Share::Collection(id) => self.playlist_detail(&id).await?,
            Share::Special(id) => {
                self.public_playlist_page("specialid", &id.to_string(), 0, 1, |b| {
                    special_playlist(b, id)
                })
                .await?
            }
            _ => return Err(missing()),
        };
        Ok(json!(playlist))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "collection_3_1002717860_331_0";

    fn parse(link: &str) -> Result<Share> {
        classify(Url::parse(link).unwrap())
    }

    #[test]
    fn public_playlist_share_filters_redirects_and_canonicalizes_public_links() {
        for url in [
            format!(
                "https://activity.kugou.com/share/index.html?global_specialid={ID}&specialid=0"
            ),
            format!("https://www.kugou.com/yy/special/single/{ID}.html"),
            format!("https://m.kugou.com/songlist/{ID}/?from=browser"),
        ] {
            assert_eq!(parse(&url).unwrap(), Share::Collection(ID.to_owned()));
        }
        assert_eq!(
            parse("https://www.kugou.com/yy/special/single/7622281.html").unwrap(),
            Share::Special(7622281)
        );
        assert_eq!(
            parse("http://t1.kugou.com/d9k#private").unwrap(),
            Share::Short(Url::parse("https://t1.kugou.com/d9k").unwrap())
        );
        assert_eq!(
            parse("https://m.kugou.com/songlist/gcid_abc/").unwrap(),
            Share::Mobile("gcid_abc".into())
        );
        for url in [
            "https://user@t.kugou.com/test",
            "http://t.kugou.com:444/test",
            "https://t1.kugou.com.example/foo",
            "https://127.0.0.1/?specialid=123",
            "file:///songlist/gcid_a",
            "https://m.kugou.com/songlist/gcid_foo/other",
            "https://activity.kugou.com/?specialid=1&specialid=2",
            "https://activity.kugou.com/?specialid=0",
        ] {
            assert!(parse(url).is_err(), "{url}");
        }
    }

    #[test]
    fn public_playlist_share_requires_confirmed_metadata_not_a_preview() {
        let mobile = format!(
            r#"<script>window.$output = {{"info":{{"listinfo":{{"global_collection_id":"{ID}"}}}}}};</script>"#
        );
        assert_eq!(
            mobile_target(mobile.as_bytes(), "gcid_abc").unwrap(),
            Share::Collection(ID.into())
        );
        assert!(mobile_target(br#"window.$output={"info":{"songs":[{}]}}"#, "gcid_abc").is_err());
        let alternate = br#"window.$output={"encode_gic":"gcid_abc","info":{"listinfo":{"specialid":7622281}}};"#;
        assert_eq!(
            mobile_target(alternate, "gcid_abc").unwrap(),
            Share::Special(7622281)
        );
        assert!(mobile_target(alternate, "gcid_other").is_err());
        let bytes = serde_json::to_vec(&json!({
            "status":1,"error_code":0,
            "data":{"list_info":{"name":"P","global_collection_id":ID,"specialid":"7622281"}}
        }))
        .unwrap();
        assert_eq!(special_playlist(&bytes, 7622281).unwrap().id, ID);
        assert!(special_playlist(&bytes, 7622282).is_err());
    }

    #[test]
    fn public_playlist_tracks_preserve_duplicate_rows_and_real_page_boundaries() {
        let song = json!({"mixsongid":123,"name":"A","hash":"HASH","timelen":1000});
        let page = |offset: u32, songs: Vec<Value>| {
            let bytes = serde_json::to_vec(&json!({
                "status":1,"error_code":0,
                "data":{"begin_idx":offset,"pagesize":2,"count":5,"songs":songs}
            }))
            .unwrap();
            parse_playlist_tracks_response(&bytes, ID, offset, 10)
        };
        let first = page(1, vec![song.clone(), song.clone()]).unwrap();
        assert_eq!(first.pagination.next_offset, Some(3));
        assert_eq!(first.items.len(), 2);
        assert_eq!(first.items[1].extensions["playlist_position"], 2);
        assert!(page(4, vec![]).is_err());
        assert!(page(5, vec![song]).is_err());
        let end = page(6, vec![]).unwrap();
        assert_eq!(end.pagination.total, Some(5));
        assert!(!end.pagination.has_more);
        assert_eq!(end.pagination.next_offset, None);
    }

    #[tokio::test]
    async fn public_playlist_share_rejects_credentials_before_network_access() {
        let c = KugouClient::new(&KugouConfig::default()).unwrap();
        let mut req = PlatformApiRequest {
            uri: "playlist_share".into(),
            account: Some("A".into()),
            protocol: None,
            data: json!({"url":"https://t1.kugou.com/X"}),
        };
        assert_eq!(
            c.discovery(&req).await.unwrap_err().code,
            ErrorCode::InvalidRequest
        );
        req.account = None;
        req.data["token"] = json!("fake");
        assert_eq!(
            c.discovery(&req).await.unwrap_err().code,
            ErrorCode::InvalidRequest
        );
    }

    #[tokio::test]
    #[ignore = "requires live KuGou network access"]
    async fn live_public_playlist_share_and_continuation() {
        let client = KugouClient::new(&KugouConfig::default()).unwrap();
        for url in [
            format!("https://activity.kugou.com/share/index.html?global_specialid={ID}"),
            "https://www.kugou.com/yy/special/single/7622281.html".to_string(),
            "https://m.kugou.com/songlist/gcid_3zj3706pz9gz011/".to_string(),
        ] {
            let req = PlatformApiRequest {
                uri: "playlist_share".into(),
                account: None,
                protocol: None,
                data: json!({"url":url}),
            };
            assert_eq!(
                client.discovery(&req).await.unwrap()["ref"],
                format!("kugou:{ID}")
            );
        }
        let page = client
            .playlist_tracks(ID, &PageRequest::new(100, 0))
            .await
            .unwrap();
        let offset = page.pagination.next_offset.unwrap();
        assert_eq!(offset as usize, page.items.len());
        let second = client
            .playlist_tracks(ID, &PageRequest::new(100, offset))
            .await
            .unwrap();
        assert_eq!(second.items[0].extensions["playlist_position"], offset);
        assert_ne!(page.items[0].id, second.items[0].id);
        assert!(!second.pagination.has_more);
        assert_eq!(
            page.items.len() + second.items.len(),
            page.pagination.total.unwrap() as usize
        );
        for offset in [page.pagination.total.unwrap() as u32 + 1, 99999] {
            let end = client
                .playlist_tracks(ID, &PageRequest::new(3, offset))
                .await
                .unwrap();
            assert!(end.items.is_empty());
            assert!(!end.pagination.has_more);
        }
    }
}
