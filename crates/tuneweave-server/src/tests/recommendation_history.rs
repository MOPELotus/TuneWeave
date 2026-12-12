use super::*;

async fn get_response(app: &Router, path: &str) -> (StatusCode, HeaderMap, Value) {
    let response = app
        .clone()
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let json = serde_json::from_slice(&to_bytes(body, 10_000).await.unwrap()).unwrap();
    (parts.status, parts.headers, json)
}

#[tokio::test]
async fn history_routes_keep_default_named_and_caller_sources_private() {
    let app = test_app_with_provider();
    let dates = "/v1/recommendations/tracks/history/dates";
    for (suffix, date) in [("", "2026-12-02"), ("?account=listener", "2026-12-01")] {
        let (status, headers, body) = get_response(&app, &format!("{dates}{suffix}")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(body["data"]["dates"], json!([date]));
    }
    let credential = netease_caller_credential();
    let (status, body) =
        caller_json_request(app.clone(), Method::GET, dates, None, &credential).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["dates"], json!(["2026-12-02"]));
    assert!(body["meta"].get("account").is_none());
    let (status, _) = caller_json_request(
        app.clone(),
        Method::GET,
        &format!("{dates}?account=listener"),
        None,
        &credential,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let detail =
        "/v1/recommendations/tracks/history?date=2026-12-01&limit=5&offset=0&account=listener";
    let (status, headers, body) = get_response(&app, detail).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(body["data"][0]["name"], "2026-12-01");
    assert_eq!(body["data"][0]["extensions"]["account"], "listener");
    assert_eq!(body["meta"]["pagination"]["limit"], 5);
    let caller_detail = "/v1/recommendations/tracks/history?date=2026-12-01";
    let (status, body) =
        caller_json_request(app, Method::GET, caller_detail, None, &credential).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["meta"].get("account").is_none());
    assert_eq!(body["data"][0]["extensions"]["account"], "default");
}

#[tokio::test]
async fn history_routes_reject_bad_dates_windows_and_missing_sessions_without_cache() {
    let mut registry = ProviderRegistry::new();
    registry
        .register(
            tuneweave_provider_netease::NeteaseProvider::new(
                tuneweave_provider_netease::NeteaseConfig::default(),
            )
            .unwrap(),
        )
        .unwrap();
    let app = build_router(AppState::new(registry, Platform::Netease));
    for (path, expected) in [
        (
            "/v1/recommendations/tracks/history/dates",
            StatusCode::UNAUTHORIZED,
        ),
        (
            "/v1/recommendations/tracks/history?date=2026-12-01",
            StatusCode::UNAUTHORIZED,
        ),
        (
            "/v1/recommendations/tracks/history",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/v1/recommendations/tracks/history?date=2023-02-29",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/v1/recommendations/tracks/history?date=2024-02-29&limit=0",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/v1/recommendations/tracks/history?date=2024-02-29&limit=101",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/v1/recommendations/tracks/history?date=2024-02-29&offset=4294967295",
            StatusCode::BAD_REQUEST,
        ),
        (
            "/v1/recommendations/tracks/history/dates?date=2024-02-29",
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (status, headers, _) = get_response(&app, path).await;
        assert_eq!(status, expected, "{path}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    }
}
