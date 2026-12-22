#![cfg(any(feature = "boa", feature = "quickjs", feature = "v8"))]

use anyhow::Result;
use serde_json::json;

use fetchlet::{App, Backend, Body, Error, Module, http};

const SOURCE: &str = include_str!("fixtures/instances.js");

fn app(backend: Backend) -> fetchlet::Result<App> {
    App::builder(backend).module(Module::new(SOURCE)).build()
}

async fn isolation(mut a: App, mut b: App) -> Result<()> {
    assert_eq!(a.call_json("increment", &[]).await?, json!(1));
    assert_eq!(a.call_json("increment", &[]).await?, json!(2));
    assert_eq!(b.call_json("increment", &[]).await?, json!(1));
    assert_eq!(
        a.call_json("add", &[json!(20), json!(22)]).await?,
        json!(42)
    );
    assert!(a.call_json("toString", &[]).await.is_err());
    assert_eq!(
        a.call_json("add", &[json!(20), json!(22)]).await?,
        json!(42)
    );
    let response = a
        .fetch(
            http::Request::builder()
                .uri("https://fetchlet.test/")
                .method("POST")
                .body(Body::from(vec![0, 128, 255]))?,
        )
        .await?;
    assert_eq!(response.status(), 201);
    assert_eq!(response.headers().get_all("set-cookie").iter().count(), 2);
    assert_eq!(
        response.into_body().collect(1024).await?.as_ref(),
        &[0, 128, 255]
    );
    assert!(
        tokio::time::timeout(
            std::time::Duration::from_millis(10),
            b.call_json("never", &[])
        )
        .await
        .is_err()
    );
    assert!(matches!(
        b.call_json("add", &[json!(20), json!(22)]).await,
        Err(Error::InstanceRetired)
    ));
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn independent_instances() -> Result<()> {
    #[cfg(feature = "quickjs")]
    isolation(app(Backend::quickjs())?, app(Backend::quickjs())?).await?;
    #[cfg(feature = "boa")]
    isolation(app(Backend::boa())?, app(Backend::boa())?).await?;
    #[cfg(feature = "v8")]
    isolation(app(Backend::v8())?, app(Backend::v8())?).await?;
    Ok(())
}

async fn array_buffer_transfer(mut instance: App) -> Result<()> {
    assert_eq!(
        instance.call_json("transfer", &[]).await?,
        json!({
            "detached": [true, false],
            "sourceLength": 0,
            "shorter": [1, 2],
            "longer": [4, 0, 0],
            "again": "TypeError",
            "invalidThis": "TypeError",
        })
    );
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn every_engine_transfers_array_buffers() -> Result<()> {
    #[cfg(feature = "quickjs")]
    array_buffer_transfer(app(Backend::quickjs())?).await?;
    #[cfg(feature = "boa")]
    array_buffer_transfer(app(Backend::boa())?).await?;
    #[cfg(feature = "v8")]
    array_buffer_transfer(app(Backend::v8())?).await?;
    Ok(())
}
