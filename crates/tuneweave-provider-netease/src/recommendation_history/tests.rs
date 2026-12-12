use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[test]
fn history_dates_preserve_labels_order_and_ignore_unrelated_private_fields() {
    let dates = parse_history_dates(
        &json!({"data":{"dates":["2024-02-29","2024-02-28","2024-02-29"],"token":"private"}}),
    )
    .unwrap();
    assert_eq!(dates.dates, ["2024-02-29", "2024-02-28"]);
    for body in [
        json!({}),
        json!({"data":{"dates":null}}),
        json!({"data":{"dates":["2023-02-29"]}}),
    ] {
        assert_eq!(
            parse_history_dates(&body).unwrap_err().code,
            ErrorCode::UpstreamError
        );
    }
    assert!(
        parse_history_dates(&json!({"data":{"dates":[]}}))
            .unwrap()
            .dates
            .is_empty()
    );
}

#[test]
fn history_tracks_validate_full_response_before_slicing_and_keep_duplicates() {
    let request = RecommendationHistoryRequest {
        date: "2024-02-29".into(),
        account: None,
        limit: 1,
        offset: 1,
    };
    let page = parse_history_tracks(json!({"data":{"songs":[{"id":7,"name":"one"},{"id":7,"name":"again"},{"id":8,"name":"three"}],"token":"private"}}), &request).unwrap();
    assert_eq!(page.items[0].name, "again");
    assert_eq!(
        page.items[0].extensions["recommendation_date"],
        "2024-02-29"
    );
    assert_eq!(page.pagination.total, Some(3));
    assert!(page.pagination.has_more);
    assert!(parse_history_tracks(json!({"data":{}}), &request).is_err());
    assert!(
        parse_history_tracks(
            json!({"data":{"songs":[{"id":7,"name":"okay"},null]}}),
            &request
        )
        .is_err()
    );
}

#[test]
fn history_calendar_dates_and_windows_are_strict() {
    for date in ["2024-02-29", "2000-02-29", "2026-12-12"] {
        RecommendationHistoryRequest::validate_date(date).unwrap();
    }
    for date in [
        "1900-02-29",
        "2023-02-29",
        "2024-13-01",
        "0000-01-01",
        "2024-1-01",
        "2024-01-01T00:00:00Z",
        "../../secret",
        "",
    ] {
        assert!(
            RecommendationHistoryRequest::validate_date(date).is_err(),
            "{date}"
        );
    }
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
    let mut bytes = Vec::new();
    loop {
        let mut buffer = [0; 2048];
        let n = socket.read(&mut buffer).await.unwrap();
        assert!(n > 0);
        bytes.extend_from_slice(&buffer[..n]);
        if let Some(end) = bytes.windows(4).position(|x| x == b"\r\n\r\n") {
            let headers = std::str::from_utf8(&bytes[..end]).unwrap();
            let len = headers
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            if bytes.len() >= end + 4 + len {
                return String::from_utf8(bytes).unwrap();
            }
        }
    }
}

#[tokio::test]
async fn history_uses_selected_session_paths_and_preserves_upstream_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for (path, body) in [
            (
                "/weapi/discovery/recommend/songs/history/recent",
                json!({"code":200,"data":{"dates":["2026-12-01"]}}),
            ),
            (
                "/weapi/discovery/recommend/songs/history/detail",
                json!({"code":403,"message":"history unavailable"}),
            ),
        ] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let request = read_request(&mut socket).await;
            assert!(request.starts_with(&format!("POST {path} ")));
            assert!(request.contains("MUSIC_U=selected"));
            assert!(!request.contains("default-secret"));
            let text = body.to_string();
            socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                        text.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
        }
    });
    let provider = NeteaseProvider::new(NeteaseConfig {
        web_base_url: endpoint,
        cookie: Some("MUSIC_U=default-secret".into()),
        ..NeteaseConfig::default()
    })
    .unwrap();
    provider
        .install_session_in_memory("selected".into(), "MUSIC_U=selected".into())
        .unwrap();
    assert_eq!(
        provider
            .recommendation_history_dates(Some("selected"))
            .await
            .unwrap()
            .dates,
        ["2026-12-01"]
    );
    let request = RecommendationHistoryRequest {
        date: "2026-12-01".into(),
        account: Some("selected".into()),
        limit: 30,
        offset: 0,
    };
    let error = provider
        .recommendation_history_tracks(&request)
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::PermissionDenied);
    assert!(error.message.contains("history unavailable"));
    server.await.unwrap();
}

#[tokio::test]
async fn history_late_failure_cannot_belong_to_replacement_session() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let (arrived_tx, arrived) = tokio::sync::oneshot::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        read_request(&mut socket).await;
        arrived_tx.send(()).unwrap();
        release_rx.await.unwrap();
        let body = r#"{"code":403,"message":"old failure"}"#;
        socket
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
    });
    let provider = Arc::new(
        NeteaseProvider::new(NeteaseConfig {
            web_base_url: endpoint,
            cookie: Some("MUSIC_U=old".into()),
            ..NeteaseConfig::default()
        })
        .unwrap(),
    );
    let running = provider.clone();
    let task = tokio::spawn(async move { running.recommendation_history_dates(None).await });
    arrived.await.unwrap();
    provider
        .install_session_in_memory("default".into(), "MUSIC_U=new".into())
        .unwrap();
    release.send(()).unwrap();
    assert_eq!(task.await.unwrap().unwrap_err().code, ErrorCode::Conflict);
    server.await.unwrap();
}

#[tokio::test]
async fn history_requires_authentication_and_rejects_invalid_dates_before_io() {
    let provider = NeteaseProvider::new(NeteaseConfig::default()).unwrap();
    assert_eq!(
        provider
            .recommendation_history_dates(None)
            .await
            .unwrap_err()
            .code,
        ErrorCode::AuthenticationRequired
    );
    let request = RecommendationHistoryRequest {
        date: "2024-02-30".into(),
        account: None,
        limit: 30,
        offset: 0,
    };
    assert_eq!(
        provider
            .recommendation_history_tracks(&request)
            .await
            .unwrap_err()
            .code,
        ErrorCode::InvalidRequest
    );
}
