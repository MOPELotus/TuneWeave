//! Fixed read-only account operations. All requests use the selected native session.
use super::*;
use crate::{KugouLoginClient, credential::NativeSession};
use std::num::NonZeroU64;
use tuneweave_core::PlatformApiRequest;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Personal {
    ArtistMemory {
        id: NonZeroU64,
        limit: Option<u32>,
    },
    ArtistListened {
        id: NonZeroU64,
        page: Option<u32>,
        limit: Option<u32>,
    },
    DailyMore {},
    MonthReport {
        month: String,
    },
    MonthReportCombined {
        month: String,
    },
    MonthRecommendSheet {
        ym: String,
    },
    YearReport {
        year: String,
    },
    FavoriteCategories {
        total_ver: Option<u64>,
    },
    FavoriteCategorySongs {
        cid: NonZeroU64,
        name: String,
        offset: Option<u32>,
        limit: Option<u32>,
    },
}

impl Personal {
    pub(crate) fn parse(req: &PlatformApiRequest) -> Result<Option<Self>> {
        if !matches!(
            req.uri.as_str(),
            "artist_memory"
                | "artist_listened"
                | "daily_more"
                | "month_report"
                | "month_report_combined"
                | "month_recommend_sheet"
                | "year_report"
                | "favorite_categories"
                | "favorite_category_songs"
        ) {
            return Ok(None);
        }
        if req.protocol.is_some() {
            return Err(invalid());
        }
        let mut parameters = super::discovery::parameters(req)?;
        let date = match req.uri.as_str() {
            "month_report" | "month_report_combined" => Some(("month", 6)),
            "month_recommend_sheet" => Some(("ym", 4)),
            "year_report" => Some(("year", 4)),
            _ => None,
        };
        if let Some((key, width)) = date {
            let field = parameters[&req.uri].get_mut(key).ok_or_else(invalid)?;
            if let Some(n) = field.as_u64() {
                *field = Value::String(n.to_string());
            }
            let digits = field.as_str().ok_or_else(invalid)?;
            if digits.len() != width
                || !digits.bytes().all(|b| b.is_ascii_digit())
                || (key != "ym" && digits.starts_with('0'))
                || (key != "year" && !matches!(digits[width - 2..].parse::<u8>(), Ok(1..=12)))
            {
                return Err(invalid());
            }
        }
        let op: Self = serde_json::from_value(parameters).map_err(|_| invalid())?;
        let (limit, position) = match &op {
            Self::ArtistMemory { limit, .. } => (*limit, 0),
            Self::ArtistListened { page, limit, .. } => (
                *limit,
                page.unwrap_or(1)
                    .checked_sub(1)
                    .and_then(|p| p.checked_mul(limit.unwrap_or(50)))
                    .ok_or_else(invalid)?,
            ),
            Self::FavoriteCategorySongs {
                name,
                limit,
                offset,
                ..
            } => {
                if name.trim().is_empty() || name.len() > 512 || name.chars().any(char::is_control)
                {
                    return Err(invalid());
                }
                (*limit, offset.unwrap_or_default())
            }
            _ => (None, 0),
        };
        if !(1..=100).contains(&limit.unwrap_or(50))
            || position.checked_add(limit.unwrap_or(50)).is_none()
        {
            return Err(invalid());
        }
        Ok(Some(op))
    }

    pub(crate) fn concept_only(&self) -> bool {
        matches!(
            self,
            Self::FavoriteCategories { .. } | Self::FavoriteCategorySongs { .. }
        )
    }

    fn path(&self) -> &'static str {
        match self {
            Self::ArtistMemory { .. } => "/lstatistics2/v1/singer_memory",
            Self::ArtistListened { .. } => "/lstatistics2/v1/singer_memory/listened",
            Self::DailyMore {} => "/everyday/api/v1/more",
            Self::MonthReport { .. } | Self::MonthReportCombined { .. } => {
                "/lstatistics2/v1/month_report"
            }
            Self::MonthRecommendSheet { .. } => {
                "/inventory2018/v1/user_monthly/get_recommend_song_sheet_v2"
            }
            Self::YearReport { .. } => "/inventory2018/v1/user_year/get_data",
            Self::FavoriteCategories { .. } => "/recentcollect/classification_youth/v1/get_version",
            Self::FavoriteCategorySongs { .. } => {
                "/recentcollect/classification_youth/v1/get_songs"
            }
        }
    }
}

fn invalid() -> TuneWeaveError {
    TuneWeaveError::invalid_request("Invalid KuGou account discovery parameters")
        .with_platform(Platform::Kugou)
}

impl KugouClient {
    pub(crate) async fn personal_discovery(
        &self,
        op: &Personal,
        session: &NativeSession,
    ) -> Result<Value> {
        if !session.valid() || (op.concept_only() && session.client != KugouLoginClient::Concept) {
            return Err(invalid());
        }
        let response = self.personal_request(op, session).await?;
        if let Personal::MonthReportCombined { month } = op {
            let sheet = Personal::MonthRecommendSheet {
                ym: month.get(2..).ok_or_else(invalid)?.to_owned(),
            };
            let recommendations = self.personal_request(&sheet, session).await?;
            return Ok(json!({"status": 1, "data": {
                "month_report": response["data"],
                "recommend_sheet": recommendations["data"],
            }}));
        }
        Ok(response)
    }

    async fn personal_request(&self, op: &Personal, session: &NativeSession) -> Result<Value> {
        let path = op.path();
        let target = format!("https://gateway.kugou.com{path}");
        #[cfg(test)]
        let target = self
            .login_test_origin
            .as_ref()
            .map(|o| o.join(path).unwrap().to_string())
            .unwrap_or(target);
        let mut query = BTreeMap::from([
            ("appid", session.client.appid().to_string()),
            ("clientver", session.client.clientver().to_string()),
            ("mid", session.device.mid.clone()),
            ("dfid", session.device.dfid().to_owned()),
            ("uuid", "-".into()),
            ("clienttime", unix_seconds_now().to_string()),
        ]);
        let uid = session.user_id.parse::<u64>().map_err(|_| invalid())?;
        if !op.concept_only() {
            query.insert("userid", session.user_id.clone());
            query.insert("token", session.token.clone());
        }
        let mut body = Vec::new();
        let request = match op {
            Personal::ArtistMemory { id, limit } | Personal::ArtistListened { id, limit, .. } => {
                query.insert("singer_id", id.to_string());
                query.insert("page_size", limit.unwrap_or(50).to_string());
                if let Personal::ArtistListened { page, .. } = op {
                    query.insert("page", page.unwrap_or(1).to_string());
                }
                self.http.get(target)
            }
            Personal::MonthReport { month } | Personal::MonthReportCombined { month } => {
                query.insert("month", month.clone());
                self.http.get(target)
            }
            Personal::MonthRecommendSheet { ym } => {
                query.insert("ym", ym.clone());
                self.http.get(target)
            }
            Personal::YearReport { year } => {
                query.insert("biz", format!("v{year}"));
                query.insert("kugouid", session.user_id.clone());
                query.insert("clienttoken", session.token.clone());
                query.insert("key", String::new());
                self.http.get(target)
            }
            Personal::DailyMore {} => {
                body = br#"{"platform":"ios"}"#.to_vec();
                self.http
                    .post(target)
                    .header("x-router", "everydayrec.service.kugou.com")
            }
            Personal::FavoriteCategories { total_ver } => {
                body = json!({
                    "userid": uid, "token": session.token,
                    "total_ver": total_ver.unwrap_or_default()
                })
                .to_string()
                .into_bytes();
                self.http.post(target).header("kg-thash", "1cd1f27")
            }
            Personal::FavoriteCategorySongs {
                cid,
                name,
                offset,
                limit,
            } => {
                body = json!({
                    "userId": uid, "token": session.token, "cid": cid, "name": name,
                    "offset": offset.unwrap_or_default(), "pagesize": limit.unwrap_or(50)
                })
                .to_string()
                .into_bytes();
                self.http.post(target).header("kg-thash", "4d254e0")
            }
        };
        let request = if op.concept_only() {
            request
                .header("kg-rec", "1")
                .header("kg-rc", "1")
                .header("kg-fake", &session.user_id)
                .header("kg-rfb", "0")
        } else {
            request
        };
        let signature = if session.client == KugouLoginClient::Concept {
            crate::signing::concept_signature(&query, &body)
        } else {
            crate::signing::android_signature(&query, &body)
        };
        query.insert("signature", signature);
        let request = if body.is_empty() {
            request
        } else {
            request.body(body)
        };
        let started = Instant::now();
        let mut status = None;
        let result = async {
            let response = request
                .query(&query)
                .header(CONTENT_TYPE, "application/json;charset=utf-8")
                .header("user-agent", ANDROID_USER_AGENT)
                .send()
                .await
                .map_err(crate::account::network_error)?;
            status = Some(response.status());
            // The monthly sheet gateway labels JSON as text/html. Keep the
            // same bounded read and JSON-only parser for both MIME types.
            let types: &[&str] = if matches!(op, Personal::MonthRecommendSheet { .. }) {
                &["application/json", "text/html"]
            } else {
                &["application/json"]
            };
            let bytes = crate::account::read_response_with_types(
                response,
                MAX_API_RESPONSE_BYTES as usize,
                types,
            )
            .await?;
            parse_personal(&bytes, session, op)
        }
        .await;
        self.log_upstream_request(
            "account_discovery",
            "gateway.kugou.com",
            path,
            status,
            started,
            0,
            false,
            &result,
        );
        result
    }
}

fn parse_personal(bytes: &[u8], session: &NativeSession, op: &Personal) -> Result<Value> {
    let malformed = || kugou_upstream_error("Invalid KuGou account discovery response");
    let response: Value = serde_json::from_slice(bytes).map_err(|_| malformed())?;
    let report = matches!(
        op,
        Personal::MonthReport { .. }
            | Personal::MonthReportCombined { .. }
            | Personal::MonthRecommendSheet { .. }
            | Personal::YearReport { .. }
    );
    let mut code = None;
    for value in ["errcode", "error_code", "err_code"]
        .iter()
        .filter_map(|k| response.get(k))
    {
        if let Some(n) = value.as_i64().or_else(|| value.as_str()?.parse().ok()) {
            code = Some(n);
            if n != 0 {
                break;
            }
        } else if report {
            return Err(malformed());
        }
    }
    // Some report endpoints return an explicit business code without status.
    let status = match response.get("status") {
        Some(value) => value.as_i64().ok_or_else(malformed)?,
        None if report => i64::from(code.ok_or_else(malformed)? == 0),
        None => return Err(malformed()),
    };
    let code = code.unwrap_or_default();
    if status != 1 || code != 0 {
        let message = ["errmsg", "err_msg", "error", "msg"]
            .iter()
            .filter_map(|key| response.get(key))
            .filter(|v| !sensitive(v, session))
            .find_map(Value::as_str)
            .unwrap_or_default();
        let mut error =
            kugou_business_error("KuGou account discovery failed", status, code, message);
        if matches!(
            op,
            Personal::MonthReport { .. } | Personal::MonthReportCombined { .. }
        ) && code == 30000
            && message.trim() == "没有数据"
        {
            error.code = ErrorCode::ResourceNotFound;
            error.message = "KuGou has no listening report for this month".into();
            error.retryable = false;
        }
        return Err(error);
    }
    let data = response
        .get("data")
        .filter(|d| d.is_object() || d.is_array())
        .ok_or_else(malformed)?;
    if op.concept_only() && data.get("downgrade").is_some_and(|v| v != 0 && v != "0") {
        return Err(kugou_upstream_error(
            "KuGou classification is temporarily unavailable",
        ));
    }
    validate_owner(data, session)?;
    if report {
        for pointer in ["/user_info", "/year_data", "/year_data/user_info"] {
            if let Some(owner) = data.pointer(pointer) {
                validate_owner(owner, session)?;
            }
        }
    }
    if sensitive(data, session) {
        return Err(malformed());
    }
    Ok(json!({"status":status,"data":data}))
}

fn validate_owner(data: &Value, session: &NativeSession) -> Result<()> {
    let malformed = || kugou_upstream_error("Invalid KuGou account discovery response");
    for owner in ["userid", "userId", "user_id"]
        .iter()
        .filter_map(|k| data.get(k))
    {
        let id = super::dto::Number::try_from(owner.clone()).map_err(|_| malformed())?;
        if id.0.to_string() != session.user_id {
            return Err(malformed());
        }
    }
    Ok(())
}

fn sensitive(value: &Value, session: &NativeSession) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, v)| {
            let k = key.to_ascii_lowercase();
            k.contains("token")
                || k.contains("cookie")
                || matches!(k.as_str(), "authorization" | "dfid" | "mid" | "signature")
                || sensitive(v, session)
        }),
        Value::Array(list) => list.iter().any(|v| sensitive(v, session)),
        Value::String(s) => [
            Some(session.token.as_str()),
            session.vip_token.as_deref(),
            session.t1.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|secret| s.contains(secret)),
        _ => false,
    }
}
