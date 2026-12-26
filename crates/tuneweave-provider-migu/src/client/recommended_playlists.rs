//! Public playlist-square recommendations form one finite, rotating shelf.
use super::*;
use serde_json::Value;
use std::collections::BTreeSet;

const HOST: &str = "app.c.nf.migu.cn";
const PATH: &str = "/bmw/playlist-square/recommend-playlist/v1.0";

impl MiguClient {
    pub(crate) async fn playlist_square(&self) -> Result<Vec<Playlist>> {
        let started = Instant::now();
        let mut status = None;
        let result = async {
            let response = self
                .http
                .get(self.catalog_endpoint(&format!("https://{HOST}{PATH}"))?)
                .query(&[("templateVersion", "2")])
                .header(ACCEPT, "application/json")
                .send()
                .await
                .map_err(migu_network_error)?;
            status = Some(response.status());
            let bytes = read_bounded_response(response, "Migu playlist square").await?;
            parse(&bytes)
        }
        .await;
        self.log_upstream_request("playlist_square", HOST, PATH, status, started, &result);
        result
    }
}

fn parse(bytes: &[u8]) -> Result<Vec<Playlist>> {
    let malformed =
        || migu_upstream_error("Migu playlist square returned no recognizable playlist list");
    let body: Value =
        serde_json::from_slice(bytes).map_err(|e| malformed().with_json_source(&e))?;
    let code = body["code"].as_str().ok_or_else(malformed)?;
    if code != "000000" {
        let message = body["msg"].as_str().or_else(|| body["message"].as_str());
        return Err(migu_public_envelope_error(
            migu_upstream_error("Migu playlist square rejected the request"),
            code,
            message,
        ));
    }
    let rows = body["data"]["playLists"].as_array().ok_or_else(malformed)?;
    let mut seen = BTreeSet::new();
    let mut items = Vec::new();
    for row in rows {
        if row["resType"] != "2021" && row["resType"] != 2021 {
            continue;
        }
        let Some(id) = row["resId"]
            .as_str()
            .and_then(|id| id.parse::<u64>().ok())
            .or_else(|| row["resId"].as_u64())
            .filter(|id| *id > 0)
        else {
            continue;
        };
        let Some(name) = row["txt"].as_str().and_then(validated_name) else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let id = id.to_string();
        items.push(Playlist {
            resource_ref: ResourceRef::new(Platform::Migu, id.clone()).map_err(|_| malformed())?,
            platform: Platform::Migu,
            id,
            name: name.to_owned(),
            description: bounded_text(row["txt2"].as_str().unwrap_or_default(), 4000),
            cover_url: row["img"].as_str().and_then(playlist_image_url),
            creator: None,
            track_count: None,
            tags: Vec::new(),
            subscribed: None,
            created_at: None,
            updated_at: None,
            extensions: Extensions::new(),
        });
    }
    if !rows.is_empty() && items.is_empty() {
        return Err(malformed());
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_service_art_is_only_accepted_on_the_known_migu_image_path() {
        let image = "https://d.musicapp.migu.cn/prod/playlist-service/playListimg/cover.jpg";
        for (url, expected) in [
            (image.to_owned(), Some(image)),
            (image.replace("migu.cn", "migu.cn.invalid"), None),
            (image.replace("https://", "https://user@"), None),
            (image.replace("https://", "http://"), None),
            (image.replace(".cn/", ".cn:8443/"), None),
            (image.replace("playListimg", "other"), None),
            (image.replace("cover.jpg", "../cover.jpg"), None),
            (format!("{image}#fragment"), None),
        ] {
            let body = json!({"code":"000000","data":{"playLists":[
                {"resType":"2021","resId":"42","txt":"Playlist","img":url}
            ]}});
            let playlists = parse(body.to_string().as_bytes()).unwrap();
            assert_eq!(playlists[0].cover_url.as_deref(), expected, "{url}");
        }
    }

    #[test]
    fn playlist_square_skips_extras_and_duplicates_without_inventing_totals() {
        let body = json!({"code":"000000","data":{"pageNum":12,"playLists":[
            {"resType":"advert","resId":"3","txt":"banner"},
            {"resType":"2021","resId":"42","txt":"First","img":"javascript:alert(1)"},
            {"resType":2021,"resId":42,"txt":"Duplicate"},
            {"resType":2021,"resId":43,"txt":"Next","txt2":"Intro"}
        ]}});
        let items = parse(body.to_string().as_bytes()).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "First");
        assert_eq!(items[0].cover_url, None);
        assert_eq!(items[1].resource_ref.to_string(), "migu:43");
        assert_eq!(items[1].description, "Intro");
    }

    #[test]
    fn playlist_square_distinguishes_business_errors_and_empty_lists() {
        let e = parse(br#"{"code":"1234","msg":"invalid request"}"#).unwrap_err();
        assert_eq!(e.details["platform_code"], "1234");
        assert_eq!(e.details["platform_message"], "invalid request");
        assert!(
            parse(br#"{"code":"000000","data":{"playLists":[]}}"#)
                .unwrap()
                .is_empty()
        );
        assert!(parse(br#"{"code":"000000","data":{"playLists":[{}]}}"#).is_err());
    }
}
