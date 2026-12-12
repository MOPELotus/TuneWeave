use super::*;

const DATES_PATH: &str = "/api/discovery/recommend/songs/history/recent";
const TRACKS_PATH: &str = "/api/discovery/recommend/songs/history/detail";

impl NeteaseProvider {
    async fn read_history_body(
        &self,
        account: Option<&str>,
        path: &str,
        payload: Value,
    ) -> Result<Value> {
        let client = self.client_for(account)?;
        require_authenticated_client(&client, "historical daily recommendations")?;
        let response = client.request_weapi(path, payload).await;
        if !self.client_for(account)?.same_upload_session(&client) {
            return Err(TuneWeaveError::new(
                ErrorCode::Conflict,
                "NetEase account changed during historical recommendations lookup",
            )
            .with_platform(Platform::Netease));
        }
        let body = response?.body;
        ensure_account_access(&client, &body, "historical daily recommendations")?;
        Ok(body)
    }

    pub(super) async fn read_recommendation_history_dates(
        &self,
        account: Option<&str>,
    ) -> Result<RecommendationHistoryDates> {
        let body = self
            .read_history_body(account, DATES_PATH, json!({}))
            .await?;
        parse_history_dates(&body)
    }

    pub(super) async fn read_recommendation_history_tracks(
        &self,
        request: &RecommendationHistoryRequest,
    ) -> Result<Page<Track>> {
        request
            .validate()
            .map_err(|e| e.with_platform(Platform::Netease))?;
        let body = self
            .read_history_body(
                request.account.as_deref(),
                TRACKS_PATH,
                json!({"date":request.date}),
            )
            .await?;
        parse_history_tracks(body, request)
    }
}

fn parse_history_dates(body: &Value) -> Result<RecommendationHistoryDates> {
    let dates = body
        .pointer("/data/dates")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_history("NetEase history dates omitted the dates array"))?;
    let mut result = Vec::with_capacity(dates.len());
    let mut seen = BTreeSet::new();
    for value in dates {
        let date = value
            .as_str()
            .ok_or_else(|| invalid_history("NetEase history returned an invalid date"))?;
        RecommendationHistoryRequest::validate_date(date)
            .map_err(|_| invalid_history("NetEase history returned an invalid calendar date"))?;
        if seen.insert(date) {
            result.push(date.to_owned());
        }
    }
    Ok(RecommendationHistoryDates { dates: result })
}

fn parse_history_tracks(
    body: Value,
    request: &RecommendationHistoryRequest,
) -> Result<Page<Track>> {
    let songs = body
        .pointer("/data/songs")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_history("NetEase recommendation history omitted the songs array"))?;
    let tracks = songs
        .iter()
        .map(|song| {
            let source: Song = parse_body(song.clone())?;
            let mut track = map_song(source, None)?;
            track
                .extensions
                .insert("recommendation_date".into(), json!(request.date));
            Ok(track)
        })
        .collect::<Result<Vec<_>>>()?;
    let (items, mut pagination) = select_page(tracks, request.limit, request.offset);
    pagination
        .extensions
        .insert("date".into(), json!(request.date));
    Ok(Page { items, pagination })
}

fn invalid_history(message: &str) -> TuneWeaveError {
    TuneWeaveError::new(ErrorCode::UpstreamError, message).with_platform(Platform::Netease)
}

#[cfg(test)]
#[path = "recommendation_history/tests.rs"]
mod tests;
