use super::*;
use tuneweave_core::{RecommendationHistoryDates, RecommendationHistoryRequest};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DatesParams {
    platform: Option<String>,
    account: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TracksParams {
    platform: Option<String>,
    account: Option<String>,
    date: String,
    limit: Option<u32>,
    offset: Option<u32>,
}

fn access(
    state: &AppState,
    headers: &HeaderMap,
    platform: Option<&str>,
    account: Option<&str>,
) -> Result<(ProviderAccess, bool), ApiError> {
    let platform = platform.map_or(Ok(Platform::Netease), parse_platform_parameter)?;
    let credentials = CallerCredentialSet::from_headers(headers, state)?;
    let access =
        credentials.select_provider(state, platform, account, AccountSelection::Default)?;
    Ok((access, credentials.credentials.contains_key(&platform)))
}

pub(super) async fn dates(
    State(state): State<AppState>,
    headers: HeaderMap,
    params: Result<Query<DatesParams>, QueryRejection>,
) -> Result<Json<ApiResponse<RecommendationHistoryDates>>, ApiError> {
    caller_scope::mark_sensitive();
    let params = query_params(params)?;
    let (access, caller_managed) = access(
        &state,
        &headers,
        params.platform.as_deref(),
        params.account.as_deref(),
    )?;
    let platform = access.provider.platform();
    let result = access
        .provider
        .recommendation_history_dates(Some(access.required_account()))
        .await;
    let (value, update) =
        finish_account_operation(access.provider.as_ref(), platform, caller_managed, result)?;
    Ok(Json(
        access
            .response(value, platform)
            .with_caller_credential(update),
    ))
}

pub(super) async fn tracks(
    State(state): State<AppState>,
    headers: HeaderMap,
    params: Result<Query<TracksParams>, QueryRejection>,
) -> Result<Json<ApiResponse<Vec<Track>>>, ApiError> {
    caller_scope::mark_sensitive();
    let params = query_params(params)?;
    let mut request = RecommendationHistoryRequest {
        date: params.date,
        account: params.account.clone(),
        limit: params.limit.unwrap_or(30),
        offset: params.offset.unwrap_or(0),
    };
    request.validate()?;
    let (access, caller_managed) = access(
        &state,
        &headers,
        params.platform.as_deref(),
        params.account.as_deref(),
    )?;
    request.account = Some(access.required_account().to_owned());
    let platform = access.provider.platform();
    let result = access
        .provider
        .recommendation_history_tracks(&request)
        .await;
    let (page, update) =
        finish_account_operation(access.provider.as_ref(), platform, caller_managed, result)?;
    Ok(Json(
        access
            .response(page.items, platform)
            .with_pagination(page.pagination)
            .with_caller_credential(update),
    ))
}
