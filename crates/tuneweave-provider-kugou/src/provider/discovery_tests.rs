use super::library::tests::store_account;
use super::session::tests::{exchange, profile, raw, read, reply, server};
use super::*;
use tuneweave_core::PlatformApiRequest;

fn input(op: &str, data: serde_json::Value) -> PlatformApiRequest {
    PlatformApiRequest {
        uri: op.into(),
        data,
        protocol: None,
        account: Some("A".into()),
    }
}

#[tokio::test]
async fn personal_queries_validate_before_login_and_require_explicit_account() {
    let mut f = server(vec![]).await;
    let store = store_account(&mut f.provider);
    let mut missing = input("daily_more", json!({}));
    missing.account = None;
    for request in [
        missing,
        input("artist_listened", json!({"id":2,"page":0})),
        input("artist_memory", json!({"id":2,"token":"no"})),
        input("month_report", json!({"month":"202600"})),
        input("month_report_combined", json!({"month":202613})),
        input("month_recommend_sheet", json!({"ym":"２７０１"})),
        input("year_report", json!({"year":"v2026"})),
        input("year_report", json!({"year":2026,"clienttoken":"no"})),
        input("year_report", json!({})),
        input("favorite_categories", json!({})),
        input(
            "favorite_category_songs",
            json!({"cid":1,"name":" ","limit":0}),
        ),
    ] {
        assert!(f.provider.platform_api(&request).await.is_err());
    }
    assert!(f.requests.await.unwrap().is_empty());
    assert_eq!(read(&store, "A").native().session.token, "original");
}

#[tokio::test]
async fn account_queries_send_only_the_selected_profile_and_page() {
    for (op, data, path) in [
        (
            "artist_memory",
            json!({"id":"3520"}),
            "/lstatistics2/v1/singer_memory",
        ),
        (
            "artist_listened",
            json!({"id":3520,"page":3,"limit":8}),
            "/lstatistics2/v1/singer_memory/listened",
        ),
        ("daily_more", json!({}), "/everyday/api/v1/more"),
        (
            "month_report",
            json!({"month":"202612"}),
            "/lstatistics2/v1/month_report",
        ),
        (
            "month_recommend_sheet",
            json!({"ym":"0901"}),
            "/inventory2018/v1/user_monthly/get_recommend_song_sheet_v2",
        ),
        (
            "year_report",
            json!({"year":2026}),
            "/inventory2018/v1/user_year/get_data",
        ),
        (
            "favorite_categories",
            json!({"total_ver":12}),
            "/recentcollect/classification_youth/v1/get_version",
        ),
        (
            "favorite_category_songs",
            json!({"cid":"3","name":"收藏","offset":30,"limit":8}),
            "/recentcollect/classification_youth/v1/get_songs",
        ),
    ] {
        for caller in [false, true] {
            let mut f = server(vec![
                exchange("111", "rotated").into(),
                profile("111").into(),
                reply(json!({"userid":111,"songs":[],"has_more":0})).into(),
            ])
            .await;
            let store = store_account(&mut f.provider);
            let concept = op.starts_with("favorite");
            if concept {
                let mut native = read(&store, "A").native().session.clone();
                native.client = crate::KugouLoginClient::Concept;
                store
                    .put(
                        &KugouCredential::verified(native)
                            .unwrap()
                            .stored("A")
                            .unwrap(),
                    )
                    .unwrap();
            }
            let saved = read(&store, "A");
            let other = read(&store, "B");
            let mut req = input(op, data.clone());
            let provider = if caller {
                req.account = None;
                f.provider.caller_scope(&saved.caller().unwrap()).unwrap()
            } else {
                f.provider
            };
            let response = provider.platform_api(&req).await.unwrap();
            assert_eq!(response["data"]["has_more"], 0);
            assert_eq!(read(&store, "B"), other);
            if caller {
                assert_eq!(read(&store, "A"), saved);
                assert!(provider.take_response_credential().unwrap().is_some());
            } else {
                assert_eq!(read(&store, "A").native().session.token, "rotated");
            }
            let requests = f.requests.await.unwrap();
            let wire = &requests[2];
            assert!(wire.contains(&format!(" {path}?")));
            assert!(wire.contains("rotated"));
            assert!(!wire.contains("original"));
            if concept {
                assert!(!wire.lines().next().unwrap().contains("token="));
                let body: serde_json::Value =
                    serde_json::from_str(wire.split_once("\r\n\r\n").unwrap().1).unwrap();
                if op == "favorite_categories" {
                    assert_eq!(body["total_ver"], 12);
                } else {
                    assert_eq!(body["offset"], 30);
                    assert_eq!(body["pagesize"], 8);
                    assert_eq!(body["userId"], 111);
                }
            } else if op == "artist_listened" {
                assert!(wire.contains("page=3") && wire.contains("page_size=8"));
            } else if op == "month_report" {
                assert!(wire.contains("month=202612"));
            } else if op == "month_recommend_sheet" {
                assert!(wire.contains("ym=0901"));
            } else if op == "year_report" {
                for expected in [
                    "biz=v2026",
                    "clienttoken=rotated",
                    "kugouid=111",
                    "key=&",
                    "userid=111",
                ] {
                    assert!(wire.contains(expected));
                }
            } else if op == "daily_more" {
                assert!(wire.contains("everydayrec.service.kugou.com"));
            }
        }
    }
}

#[tokio::test]
async fn account_discovery_rejects_foreign_or_sensitive_pages() {
    for data in [
        json!({"userid":222}),
        json!({"items":[{"token":"secret"}]}),
        json!({"value":"session=rotated"}),
    ] {
        let mut f = server(vec![
            exchange("111", "rotated").into(),
            profile("111").into(),
            reply(data).into(),
        ])
        .await;
        store_account(&mut f.provider);
        let failure = f
            .provider
            .platform_api(&input("daily_more", json!({})))
            .await
            .unwrap_err();
        assert!(!failure.to_string().contains("rotated"));
        assert_eq!(f.requests.await.unwrap().len(), 3);
    }
}

#[tokio::test]
async fn combined_month_report_shares_login_and_preserves_both_datasets() {
    let mut f = server(vec![
        exchange("111", "rotated").into(),
        profile("111").into(),
        raw(json!({"errcode":0,"data":{"rank_style":[3,2]}})).into(),
        raw(json!({"err_code":0,"data":{"list":[]}}))
            .replace("application/json", "text/html;charset=utf-8")
            .into(),
    ])
    .await;
    store_account(&mut f.provider);
    let result = f
        .provider
        .platform_api(&input("month_report_combined", json!({"month":202611})))
        .await
        .unwrap();
    assert_eq!(
        result,
        json!({"status":1,"data":{"month_report":{"rank_style":[3,2]},"recommend_sheet":{"list":[]}}})
    );
    let requests = f.requests.await.unwrap();
    assert_eq!(requests.len(), 4);
    assert!(requests[2].contains("month=202611"));
    assert!(requests[3].contains("ym=2611"));
    assert!(
        requests[2..]
            .iter()
            .all(|wire| wire.contains("token=rotated"))
    );
}

#[tokio::test]
async fn combined_month_report_propagates_sheet_failure_without_partial_data() {
    let mut f = server(vec![
        exchange("111", "rotated").into(),
        profile("111").into(),
        reply(json!({"private":"history"})).into(),
        raw(json!({"err_code":17,"err_msg":"report unavailable"})).into(),
    ])
    .await;
    store_account(&mut f.provider);
    let err = f
        .provider
        .platform_api(&input("month_report_combined", json!({"month":202611})))
        .await
        .unwrap_err();
    assert_eq!(err.details["platform_code"], 17);
    assert_eq!(err.details["platform_message"], "report unavailable");
    assert!(!err.details.to_string().contains("history"));
    assert_eq!(f.requests.await.unwrap().len(), 4);
}

#[tokio::test]
async fn year_report_rejects_unconfirmed_success_and_foreign_owner() {
    for body in [
        json!({"data":{"year_data":{}}}),
        json!({"err_code":0,"data":{"year_data":{"user_info":{"userid":222}}}}),
        json!({"status":1,"data":{"year_data":{"clienttoken":"rotated"}}}),
    ] {
        let mut f = server(vec![
            exchange("111", "rotated").into(),
            profile("111").into(),
            raw(body).into(),
        ])
        .await;
        store_account(&mut f.provider);
        let err = f
            .provider
            .platform_api(&input("year_report", json!({"year":"2026"})))
            .await
            .unwrap_err();
        assert!(!err.details.to_string().contains("rotated"));
        assert_eq!(f.requests.await.unwrap().len(), 3);
    }
}

#[tokio::test]
async fn missing_month_report_keeps_the_business_reason() {
    for (msg, code) in [
        ("没有数据", ErrorCode::ResourceNotFound),
        ("服务异常", ErrorCode::UpstreamError),
    ] {
        let mut f = server(vec![
            exchange("111", "rotated").into(),
            profile("111").into(),
            raw(json!({"errcode":30000,"errmsg":msg})).into(),
        ])
        .await;
        store_account(&mut f.provider);
        let err = f
            .provider
            .platform_api(&input("month_report", json!({"month":"202611"})))
            .await
            .unwrap_err();
        assert_eq!(err.code, code);
        assert_eq!(err.details["platform_code"], 30000);
        assert_eq!(err.details["platform_message"], msg);
        assert_eq!(f.requests.await.unwrap().len(), 3);
    }
}
