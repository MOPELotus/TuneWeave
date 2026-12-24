use super::library::tests::store_account;
use super::session::tests::{exchange, profile, read, reply, server};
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
