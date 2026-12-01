use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_tolt::{Tolt, ToltConfig, ToltError, ToltServiceProvider};
use serde_json::{Value, json};

fn tolt() -> Tolt {
    Tolt::new(ToltConfig {
        api_key: "tok".into(),
        program_id: Some("prg_1".into()),
        ..ToltConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[test]
fn program_id_is_added_unless_set() {
    let tolt = tolt();
    assert_eq!(
        tolt.with_program(json!({})),
        json!({ "program_id": "prg_1" })
    );
    assert_eq!(
        tolt.with_program(json!({ "program_id": "other" })),
        json!({ "program_id": "other" })
    );
    assert_eq!(Tolt::default().with_program(json!({})), json!({}));
}

#[tokio::test]
async fn scopes_lists_and_partner_creates() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "data": [] }));
            let tolt = tolt();

            tolt.links().list(json!({})).await.unwrap();
            tolt.partners()
                .create(json!({ "email": "a@b.c" }))
                .await
                .unwrap();
            tolt.customers()
                .create(json!({ "email": "c@d.e" }))
                .await
                .unwrap();
            tolt.refund_transaction("t1").await.unwrap();

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.tolt.com/v1/links?program_id=prg_1"
            );
            assert_eq!(sent[0].header("authorization"), Some("Bearer tok"));
            let partner: Value = sent[1].json().unwrap();
            assert_eq!(partner["program_id"], "prg_1");
            let customer: Value = sent[2].json().unwrap();
            assert!(customer.get("program_id").is_none());
            assert_eq!(sent[3].method().as_str(), "PUT");
            assert!(sent[3].url().ends_with("/transactions/t1/refund"));
        })
        .await;
}

#[tokio::test]
async fn nested_error_messages() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(400)
                    .json(json!({ "error": { "message": "Invalid partner" } })),
            );
            let Err(ToltError::Api { status, message }) = tolt().partners().get("p1").await else {
                panic!("expected an API error");
            };
            assert_eq!((status, message.as_str()), (400, "Invalid partner"));
        })
        .await;
}

#[tokio::test]
async fn provider_reads_the_environment() {
    let mut env = Env::default();
    env.set(vec![("TOLT_PROGRAM_ID".into(), "env_prg".into())]);
    let app = Application::configure()
        .replace_env(env)
        .with_providers(|providers| {
            providers.add(ToltServiceProvider);
        })
        .create();
    let tolt = app.resolve::<Tolt>().await;
    assert_eq!(tolt.with_program(json!({}))["program_id"], "env_prg");
}
