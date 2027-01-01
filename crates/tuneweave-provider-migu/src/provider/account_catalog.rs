use super::account_read::Read;
use super::*;
use serde_json::Value;

impl MiguProvider {
    pub(super) async fn read_account_catalog(
        &self,
        account: Option<&str>,
        cloud_start: Option<u32>,
    ) -> Result<Value> {
        let mut read = Read::new(self, account)?;
        let result = async {
            read.start().await?;
            let reply = self
                .client
                .account_catalog(read.current.token(), read.current.user_id(), cloud_start)
                .await;
            let mut data = read.accept(reply).await??;
            sanitize_catalog(&mut data, &read.secrets)?;
            Ok(data)
        }
        .await;
        read.finish(result)
    }
}

// These endpoints expose platform-specific metadata. Omit transport secrets
// even in nested records, and reject echoes of any token observed during rotation.
fn sanitize_catalog(value: &mut Value, secrets: &[String]) -> Result<()> {
    let check = |text: &str| {
        if secrets.iter().any(|s| !s.is_empty() && text.contains(s))
            || (text.contains('%')
                && url::form_urlencoded::parse(text.as_bytes()).any(|(k, v)| {
                    secrets
                        .iter()
                        .any(|s| !s.is_empty() && (k.contains(s) || v.contains(s)))
                }))
        {
            return Err(migu_upstream_error(
                "Migu account catalog exposed session data",
            ));
        }
        Ok(())
    };
    match value {
        Value::String(text) => check(text)?,
        Value::Array(rows) => {
            for row in rows {
                sanitize_catalog(row, secrets)?;
            }
        }
        Value::Object(fields) => {
            fields.retain(|key, _| {
                let key = key.to_ascii_lowercase().replace(['-', '_'], "");
                ![
                    "token",
                    "session",
                    "cookie",
                    "authorization",
                    "password",
                    "deviceid",
                    "signature",
                    "msisdn",
                    "phonenumber",
                ]
                .iter()
                .any(|secret| key.contains(secret))
                    && !matches!(key.as_str(), "ce" | "sign" | "auth" | "sid")
            });
            for (key, item) in fields {
                check(key)?;
                sanitize_catalog(item, secrets)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        credential::MiguCredential,
        provider::{
            catalog::tests::server,
            session::tests::{Store, profile, read, stored},
        },
    };
    use tuneweave_core::ErrorCode;

    fn response(data: Value) -> String {
        let body = json!({"code":"000000","data":data}).to_string();
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\npacmtoken: rotated-token\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn catalogs_use_pacm_verify_rotation_and_keep_order() {
        for start in [None, Some(0), Some(37)] {
            let data = if start.is_some() {
                json!({"list":[{"id":2},{"id":1}],"hasNext":true})
            } else {
                json!({"refreshTips":"0","playLists":[],"recommendFlag":"2"})
            };
            let (mut provider, requests) = server(vec![
                profile("111", "pacmtoken: profile-token\r\n"),
                response(data.clone()),
                profile("111", "pacmtoken: final-token\r\n"),
            ])
            .await;
            let store = Arc::new(Store::default());
            let credential =
                MiguCredential::verified("111".into(), "initial-token".into()).unwrap();
            store.put(&stored("A", &credential)).unwrap();
            provider.credential_store = Some(store.clone());
            let result = match start {
                Some(start) => provider.migu_cloud_list(Some("A"), start).await,
                None => provider.migu_curated_playlists(Some("A")).await,
            }
            .unwrap();
            assert_eq!(result, data);
            assert_eq!(read(&store, "A").token(), "final-token");
            let requests = requests.await.unwrap();
            assert!(requests[2].contains("pacmtoken: rotated-token\r\n"));
            let request = &requests[1];
            assert!(request.contains("cookie: pacmtoken=profile-token\r\n"));
            assert!(!request.contains("\r\ntoken:"));
            assert!(request.contains("channel: 0146931\r\n"));
            if let Some(start) = start {
                assert!(request.starts_with(&format!(
                    "GET /MIGUM3.0/user/cloud/music/list/v2.0?start={start}&type=0 HTTP/"
                )));
                for header in [
                    "signversion: V005",
                    "ce: ",
                    "sign: ",
                    "timestamp: ",
                    "version: 7.41.13",
                ] {
                    assert!(request.contains(header));
                }
            } else {
                assert!(
                    request.starts_with("GET /bmw/playlist-square/curated-playlist/v1.0 HTTP/")
                );
                assert!(!request.contains("signversion:"));
            }
        }
    }

    #[tokio::test]
    async fn catalogs_require_an_account_and_block_rotated_token_echoes() {
        let (provider, _) = server(vec![]).await;
        assert_eq!(
            provider
                .migu_curated_playlists(None)
                .await
                .unwrap_err()
                .code,
            ErrorCode::AuthenticationRequired
        );
        for echo in ["rotated-token", "https://example.test/?id=rotated%2Dtoken"] {
            let (provider, _) = server(vec![
                profile("111", "pacmtoken: profile-token\r\n"),
                response(json!({"list":[{"name":echo}]})),
                profile("111", "pacmtoken: final-token\r\n"),
            ])
            .await;
            let credential =
                MiguCredential::verified("111".into(), "initial-token".into()).unwrap();
            let provider = provider
                .caller_scope(&credential.caller().unwrap())
                .unwrap();
            let failure = provider.migu_cloud_list(None, 0).await.unwrap_err();
            assert_eq!(failure.code, ErrorCode::UpstreamError);
            assert!(!failure.message.contains("rotated-token"));
        }
    }

    #[tokio::test]
    async fn catalogs_reject_another_user_before_returning_private_data() {
        let (provider, requests) = server(vec![
            profile("111", "pacmtoken: profile-token\r\n"),
            response(json!({"userId":"222","list":[{"name":"private-row"}]})),
        ])
        .await;
        let credential = MiguCredential::verified("111".into(), "initial-token".into()).unwrap();
        let provider = provider
            .caller_scope(&credential.caller().unwrap())
            .unwrap();
        let failure = provider.migu_cloud_list(None, 1).await.unwrap_err();
        assert_eq!(failure.code, ErrorCode::AuthenticationRequired);
        assert!(!failure.message.contains("private-row"));
        assert_eq!(requests.await.unwrap().len(), 2);
    }

    #[test]
    fn catalogs_strip_nested_credential_fields() {
        let mut value = json!({"list":[{"pacmToken":"secret","set-cookie":"cookie","sessionId":"123","name":"one"}]});
        sanitize_catalog(&mut value, &[]).unwrap();
        assert_eq!(value, json!({"list":[{"name":"one"}]}));
    }
}
