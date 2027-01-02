//! The client against a local server: headers, bodies, envelopes and errors.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use kmerhosting::{Args, Client, Error};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
struct Seen {
    method: String,
    uri: String,
    headers: HeaderMap,
    body: String,
}

type Log = Arc<Mutex<Vec<Seen>>>;

async fn handler(State(log): State<Log>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let bytes: Bytes = axum::body::to_bytes(body, 1 << 20).await.unwrap();
    log.lock().unwrap().push(Seen {
        method: parts.method.to_string(),
        uri: parts.uri.to_string(),
        headers: parts.headers.clone(),
        body: String::from_utf8_lossy(&bytes).into(),
    });
    match parts.uri.path() {
        "/v1/billing/documents/INV-1/pdf" => ([("content-type", "application/pdf")], b"%PDF-1.7".to_vec()).into_response(),
        "/v1/hosting/services" => (
            StatusCode::CONFLICT,
            [("x-request-id", "req-9")],
            axum::Json(json!({ "error": { "code": "insufficient_credit", "message": "Add credit to continue." } })),
        )
            .into_response(),
        "/v1/lxc/usage" => (
            StatusCode::TOO_MANY_REQUESTS,
            [("retry-after", "120")],
            axum::Json(json!({ "error": { "code": "operation_quota_exceeded", "message": "Try again later." } })),
        )
            .into_response(),
        "/v1/lxc/instances" => (
            StatusCode::FORBIDDEN,
            axum::Json(json!({ "error": { "code": "free_plan_dashboard_only", "message": "Claim free plans in the Dashboard." } })),
        )
            .into_response(),
        _ => axum::Json(json!({ "data": { "ok": true } })).into_response(),
    }
}

async fn server() -> (Client, Log) {
    let log: Log = Arc::default();
    let app = Router::new().fallback(handler).with_state(log.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = Client::builder()
        .api_key("kh_live_test")
        .base_url(format!("http://{address}"))
        .build()
        .unwrap();
    (client, log)
}

fn header<'a>(seen: &'a Seen, name: &str) -> Option<&'a str> {
    seen.headers.get(name).and_then(|v| v.to_str().ok())
}

#[tokio::test]
async fn reads_send_the_key_and_return_the_data() {
    let (client, log) = server().await;
    let data = client
        .call("lxc.instances.metrics", Args::new().param("serviceId", "s-1").query("hours", 24))
        .await
        .unwrap();
    assert_eq!(data, json!({ "ok": true }));
    let seen = log.lock().unwrap()[0].clone();
    assert_eq!(
        (seen.method.as_str(), seen.uri.as_str()),
        ("GET", "/v1/lxc/instances/s-1/metrics?hours=24")
    );
    assert_eq!(header(&seen, "authorization"), Some("Bearer kh_live_test"));
    assert_eq!(header(&seen, "idempotency-key"), None);
    assert!(header(&seen, "user-agent").unwrap().starts_with("kmerhosting-rust-sdk/"));
}

#[tokio::test]
async fn changes_send_a_json_body_and_an_idempotency_key() {
    let (client, log) = server().await;
    client
        .call(
            "support.tickets.create",
            Args::new()
                .body(json!({ "recipient": "support@kmerhosting.com", "subject": "DNS", "message": "Hello" }))
                .idempotency_key("ticket-0001"),
        )
        .await
        .unwrap();
    let seen = log.lock().unwrap()[0].clone();
    assert_eq!((seen.method.as_str(), seen.uri.as_str()), ("POST", "/v1/support/tickets"));
    assert_eq!(header(&seen, "idempotency-key"), Some("ticket-0001"));
    assert_eq!(header(&seen, "content-type"), Some("application/json"));
    assert_eq!(
        serde_json::from_str::<Value>(&seen.body).unwrap(),
        json!({ "recipient": "support@kmerhosting.com", "subject": "DNS", "message": "Hello" })
    );
}

#[tokio::test]
async fn pending_orders_and_failed_recharges() {
    let (client, log) = server().await;
    client.call("billing.orders.list", Args::new()).await.unwrap();
    client
        .call("billing.orders.pay", Args::new().body(json!({ "token": "tok" })))
        .await
        .unwrap();
    client
        .call("billing.recharges.abandon", Args::new().body(json!({ "topupIds": ["r-1"] })))
        .await
        .unwrap();
    let seen = log.lock().unwrap().clone();
    assert_eq!((seen[0].method.as_str(), seen[0].uri.as_str()), ("GET", "/v1/billing/orders"));
    assert_eq!((seen[1].method.as_str(), seen[1].uri.as_str()), ("POST", "/v1/billing/orders/pay"));
    assert!(header(&seen[1], "idempotency-key").is_some());
    assert_eq!(seen[2].uri.as_str(), "/v1/billing/recharges/abandon");
    assert!(kmerhosting::find("billing.orders.pay").unwrap().spends_credit());
    assert!(!kmerhosting::find("billing.recharges.list").unwrap().spends_credit());
}

#[tokio::test]
async fn api_errors_keep_their_code_message_and_request_id() {
    let (client, _) = server().await;
    let error = client
        .call(
            "hosting.services.purchase",
            Args::new().body(json!({ "planCode": "starter", "primaryDomain": "example.cm" })),
        )
        .await
        .unwrap_err();
    assert_eq!((error.status(), error.code()), (Some(409), Some("insufficient_credit")));
    assert!(matches!(&error, Error::Api { request_id: Some(id), .. } if id == "req-9"));
    assert_eq!(
        error.to_string(),
        "Add credit to continue. (insufficient_credit, HTTP 409, request req-9)"
    );
}

#[tokio::test]
async fn files_come_back_as_they_are_and_public_calls_send_no_key() {
    let (client, log) = server().await;
    let pdf = client
        .call_raw("billing.documents.pdf", Args::new().param("documentId", "INV-1"))
        .await
        .unwrap();
    assert_eq!(pdf.content_type.as_deref(), Some("application/pdf"));
    assert_eq!(&pdf.body[..], b"%PDF-1.7");

    client
        .call("public.domain_search", Args::new().query("domain", "example.cm"))
        .await
        .unwrap();
    let seen = log.lock().unwrap()[1].clone();
    assert_eq!(seen.uri, "/api/domain-search?domain=example.cm");
    assert_eq!(header(&seen, "authorization"), None);
}

#[tokio::test]
async fn unknown_operations_are_refused_before_sending() {
    let (client, log) = server().await;
    assert!(matches!(
        client.call("account.delete", Args::new()).await,
        Err(Error::UnknownOperation(_))
    ));
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn quotas_carry_retry_after_and_free_plans_stay_in_the_dashboard() {
    let (client, log) = server().await;
    let error = client.call("lxc.usage", Args::new()).await.unwrap_err();
    assert_eq!((error.status(), error.code()), (Some(429), Some("operation_quota_exceeded")));
    assert_eq!(error.retry_after(), Some(120));
    assert_eq!(log.lock().unwrap()[0].uri, "/v1/lxc/usage");

    let error = client.call("lxc.instances.list", Args::new()).await.unwrap_err();
    assert_eq!((error.status(), error.code()), (Some(403), Some("free_plan_dashboard_only")));
    assert_eq!(error.retry_after(), None);
}
