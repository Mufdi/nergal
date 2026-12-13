use super::*;
use std::time::Duration;

#[tokio::test]
async fn firing_the_source_completes_the_token() {
    let (source, mut token) = channel();

    source.cancel();

    tokio::time::timeout(Duration::from_secs(1), token.cancelled())
        .await
        .expect("the token completes once the source fires");
}

#[tokio::test]
async fn a_token_completes_when_the_source_fires_while_it_waits() {
    let (source, mut token) = channel();
    let waiting = tokio::spawn(async move {
        token.cancelled().await;
    });

    tokio::time::sleep(Duration::from_millis(10)).await;
    source.cancel();

    tokio::time::timeout(Duration::from_secs(1), waiting)
        .await
        .expect("the waiting token completes")
        .unwrap();
}

#[tokio::test]
async fn a_never_token_does_not_complete() {
    let mut token = CancelToken::never();

    let result = tokio::time::timeout(Duration::from_millis(50), token.cancelled()).await;

    assert!(result.is_err());
}
