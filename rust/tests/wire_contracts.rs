#![cfg(all(feature = "client", feature = "raw-proto"))]

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use buffa::{EnumValue, Message, MessageField};
use buffa_types::google::protobuf::Timestamp;
use enactr_sdk::proto::enactr::runtime::v1 as rpb;
use enactr_sdk::proto::enactr::v1 as pb;
use enactr_sdk::transport::{SecretString, USER_AGENT};
use enactr_sdk::{
    ActionContext, ActionGraphEntryKind, ActionGraphFanoutKind, AnnotationStyle, CreateRunInput,
    EnactrClient, Error, FlowHealth, FlowSort, ListFlowsOptions, ListRunsOptions, SecretBytes,
    WaitOptions,
};
use futures::StreamExt;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const RAW_API_TOKEN: &str = "en_api_wire_test_secret_token_abc123";
const RAW_ACTION_TOKEN: &str = "eyJhbGciOiJFUzI1NiJ9.wire_action_token_secret.sigxyz";
const TEST_JWT_1: &str = "eyJhbGciOiJFUzI1NiJ9.exchanged_jwt_one_secret.sig001";
const TEST_JWT_2: &str = "eyJhbGciOiJFUzI1NiJ9.exchanged_jwt_two_secret.sig002";

#[derive(Debug, Clone)]
struct WireRequest {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

impl WireRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }
}

#[derive(Debug, Clone)]
struct WireResponse {
    status: u16,
    reason: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    delay: Option<Duration>,
}

impl WireResponse {
    fn json(status: u16, value: serde_json::Value) -> Self {
        Self {
            status,
            reason: status_reason(status),
            headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
            body: serde_json::to_vec(&value).expect("serialize JSON response"),
            delay: None,
        }
    }

    fn text(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            reason: status_reason(status),
            headers: vec![("Content-Type".to_owned(), "text/plain".to_owned())],
            body: body.into().into_bytes(),
            delay: None,
        }
    }

    fn proto<M: Message>(msg: &M) -> Self {
        Self {
            status: 200,
            reason: "OK",
            headers: vec![("Content-Type".to_owned(), "application/proto".to_owned())],
            body: msg.encode_to_vec(),
            delay: None,
        }
    }

    fn connect_error(status: u16, code: &str, message: &str) -> Self {
        Self::json(
            status,
            serde_json::json!({
                "code": code,
                "message": message,
            }),
        )
    }

    fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }
}

fn status_reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        412 => "Precondition Failed",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Status",
    }
}

type BoxHandler =
    Arc<dyn Fn(WireRequest) -> Pin<Box<dyn Future<Output = WireResponse> + Send>> + Send + Sync>;

struct MockServer {
    base_url: String,
    recorded: Arc<Mutex<Vec<WireRequest>>>,
    task: JoinHandle<()>,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl MockServer {
    async fn start<F>(handler: F) -> Self
    where
        F: Fn(WireRequest) -> WireResponse + Send + Sync + 'static,
    {
        let h = Arc::new(handler);
        Self::start_async(move |req| {
            let h = Arc::clone(&h);
            async move { h(req) }
        })
        .await
    }

    async fn start_async<F, Fut>(handler: F) -> Self
    where
        F: Fn(WireRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = WireResponse> + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback TcpListener");
        let addr = listener.local_addr().expect("local_addr");
        let recorded: Arc<Mutex<Vec<WireRequest>>> = Arc::new(Mutex::new(Vec::new()));
        let recorded_clone = Arc::clone(&recorded);
        let handler: BoxHandler = Arc::new(move |req| Box::pin(handler(req)));

        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let recorded = Arc::clone(&recorded_clone);
                let handler = Arc::clone(&handler);
                tokio::spawn(async move {
                    let (read_half, mut write_half) = stream.into_split();
                    let mut reader = BufReader::new(read_half);
                    loop {
                        let Some(req) = read_http_request(&mut reader).await else {
                            break;
                        };
                        let close = req
                            .header("connection")
                            .is_some_and(|v| v.eq_ignore_ascii_case("close"));
                        assert_eq!(
                            req.method, "POST",
                            "all Enactr SDK wire calls must use POST"
                        );
                        recorded.lock().unwrap().push(req.clone());
                        let resp = handler(req).await;
                        if let Some(delay) = resp.delay {
                            tokio::time::sleep(delay).await;
                        }
                        if write_http_response(&mut write_half, &resp, close)
                            .await
                            .is_err()
                        {
                            break;
                        }
                        if close {
                            break;
                        }
                    }
                });
            }
        });

        Self {
            base_url: format!("http://{addr}"),
            recorded,
            task,
        }
    }

    fn url(&self) -> &str {
        &self.base_url
    }

    fn requests(&self) -> Vec<WireRequest> {
        self.recorded.lock().unwrap().clone()
    }

    fn count_path(&self, path: &str) -> usize {
        self.recorded
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.path == path)
            .count()
    }
}

async fn read_http_request<R: tokio::io::AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
) -> Option<WireRequest> {
    let mut request_line = String::new();
    let n = reader.read_line(&mut request_line).await.ok()?;
    if n == 0 {
        return None;
    }
    let trimmed = request_line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();

    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).await.ok()?;
        if n == 0 {
            return None;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }

    let is_chunked = headers
        .get("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));

    let mut body = Vec::new();
    if is_chunked {
        loop {
            let mut size_line = String::new();
            reader.read_line(&mut size_line).await.ok()?;
            let size_hex = size_line
                .trim_end_matches(['\r', '\n'])
                .split(';')
                .next()?
                .trim();
            let size = usize::from_str_radix(size_hex, 16).ok()?;
            if size == 0 {
                // Consume trailing headers/CRLF.
                loop {
                    let mut trailer = String::new();
                    reader.read_line(&mut trailer).await.ok()?;
                    if trailer.trim_end_matches(['\r', '\n']).is_empty() {
                        break;
                    }
                }
                break;
            }
            let mut chunk = vec![0u8; size];
            reader.read_exact(&mut chunk).await.ok()?;
            body.extend_from_slice(&chunk);
            let mut crlf = [0u8; 2];
            reader.read_exact(&mut crlf).await.ok()?;
        }
    } else if let Some(len_str) = headers.get("content-length") {
        let len: usize = len_str.parse().ok()?;
        body.resize(len, 0);
        reader.read_exact(&mut body).await.ok()?;
    }

    Some(WireRequest {
        method,
        path,
        headers,
        body,
    })
}

async fn write_http_response<W: tokio::io::AsyncWrite + Unpin>(
    writer: &mut W,
    resp: &WireResponse,
    close: bool,
) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {} {}\r\n", resp.status, resp.reason);
    for (k, v) in &resp.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n", resp.body.len()));
    if close {
        head.push_str("Connection: close\r\n");
    } else {
        head.push_str("Connection: keep-alive\r\n");
    }
    head.push_str("\r\n");
    writer.write_all(head.as_bytes()).await?;
    writer.write_all(&resp.body).await?;
    writer.flush().await
}

fn ts(seconds: i64) -> MessageField<Timestamp, buffa::Inline<Timestamp>> {
    MessageField::some(Timestamp {
        seconds,
        nanos: 0,
        ..Default::default()
    })
}

fn sample_pb_flow(flow_ref: &str) -> pb::Flow {
    pb::Flow {
        id: "flow-1".to_owned(),
        workspace_id: "ws-1".to_owned(),
        flow_ref: flow_ref.to_owned(),
        source: "enactr".to_owned(),
        display_name: "Release".to_owned(),
        state: "active".to_owned(),
        health: EnumValue::Known(pb::FlowHealth::FLOW_HEALTH_PASSING),
        created_at: ts(1_730_000_000),
        updated_at: ts(1_730_000_100),
        ..Default::default()
    }
}

fn sample_pb_run(number: i32, state: &str, is_terminal: bool) -> pb::Run {
    pb::Run {
        id: format!("run-{number}"),
        flow_id: "flow-1".to_owned(),
        number,
        attempt: 1,
        state: state.to_owned(),
        is_terminal,
        event_name: "manual".to_owned(),
        r#ref: "refs/heads/main".to_owned(),
        ref_name: "main".to_owned(),
        ref_type: "branch".to_owned(),
        sha: "deadbeef".to_owned(),
        trusted: true,
        created_at: ts(1_730_000_000),
        ..Default::default()
    }
}

fn sample_pb_action(id: &str, key: &str, state: &str) -> pb::Action {
    pb::Action {
        id: id.to_owned(),
        run_id: "run-1".to_owned(),
        key: key.to_owned(),
        label: format!("Action {key}"),
        action_type: "command".to_owned(),
        state: state.to_owned(),
        is_terminal: matches!(state, "succeeded" | "failed" | "cancelled"),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// 1. Auth & Singleflight
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_auth_singleflight_proactive_refresh_ttl_default_and_reactive_401() {
    // 1a. 20 concurrent GetFlow calls on cold cache trigger exactly 1 POST /auth/token.
    let auth_calls = Arc::new(AtomicUsize::new(0));
    let auth_calls_srv = Arc::clone(&auth_calls);
    let server = MockServer::start_async(move |req| {
        let auth_calls_srv = Arc::clone(&auth_calls_srv);
        async move {
            match req.path.as_str() {
                "/auth/token" => {
                    let body: serde_json::Value =
                        serde_json::from_slice(&req.body).expect("JSON auth body");
                    assert_eq!(body["token"], RAW_API_TOKEN);
                    auth_calls_srv.fetch_add(1, Ordering::SeqCst);
                    WireResponse::json(
                        200,
                        serde_json::json!({
                            "access_token": TEST_JWT_1,
                            "expires_in": 900,
                        }),
                    )
                    .with_delay(Duration::from_millis(40))
                }
                "/enactr.v1.FlowService/GetFlow" => {
                    assert_eq!(
                        req.header("authorization"),
                        Some(format!("Bearer {TEST_JWT_1}").as_str())
                    );
                    let decoded = pb::GetFlowRequest::decode_from_slice(&req.body).unwrap();
                    WireResponse::proto(&pb::GetFlowResponse {
                        flow: MessageField::some(sample_pb_flow(&decoded.flow_ref)),
                        ..Default::default()
                    })
                }
                other => panic!("unexpected path: {other}"),
            }
        }
    })
    .await;

    let client = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .expect("build client");

    let mut handles = Vec::new();
    for _ in 0..20 {
        let c = client.clone();
        handles.push(tokio::spawn(async move {
            c.flows().get("enactr://ops/release").await
        }));
    }
    for h in handles {
        let flow = h.await.unwrap().expect("GetFlow succeeded");
        assert_eq!(flow.flow_ref, "enactr://ops/release");
    }
    assert_eq!(
        auth_calls.load(Ordering::SeqCst),
        1,
        "20 concurrent cold calls must coalesce into 1 /auth/token exchange"
    );

    // 1b. Proactive refresh (short expires_in = 2s => refresh after 1s) coalesces into 1 exchange.
    let short_auth = Arc::new(AtomicUsize::new(0));
    let short_auth_srv = Arc::clone(&short_auth);
    let proactive_srv = MockServer::start(move |req| match req.path.as_str() {
        "/auth/token" => {
            let n = short_auth_srv.fetch_add(1, Ordering::SeqCst) + 1;
            let tok = if n == 1 { TEST_JWT_1 } else { TEST_JWT_2 };
            WireResponse::json(
                200,
                serde_json::json!({ "access_token": tok, "expires_in": 2 }),
            )
        }
        "/enactr.v1.FlowService/GetFlow" => {
            let decoded = pb::GetFlowRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::GetFlowResponse {
                flow: MessageField::some(sample_pb_flow(&decoded.flow_ref)),
                ..Default::default()
            })
        }
        other => panic!("unexpected path: {other}"),
    })
    .await;

    let proactive_client = EnactrClient::builder(proactive_srv.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();

    proactive_client
        .flows()
        .get("enactr://ops/proactive")
        .await
        .unwrap();
    proactive_client
        .flows()
        .get("enactr://ops/proactive")
        .await
        .unwrap();
    assert_eq!(short_auth.load(Ordering::SeqCst), 1);

    // Wait past the 1s proactive refresh threshold, then fan out 10 concurrent calls.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let mut refresh_handles = Vec::new();
    for _ in 0..10 {
        let c = proactive_client.clone();
        refresh_handles.push(tokio::spawn(async move {
            c.flows().get("enactr://ops/proactive").await
        }));
    }
    for h in refresh_handles {
        h.await.unwrap().expect("proactive refreshed GetFlow");
    }
    assert_eq!(
        short_auth.load(Ordering::SeqCst),
        2,
        "10 concurrent calls after proactive window must coalesce into 1 refresh"
    );
    let last_get = proactive_srv
        .requests()
        .into_iter()
        .rev()
        .find(|r| r.path == "/enactr.v1.FlowService/GetFlow")
        .unwrap();
    assert_eq!(
        last_get.header("authorization"),
        Some(format!("Bearer {TEST_JWT_2}").as_str())
    );

    // 1c. Missing or 0 `expires_in` defaults to 900s (no 1-second TTL storm).
    for payload in [
        serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 0 }),
        serde_json::json!({ "access_token": TEST_JWT_1 }),
    ] {
        let zero_srv = MockServer::start(move |req| match req.path.as_str() {
            "/auth/token" => WireResponse::json(200, payload.clone()),
            "/enactr.v1.FlowService/GetFlow" => WireResponse::proto(&pb::GetFlowResponse {
                flow: MessageField::some(sample_pb_flow("enactr://ops/ttl")),
                ..Default::default()
            }),
            other => panic!("unexpected path: {other}"),
        })
        .await;

        let c = EnactrClient::builder(zero_srv.url())
            .api_token(RAW_API_TOKEN)
            .build()
            .await
            .unwrap();
        for _ in 0..3 {
            c.flows().get("enactr://ops/ttl").await.unwrap();
        }
        assert_eq!(
            zero_srv.count_path("/auth/token"),
            1,
            "missing/0 expires_in must default to 900s and not re-exchange"
        );
    }

    // 1d. Reactive `unauthenticated` triggers 1 refresh + replay; 401/403 from /auth/token fail immediately.
    let token_gen = Arc::new(AtomicUsize::new(0));
    let gen_srv = Arc::clone(&token_gen);
    let reactive_srv = MockServer::start(move |req| match req.path.as_str() {
        "/auth/token" => {
            let n = gen_srv.fetch_add(1, Ordering::SeqCst) + 1;
            let tok = if n == 1 { TEST_JWT_1 } else { TEST_JWT_2 };
            WireResponse::json(
                200,
                serde_json::json!({ "access_token": tok, "expires_in": 900 }),
            )
        }
        "/enactr.v1.FlowService/GetFlow" => {
            if req.header("authorization") == Some(format!("Bearer {TEST_JWT_1}").as_str()) {
                WireResponse::connect_error(401, "unauthenticated", "jwt expired")
            } else {
                WireResponse::proto(&pb::GetFlowResponse {
                    flow: MessageField::some(sample_pb_flow("enactr://ops/replayed")),
                    ..Default::default()
                })
            }
        }
        other => panic!("unexpected path: {other}"),
    })
    .await;

    let reactive_client = EnactrClient::builder(reactive_srv.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();
    let flow = reactive_client
        .flows()
        .get("enactr://ops/replayed")
        .await
        .expect("reactive 401 refresh + replay should succeed");
    assert_eq!(flow.flow_ref, "enactr://ops/replayed");
    assert_eq!(reactive_srv.count_path("/auth/token"), 2);
    assert_eq!(reactive_srv.count_path("/enactr.v1.FlowService/GetFlow"), 2);

    // 401 & 403 from /auth/token fail immediately with 0 retries, and bound huge error bodies.
    for (status, expect_unauth) in [(401u16, true), (403u16, false)] {
        let huge_body = "X".repeat(8192);
        let err_srv = MockServer::start(move |req| {
            assert_eq!(req.path, "/auth/token");
            WireResponse::text(status, huge_body.clone())
        })
        .await;
        let c = EnactrClient::builder(err_srv.url())
            .api_token(RAW_API_TOKEN)
            .build()
            .await
            .unwrap();
        let err = c.flows().get("enactr://ops/fail").await.unwrap_err();
        if expect_unauth {
            assert!(matches!(err, Error::Unauthenticated(_)), "got {err:?}");
        } else {
            assert!(matches!(err, Error::PermissionDenied(_)), "got {err:?}");
        }
        assert_eq!(
            err_srv.count_path("/auth/token"),
            1,
            "HTTP {status} from /auth/token must not retry"
        );
        let msg = err.to_string();
        assert!(
            msg.len() < 700,
            "error body must be bounded (len={})",
            msg.len()
        );
    }
}

// ---------------------------------------------------------------------------
// 2. Wire Headers & ActionContext
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_headers_workspace_scoping_and_action_context_zero_exchange() {
    let server = MockServer::start(|req| match req.path.as_str() {
        "/auth/token" => WireResponse::json(
            200,
            serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 900 }),
        ),
        "/enactr.v1.FlowService/GetFlow" => WireResponse::proto(&pb::GetFlowResponse {
            flow: MessageField::some(sample_pb_flow("enactr://ops/h")),
            ..Default::default()
        }),
        "/enactr.runtime.v1.ActionContextService/UploadActions" => {
            let decoded = rpb::UploadActionsRequest::decode_from_slice(&req.body).unwrap();
            assert_eq!(decoded.run_id, "run-ctx-1");
            assert_eq!(decoded.action_id, "act-ctx-1");
            assert!(decoded.actions_yaml.contains("actions:"));
            WireResponse::proto(&rpb::UploadActionsResponse {
                actions_created: 1,
                inserted_actions: vec![sample_pb_action("act-new-1", "dyn", "queued")],
                ..Default::default()
            })
        }
        "/enactr.runtime.v1.ActionContextService/SetMetadata" => {
            let decoded = rpb::SetMetadataRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&rpb::SetMetadataResponse {
                metadata: MessageField::some(pb::Metadata {
                    key: decoded.key,
                    value: decoded.value,
                    scope: "branch:main".to_owned(),
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        "/enactr.v1.MetadataService/GetMetadata" => {
            let decoded = pb::GetMetadataRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::GetMetadataResponse {
                metadata: MessageField::some(pb::Metadata {
                    key: decoded.key,
                    value: "sha256:abc".to_owned(),
                    scope: decoded.scope.unwrap_or_else(|| "run-scope".to_owned()),
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        "/enactr.v1.MetadataService/ListMetadata" => {
            WireResponse::proto(&pb::ListMetadataResponse {
                metadata: vec![pb::Metadata {
                    key: "release.digest".to_owned(),
                    value: "sha256:abc".to_owned(),
                    scope: "branch:main".to_owned(),
                    ..Default::default()
                }],
                ..Default::default()
            })
        }
        "/enactr.v1.RunService/SetMetaData" => {
            let decoded = pb::SetMetaDataRequest::decode_from_slice(&req.body).unwrap();
            assert_eq!(decoded.run_id, "run-ctx-1");
            assert_eq!(decoded.key, "artifact_url");
            WireResponse::proto(&pb::SetMetaDataResponse::default())
        }
        "/enactr.v1.RunService/GetMetaData" => {
            let decoded = pb::GetMetaDataRequest::decode_from_slice(&req.body).unwrap();
            assert_eq!(decoded.run_id, "run-ctx-1");
            WireResponse::proto(&pb::GetMetaDataResponse {
                value: format!("val-for-{}", decoded.key),
                ..Default::default()
            })
        }
        "/enactr.v1.RunService/CreateAnnotation" => {
            let decoded = pb::CreateAnnotationRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::CreateAnnotationResponse {
                annotation: MessageField::some(pb::Annotation {
                    id: "ann-1".to_owned(),
                    run_id: decoded.run_id,
                    action_id: decoded.action_id,
                    style: decoded.style,
                    body: decoded.body,
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        other => panic!("unexpected path: {other}"),
    })
    .await;

    // EnactrClient without workspace vs with_workspace sharing cached token.
    let base = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();
    base.flows().get("enactr://ops/h").await.unwrap();

    let scoped = base.with_workspace("acme-staging");
    scoped.flows().get("enactr://ops/h").await.unwrap();
    base.flows().get("enactr://ops/h").await.unwrap();

    assert_eq!(
        server.count_path("/auth/token"),
        1,
        "with_workspace must share cached token"
    );
    let flow_reqs: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/enactr.v1.FlowService/GetFlow")
        .collect();
    assert_eq!(flow_reqs.len(), 3);
    for r in &flow_reqs {
        assert_eq!(
            r.header("authorization"),
            Some(format!("Bearer {TEST_JWT_1}").as_str())
        );
        assert_eq!(r.header("connect-protocol-version"), Some("1"));
        assert_eq!(r.header("user-agent"), Some(USER_AGENT));
    }
    assert_eq!(flow_reqs[0].header("enactr-workspace"), None);
    assert_eq!(
        flow_reqs[1].header("enactr-workspace"),
        Some("acme-staging")
    );
    assert_eq!(flow_reqs[2].header("enactr-workspace"), None);

    // ActionContext uses ENACTR_ACTION_TOKEN directly with 0 /auth/token calls and no enactr-workspace.
    let auth_before_ctx = server.count_path("/auth/token");
    let ctx = ActionContext::from_map([
        ("ENACTR_SERVER_URL", server.url()),
        ("ENACTR_ACTION_TOKEN", RAW_ACTION_TOKEN),
        ("ENACTR_WORKSPACE", "should-not-be-sent"),
        ("ENACTR_RUN_ID", "run-ctx-1"),
        ("ENACTR_ACTION_ID", "act-ctx-1"),
    ])
    .expect("ActionContext::from_map");

    #[cfg(feature = "flow")]
    {
        use enactr_sdk::flow::{Action, CommandAction};
        let up = ctx
            .upload_actions(&[Action::from(
                CommandAction::new("Dyn", "echo hi").key("dyn"),
            )])
            .await
            .expect("upload_actions");
        assert_eq!(up.actions_created, 1);
    }
    let up_raw = ctx
        .upload_actions_yaml("actions:\n  - label: Dyn\n    command: echo hi\n")
        .await
        .expect("upload_actions_yaml");
    assert_eq!(up_raw.actions_created, 1);

    let set_md = ctx
        .set_flow_metadata("release.digest", "sha256:abc")
        .await
        .expect("set_flow_metadata");
    assert_eq!(set_md.value, "sha256:abc");

    let get_md = ctx
        .get_flow_metadata("", "release.digest", None)
        .await
        .expect("get_flow_metadata");
    assert_eq!(get_md.scope, "run-scope");

    let list_md = ctx
        .list_flow_metadata("", Some("branch:main"))
        .await
        .expect("list_flow_metadata");
    assert_eq!(list_md.len(), 1);

    ctx.set_run_metadata("artifact_url", "https://cdn.example/a.tgz")
        .await
        .expect("set_run_metadata");
    let run_md = ctx
        .get_run_metadata("artifact_url")
        .await
        .expect("get_run_metadata");
    assert_eq!(run_md, "val-for-artifact_url");

    let ann = ctx
        .annotate(AnnotationStyle::Success, "## Done")
        .await
        .expect("annotate");
    assert_eq!(ann.action_id, "act-ctx-1");
    assert_eq!(ann.body, "## Done");

    assert_eq!(
        server.count_path("/auth/token"),
        auth_before_ctx,
        "ActionContext must make 0 /auth/token calls"
    );

    let ctx_reqs: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|r| {
            r.path.starts_with("/enactr.runtime.v1.")
                || r.path.starts_with("/enactr.v1.MetadataService/")
                || r.path.starts_with("/enactr.v1.RunService/")
        })
        .collect();
    assert!(ctx_reqs.len() >= 7);
    for r in ctx_reqs {
        assert_eq!(
            r.header("authorization"),
            Some(format!("Bearer {RAW_ACTION_TOKEN}").as_str()),
            "ActionContext RPC {} must use ENACTR_ACTION_TOKEN",
            r.path
        );
        assert_eq!(r.header("connect-protocol-version"), Some("1"));
        assert_eq!(r.header("user-agent"), Some(USER_AGENT));
        assert_eq!(
            r.header("enactr-workspace"),
            None,
            "ActionContext RPC {} must not send enactr-workspace",
            r.path
        );
    }
}

// ---------------------------------------------------------------------------
// 3. Idempotent-Only Retries & Retry-After
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_idempotent_only_retries_and_retry_after() {
    let get_flow_attempts = Arc::new(AtomicUsize::new(0));
    let get_flow_attempts_srv = Arc::clone(&get_flow_attempts);
    let get_meta_attempts = Arc::new(AtomicUsize::new(0));
    let get_meta_attempts_srv = Arc::clone(&get_meta_attempts);
    let act_get_meta_attempts = Arc::new(AtomicUsize::new(0));
    let act_get_meta_attempts_srv = Arc::clone(&act_get_meta_attempts);

    let server = MockServer::start(move |req| match req.path.as_str() {
        "/auth/token" => WireResponse::json(
            200,
            serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 900 }),
        ),
        // Read RPC: 503 plain text, then Connect unavailable, then 200 OK.
        "/enactr.v1.FlowService/GetFlow" => {
            let n = get_flow_attempts_srv.fetch_add(1, Ordering::SeqCst) + 1;
            match n {
                1 => WireResponse::text(503, "upstream down"),
                2 => WireResponse::connect_error(503, "unavailable", "try again"),
                _ => WireResponse::proto(&pb::GetFlowResponse {
                    flow: MessageField::some(sample_pb_flow("enactr://ops/retry")),
                    ..Default::default()
                }),
            }
        }
        // Read RPC: ResourceExhausted WITH Retry-After: 1 retries and succeeds;
        // ResourceExhausted WITHOUT Retry-After fails immediately (tested via key name).
        "/enactr.v1.MetadataService/GetMetadata" => {
            let decoded = pb::GetMetadataRequest::decode_from_slice(&req.body).unwrap();
            if decoded.key == "quota.hard" {
                return WireResponse::connect_error(429, "resource_exhausted", "quota exceeded");
            }
            let n = get_meta_attempts_srv.fetch_add(1, Ordering::SeqCst) + 1;
            if n == 1 {
                WireResponse::connect_error(429, "resource_exhausted", "slow down")
                    .with_header("Retry-After", "1")
            } else {
                WireResponse::proto(&pb::GetMetadataResponse {
                    metadata: MessageField::some(pb::Metadata {
                        key: decoded.key,
                        value: "ok".to_owned(),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            }
        }
        // ActionContext::call_read respects Retry-After on ResourceExhausted.
        "/enactr.v1.RunService/GetMetaData" => {
            let n = act_get_meta_attempts_srv.fetch_add(1, Ordering::SeqCst) + 1;
            if n == 1 {
                WireResponse::connect_error(429, "resource_exhausted", "rate limited")
                    .with_header("Retry-After", "1")
            } else {
                WireResponse::proto(&pb::GetMetaDataResponse {
                    value: "retried-ok".to_owned(),
                    ..Default::default()
                })
            }
        }
        // Mutations: always return HTTP 503; SDK must NOT retry.
        "/enactr.v1.RunService/CreateRun"
        | "/enactr.v1.SecretService/PutSecret"
        | "/enactr.v1.RunService/UnblockAction"
        | "/enactr.runtime.v1.ActionContextService/UploadActions" => {
            WireResponse::text(503, "mutation unavailable")
        }
        other => panic!("unexpected path: {other}"),
    })
    .await;

    let client = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();

    // Read RPC retries HTTP 503 + Connect unavailable and succeeds on attempt 3.
    let f = client
        .flows()
        .get("enactr://ops/retry")
        .await
        .expect("read RPC must retry transient 503/unavailable");
    assert_eq!(f.flow_ref, "enactr://ops/retry");
    assert_eq!(get_flow_attempts.load(Ordering::SeqCst), 3);

    // ResourceExhausted WITHOUT Retry-After fails immediately (0 retries).
    let err = client
        .metadata()
        .get("enactr://ops/retry", "quota.hard", None)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::ResourceExhausted(_)), "got {err:?}");
    let hard_calls = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/enactr.v1.MetadataService/GetMetadata")
        .count();
    assert_eq!(
        hard_calls, 1,
        "ResourceExhausted without Retry-After must not retry"
    );

    // ResourceExhausted WITH Retry-After: 1 honors Retry-After and succeeds.
    let t0 = Instant::now();
    let md = client
        .metadata()
        .get("enactr://ops/retry", "rate.limited", None)
        .await
        .expect("ResourceExhausted with Retry-After should retry and succeed");
    assert_eq!(md.value, "ok");
    assert!(
        t0.elapsed() >= Duration::from_millis(900),
        "Retry-After: 1 must sleep ~1s (elapsed={:?})",
        t0.elapsed()
    );
    assert_eq!(get_meta_attempts.load(Ordering::SeqCst), 2);

    // ActionContext::call_read also honors Retry-After: 1.
    let ctx = ActionContext::from_map([
        ("ENACTR_SERVER_URL", server.url()),
        ("ENACTR_ACTION_TOKEN", RAW_ACTION_TOKEN),
        ("ENACTR_RUN_ID", "run-1"),
        ("ENACTR_ACTION_ID", "act-1"),
    ])
    .unwrap();
    let t1 = Instant::now();
    let val = ctx
        .get_run_metadata("k")
        .await
        .expect("ActionContext read retries with Retry-After");
    assert_eq!(val, "retried-ok");
    assert!(
        t1.elapsed() >= Duration::from_millis(900),
        "ActionContext Retry-After: 1 must sleep ~1s (elapsed={:?})",
        t1.elapsed()
    );
    assert_eq!(act_get_meta_attempts.load(Ordering::SeqCst), 2);

    // Mutations must NEVER retry on HTTP 503 (strictly 1 attempt each).
    assert!(matches!(
        client
            .runs()
            .create(CreateRunInput::new("enactr://ops/retry"))
            .await,
        Err(Error::Unavailable(_))
    ));
    assert_eq!(server.count_path("/enactr.v1.RunService/CreateRun"), 1);

    assert!(matches!(
        client.secrets().put("MY_SEC", b"super-secret-value").await,
        Err(Error::Unavailable(_))
    ));
    assert_eq!(server.count_path("/enactr.v1.SecretService/PutSecret"), 1);

    assert!(matches!(
        client.runs().unblock("act-1", BTreeMap::new()).await,
        Err(Error::Unavailable(_))
    ));
    assert_eq!(server.count_path("/enactr.v1.RunService/UnblockAction"), 1);

    assert!(matches!(
        ctx.upload_actions_yaml("actions:\n  - label: X\n    command: true\n")
            .await,
        Err(Error::Unavailable(_))
    ));
    assert_eq!(
        server.count_path("/enactr.runtime.v1.ActionContextService/UploadActions"),
        1
    );
}

// ---------------------------------------------------------------------------
// 4. Error Mapping & Redaction
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_error_mapping_and_secret_redaction() {
    let server = MockServer::start(|req| match req.path.as_str() {
        "/auth/token" => WireResponse::json(
            200,
            serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 900 }),
        ),
        "/enactr.v1.FlowService/GetFlow" => {
            let decoded = pb::GetFlowRequest::decode_from_slice(&req.body).unwrap();
            match decoded.flow_ref.as_str() {
                "enactr://err/unauth" => {
                    WireResponse::connect_error(401, "unauthenticated", "bad jwt")
                }
                "enactr://err/perm" => {
                    WireResponse::connect_error(403, "permission_denied", "forbidden")
                }
                "enactr://err/notfound" => {
                    WireResponse::connect_error(404, "not_found", "no such flow")
                }
                "enactr://err/precond" => {
                    WireResponse::connect_error(412, "failed_precondition", "already disabled")
                }
                "enactr://err/invalid" => {
                    WireResponse::connect_error(400, "invalid_argument", "bad ref")
                }
                "enactr://err/exhausted" => {
                    WireResponse::connect_error(429, "resource_exhausted", "quota hit")
                }
                "enactr://err/unavail" => {
                    WireResponse::connect_error(503, "unavailable", "maintenance")
                }
                "enactr://err/internal" => {
                    WireResponse::connect_error(500, "internal", "unexpected crash")
                }
                _ => WireResponse::connect_error(500, "unknown", "unknown"),
            }
        }
        other => panic!("unexpected path: {other}"),
    })
    .await;

    let client = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();

    assert!(matches!(
        client.flows().get("enactr://err/unauth").await,
        Err(Error::Unauthenticated(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/perm").await,
        Err(Error::PermissionDenied(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/notfound").await,
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/precond").await,
        Err(Error::FailedPrecondition(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/invalid").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/exhausted").await,
        Err(Error::ResourceExhausted(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/unavail").await,
        Err(Error::Unavailable(_))
    ));
    assert!(matches!(
        client.flows().get("enactr://err/internal").await,
        Err(Error::Rpc(_))
    ));

    // Redaction across Debug/Display/Error surfaces.
    let secret_val = "s3cr3t-wire-payload-value";
    let ss = SecretString::new(RAW_API_TOKEN);
    let sb = SecretBytes::from(secret_val);
    let ctx = ActionContext::from_map([
        ("ENACTR_SERVER_URL", server.url()),
        ("ENACTR_ACTION_TOKEN", RAW_ACTION_TOKEN),
    ])
    .unwrap();
    let err_dbg = format!(
        "{:?}",
        client.flows().get("enactr://err/unauth").await.unwrap_err()
    );
    let rendered = [
        format!("{client:?}"),
        format!("{ctx:?}"),
        format!("{ss:?}"),
        format!("{ss}"),
        format!("{sb:?}"),
        format!("{sb}"),
        err_dbg,
    ];
    for text in rendered {
        assert!(
            !text.contains(RAW_API_TOKEN),
            "leaked RAW_API_TOKEN in {text}"
        );
        assert!(!text.contains(TEST_JWT_1), "leaked TEST_JWT_1 in {text}");
        assert!(
            !text.contains(RAW_ACTION_TOKEN),
            "leaked RAW_ACTION_TOKEN in {text}"
        );
        assert!(!text.contains(secret_val), "leaked secret_val in {text}");
    }
}

// ---------------------------------------------------------------------------
// 5. Lazy Pagination
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_lazy_pagination_and_monotonic_before_id_guard() {
    let server = MockServer::start(|req| match req.path.as_str() {
        "/auth/token" => WireResponse::json(
            200,
            serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 900 }),
        ),
        "/enactr.v1.FlowService/ListFlows" => {
            let decoded = pb::ListFlowsRequest::decode_from_slice(&req.body).unwrap();
            let (flows, next) = match decoded.page_token.as_str() {
                "" => (
                    vec![
                        sample_pb_flow("enactr://ops/f1"),
                        sample_pb_flow("enactr://ops/f2"),
                    ],
                    "p2",
                ),
                "p2" => (
                    vec![
                        sample_pb_flow("enactr://ops/f3"),
                        sample_pb_flow("enactr://ops/f4"),
                    ],
                    "p3",
                ),
                "p3" => (vec![sample_pb_flow("enactr://ops/f5")], ""),
                other => panic!("unexpected page_token: {other}"),
            };
            WireResponse::proto(&pb::ListFlowsResponse {
                flows,
                next_page_token: next.to_owned(),
                total_count: 5,
                ..Default::default()
            })
        }
        "/enactr.v1.RunService/ListRuns" => {
            let decoded = pb::ListRunsRequest::decode_from_slice(&req.body).unwrap();
            let (runs, next) = match decoded.page_token.as_str() {
                "" => (
                    vec![
                        sample_pb_run(10, "succeeded", true),
                        sample_pb_run(9, "succeeded", true),
                    ],
                    "r2",
                ),
                "r2" => (vec![sample_pb_run(8, "failed", true)], ""),
                other => panic!("unexpected runs page_token: {other}"),
            };
            WireResponse::proto(&pb::ListRunsResponse {
                runs,
                next_page_token: next.to_owned(),
                ..Default::default()
            })
        }
        "/enactr.v1.SecretService/ListSecretEvents" => {
            let decoded = pb::ListSecretEventsRequest::decode_from_slice(&req.body).unwrap();
            let events = if decoded.name == "LOOP_GUARD" {
                match decoded.before_id {
                    0 => vec![
                        pb::WorkspaceSecretEvent {
                            id: 10,
                            secret_names: vec!["LOOP_GUARD".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                        pb::WorkspaceSecretEvent {
                            id: 8,
                            secret_names: vec!["LOOP_GUARD".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                    ],
                    // Buggy server returns non-decreasing cursor id=8 (same as before_id).
                    8 => vec![
                        pb::WorkspaceSecretEvent {
                            id: 9,
                            secret_names: vec!["LOOP_GUARD".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                        pb::WorkspaceSecretEvent {
                            id: 8,
                            secret_names: vec!["LOOP_GUARD".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                    ],
                    other => panic!("non-monotonic guard failed; requested before_id={other}"),
                }
            } else {
                match decoded.before_id {
                    0 => vec![
                        pb::WorkspaceSecretEvent {
                            id: 10,
                            secret_names: vec!["DB_PASS".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                        pb::WorkspaceSecretEvent {
                            id: 8,
                            secret_names: vec!["DB_PASS".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                    ],
                    8 => vec![
                        pb::WorkspaceSecretEvent {
                            id: 6,
                            secret_names: vec!["DB_PASS".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                        pb::WorkspaceSecretEvent {
                            id: 4,
                            secret_names: vec!["DB_PASS".to_owned()],
                            event_type: "put".to_owned(),
                            ..Default::default()
                        },
                    ],
                    4 => vec![pb::WorkspaceSecretEvent {
                        id: 2,
                        secret_names: vec!["DB_PASS".to_owned()],
                        event_type: "delete".to_owned(),
                        ..Default::default()
                    }],
                    other => panic!("unexpected before_id: {other}"),
                }
            };
            WireResponse::proto(&pb::ListSecretEventsResponse {
                events,
                ..Default::default()
            })
        }
        other => panic!("unexpected path: {other}"),
    })
    .await;

    let client = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();

    // Flows early drop: reading 2 items from page 1 fetches strictly 1 page.
    {
        let mut s = client
            .flows()
            .stream(ListFlowsOptions::default().page_size(2));
        assert_eq!(s.next().await.unwrap().unwrap().flow_ref, "enactr://ops/f1");
        assert_eq!(s.next().await.unwrap().unwrap().flow_ref, "enactr://ops/f2");
    }
    assert_eq!(server.count_path("/enactr.v1.FlowService/ListFlows"), 1);

    // Flows full stream walks all 3 pages.
    let all_flows: Vec<_> = client
        .flows()
        .stream(ListFlowsOptions::default().page_size(2))
        .map(|r| r.unwrap().flow_ref)
        .collect()
        .await;
    assert_eq!(
        all_flows,
        vec![
            "enactr://ops/f1",
            "enactr://ops/f2",
            "enactr://ops/f3",
            "enactr://ops/f4",
            "enactr://ops/f5",
        ]
    );
    assert_eq!(server.count_path("/enactr.v1.FlowService/ListFlows"), 4);

    // Runs early drop: reading 1 item fetches strictly 1 page.
    {
        let mut s = client
            .runs()
            .stream(ListRunsOptions::for_flow("enactr://ops/f1"));
        assert_eq!(s.next().await.unwrap().unwrap().number, 10);
    }
    assert_eq!(server.count_path("/enactr.v1.RunService/ListRuns"), 1);

    // Runs full stream walks both pages.
    let all_runs: Vec<_> = client
        .runs()
        .stream(ListRunsOptions::for_flow("enactr://ops/f1"))
        .map(|r| r.unwrap().number)
        .collect()
        .await;
    assert_eq!(all_runs, vec![10, 9, 8]);
    assert_eq!(server.count_path("/enactr.v1.RunService/ListRuns"), 3);

    // Secrets audit stream early drop: reading 2 items fetches strictly 1 page.
    {
        let mut s = client
            .secrets()
            .stream_events_with_page_size(Some("DB_PASS"), 2);
        assert_eq!(s.next().await.unwrap().unwrap().id, 10);
        assert_eq!(s.next().await.unwrap().unwrap().id, 8);
    }
    assert_eq!(
        server.count_path("/enactr.v1.SecretService/ListSecretEvents"),
        1
    );

    // Secrets full stream walks descending before_id 0 -> 8 -> 4 -> short page.
    let ids: Vec<_> = client
        .secrets()
        .stream_events_with_page_size(Some("DB_PASS"), 2)
        .map(|r| r.unwrap().id)
        .collect()
        .await;
    assert_eq!(ids, vec![10, 8, 6, 4, 2]);
    assert_eq!(
        server.count_path("/enactr.v1.SecretService/ListSecretEvents"),
        4
    );

    // Monotonic before_id guard stops safely on non-decreasing server cursor.
    let guarded: Vec<_> = client
        .secrets()
        .stream_events_with_page_size(Some("LOOP_GUARD"), 2)
        .map(|r| r.unwrap().id)
        .collect()
        .await;
    assert_eq!(guarded, vec![10, 8, 9, 8]);
    assert_eq!(
        server.count_path("/enactr.v1.SecretService/ListSecretEvents"),
        6
    );
}

// ---------------------------------------------------------------------------
// 6. Adaptive runs().wait()
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_adaptive_wait_transitions_dedup_stop_on_blocked_and_inflight_timeout() {
    let poll_num = Arc::new(AtomicUsize::new(0));
    let poll_num_srv = Arc::clone(&poll_num);

    let server = MockServer::start_async(move |req| {
        let poll_num_srv = Arc::clone(&poll_num_srv);
        async move {
            match req.path.as_str() {
                "/auth/token" => WireResponse::json(
                    200,
                    serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 900 }),
                ),
                "/enactr.v1.RunService/GetRun" => {
                    let decoded = pb::GetRunRequest::decode_from_slice(&req.body).unwrap();
                    match decoded.run_number {
                        // Scenario A: queued -> running(a1 blocked) -> running(a1 blocked, dup!) -> succeeded
                        1 => {
                            let n = poll_num_srv.fetch_add(1, Ordering::SeqCst) + 1;
                            let (run_state, terminal, act_state) = match n {
                                1 => ("queued", false, "queued"),
                                2 | 3 => ("running", false, "blocked"),
                                _ => ("succeeded", true, "succeeded"),
                            };
                            WireResponse::proto(&pb::GetRunResponse {
                                run: MessageField::some(sample_pb_run(1, run_state, terminal)),
                                graph: MessageField::some(pb::ActionGraph {
                                    entries: vec![pb::ActionGraphEntry {
                                        kind: EnumValue::Known(
                                            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_ACTION,
                                        ),
                                        level: 0,
                                        action: MessageField::some(sample_pb_action(
                                            "act-gate-uuid",
                                            "approve",
                                            act_state,
                                        )),
                                        ..Default::default()
                                    }],
                                    ..Default::default()
                                }),
                                ..Default::default()
                            })
                        }
                        // Scenario B: run-level untrusted PR block (no blocked actions)
                        2 => WireResponse::proto(&pb::GetRunResponse {
                            run: MessageField::some(sample_pb_run(2, "blocked", false)),
                            ..Default::default()
                        }),
                        // Scenario C: action-level block while run is "running"
                        3 => WireResponse::proto(&pb::GetRunResponse {
                            run: MessageField::some(sample_pb_run(3, "running", false)),
                            graph: MessageField::some(pb::ActionGraph {
                                entries: vec![pb::ActionGraphEntry {
                                    kind: EnumValue::Known(
                                        pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_ACTION,
                                    ),
                                    action: MessageField::some(sample_pb_action(
                                        "act-block-2",
                                        "gate",
                                        "blocked",
                                    )),
                                    ..Default::default()
                                }],
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                        // Scenario D: slow in-flight GetRun (2s) to verify WaitOptions::timeout bounds it
                        4 => WireResponse::proto(&pb::GetRunResponse {
                            run: MessageField::some(sample_pb_run(4, "running", false)),
                            ..Default::default()
                        })
                        .with_delay(Duration::from_secs(2)),
                        other => panic!("unexpected run_number: {other}"),
                    }
                }
                other => panic!("unexpected path: {other}"),
            }
        }
    })
    .await;

    let client = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();

    // Scenario A: transitions + on_update dedup + on_blocked_action dedup per UUID.
    let updates: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let blocked_ids: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let updates_cb = Arc::clone(&updates);
    let blocked_cb = Arc::clone(&blocked_ids);

    let snap = client
        .runs()
        .wait(
            "enactr://ops/wait",
            1,
            WaitOptions::default()
                .max_poll_interval(Duration::from_millis(20))
                .on_update(move |s| updates_cb.lock().unwrap().push(s.run.state.clone()))
                .on_blocked_action(move |a| blocked_cb.lock().unwrap().push(a.id.clone())),
        )
        .await
        .expect("wait to terminal");
    assert_eq!(snap.run.state, "succeeded");
    assert!(snap.run.is_terminal);
    // Polls 2 and 3 have identical signature so on_update fires 3 times, not 4.
    assert_eq!(
        *updates.lock().unwrap(),
        vec!["queued", "running", "succeeded"]
    );
    assert_eq!(*blocked_ids.lock().unwrap(), vec!["act-gate-uuid"]);

    // Scenario B: stop_on_blocked returns on run-level block.
    let snap_run_blocked = client
        .runs()
        .wait(
            "enactr://ops/wait",
            2,
            WaitOptions::default().stop_on_blocked(true),
        )
        .await
        .expect("stop on run-level block");
    assert_eq!(snap_run_blocked.run.state, "blocked");

    // Scenario C: stop_on_blocked returns on action-level block.
    let snap_act_blocked = client
        .runs()
        .wait(
            "enactr://ops/wait",
            3,
            WaitOptions::default().stop_on_blocked(true),
        )
        .await
        .expect("stop on action-level block");
    assert_eq!(snap_act_blocked.run.state, "running");
    assert_eq!(
        snap_act_blocked.graph.entries[0]
            .action
            .as_ref()
            .unwrap()
            .state,
        "blocked"
    );

    // Scenario D: WaitOptions::timeout bounds an in-flight slow GetRun RPC.
    let t0 = Instant::now();
    let err = client
        .runs()
        .wait(
            "enactr://ops/wait",
            4,
            WaitOptions::default().timeout(Duration::from_millis(120)),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Unavailable(_)), "got {err:?}");
    assert!(
        t0.elapsed() < Duration::from_millis(600),
        "wait() overshot timeout on in-flight GetRun: {:?}",
        t0.elapsed()
    );
}

// ---------------------------------------------------------------------------
// 7. Service Round-Trips (flows, runs, metadata tri-state scope, secrets, variables, raw)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wire_service_roundtrips_tristate_scope_graph_fields_and_raw() {
    let observed_scopes: Arc<Mutex<Vec<Option<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let observed_scopes_srv = Arc::clone(&observed_scopes);

    let server = MockServer::start(move |req| match req.path.as_str() {
        "/auth/token" => WireResponse::json(
            200,
            serde_json::json!({ "access_token": TEST_JWT_1, "expires_in": 900 }),
        ),
        // FlowService
        "/enactr.v1.FlowService/GetFlow" => {
            let d = pb::GetFlowRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::GetFlowResponse {
                flow: MessageField::some(sample_pb_flow(&d.flow_ref)),
                ..Default::default()
            })
        }
        "/enactr.v1.FlowService/ListFlows" => {
            let d = pb::ListFlowsRequest::decode_from_slice(&req.body).unwrap();
            assert_eq!(d.query, "rel");
            assert_eq!(d.repository_ref, "github://acme/app");
            WireResponse::proto(&pb::ListFlowsResponse {
                flows: vec![sample_pb_flow("enactr://ops/rel")],
                total_count: 1,
                ..Default::default()
            })
        }
        "/enactr.v1.FlowService/PutFlow" => {
            let d = pb::PutFlowRequest::decode_from_slice(&req.body).unwrap();
            assert!(d.content.contains("actions:"));
            WireResponse::proto(&pb::PutFlowResponse {
                flow: MessageField::some(sample_pb_flow(&d.flow_ref)),
                sha: "sha-put-1".to_owned(),
                ..Default::default()
            })
        }
        "/enactr.v1.FlowService/GetFlowSource" => WireResponse::proto(&pb::GetFlowSourceResponse {
            content: "actions:\n  - label: Test\n    command: true\n".to_owned(),
            sha: "sha-src-1".to_owned(),
            ..Default::default()
        }),
        "/enactr.v1.FlowService/DisableFlow" => {
            let d = pb::DisableFlowRequest::decode_from_slice(&req.body).unwrap();
            assert_eq!(d.reason, "maintenance");
            let mut f = sample_pb_flow(&d.flow_ref);
            f.state = "disabled".to_owned();
            WireResponse::proto(&pb::DisableFlowResponse {
                flow: MessageField::some(f),
                ..Default::default()
            })
        }
        "/enactr.v1.FlowService/EnableFlow" => {
            let d = pb::EnableFlowRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::EnableFlowResponse {
                flow: MessageField::some(sample_pb_flow(&d.flow_ref)),
                ..Default::default()
            })
        }
        "/enactr.v1.FlowService/DeleteFlow" => {
            WireResponse::proto(&pb::DeleteFlowResponse::default())
        }

        // RunService
        "/enactr.v1.RunService/CreateRun" => {
            let d = pb::CreateRunRequest::decode_from_slice(&req.body).unwrap();
            assert_eq!(d.r#ref, "main");
            WireResponse::proto(&pb::CreateRunResponse {
                run: MessageField::some(sample_pb_run(42, "queued", false)),
                ..Default::default()
            })
        }
        "/enactr.v1.RunService/GetDispatchInputs" => {
            WireResponse::proto(&pb::GetDispatchInputsResponse {
                r#ref: "refs/heads/main".to_owned(),
                ref_type: "branch".to_owned(),
                sha: "abc123".to_owned(),
                inputs: vec![pb::DispatchInput {
                    name: "env".to_owned(),
                    r#type: "choice".to_owned(),
                    required: true,
                    options: vec!["staging".to_owned(), "prod".to_owned()],
                    ..Default::default()
                }],
                ..Default::default()
            })
        }
        "/enactr.v1.RunService/GetRun" => WireResponse::proto(&pb::GetRunResponse {
            run: MessageField::some(sample_pb_run(42, "running", false)),
            graph: MessageField::some(pb::ActionGraph {
                entries: vec![pb::ActionGraphEntry {
                    kind: EnumValue::Known(
                        pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_FANOUT,
                    ),
                    level: 1,
                    action: MessageField::some(sample_pb_action("act-1", "test", "running")),
                    fanout_kind: EnumValue::Known(
                        pb::ActionGraphFanoutKind::ACTION_GRAPH_FANOUT_KIND_MATRIX,
                    ),
                    aggregate_state: "running".to_owned(),
                    aggregate_started_at: ts(1_730_000_010),
                    aggregate_finished_at: ts(1_730_000_020),
                    count: 3,
                    label: "Matrix tests".to_owned(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            commit_url: "https://github.com/acme/app/commit/deadbeef".to_owned(),
            ..Default::default()
        }),
        "/enactr.v1.RunService/ListRuns" => WireResponse::proto(&pb::ListRunsResponse {
            runs: vec![sample_pb_run(42, "running", false)],
            ..Default::default()
        }),
        "/enactr.v1.RunService/CancelRun" => WireResponse::proto(&pb::CancelRunResponse {
            run: MessageField::some(sample_pb_run(42, "cancelled", true)),
            ..Default::default()
        }),
        "/enactr.v1.RunService/RetryRun" => {
            let d = pb::RetryRunRequest::decode_from_slice(&req.body).unwrap();
            assert!(d.failed_only);
            WireResponse::proto(&pb::RetryRunResponse {
                run: MessageField::some(sample_pb_run(42, "queued", false)),
                ..Default::default()
            })
        }
        "/enactr.v1.RunService/ApproveRun" => WireResponse::proto(&pb::ApproveRunResponse {
            run: MessageField::some(sample_pb_run(42, "queued", false)),
            ..Default::default()
        }),
        "/enactr.v1.RunService/UnblockAction" => WireResponse::proto(&pb::UnblockActionResponse {
            action: MessageField::some(sample_pb_action("act-gate", "gate", "succeeded")),
            ..Default::default()
        }),
        "/enactr.v1.RunService/SetMetaData" => {
            WireResponse::proto(&pb::SetMetaDataResponse::default())
        }
        "/enactr.v1.RunService/GetMetaData" => WireResponse::proto(&pb::GetMetaDataResponse {
            value: "v1".to_owned(),
            ..Default::default()
        }),
        // Omit annotation in response to exercise fallback preserving `body`.
        "/enactr.v1.RunService/CreateAnnotation" => {
            WireResponse::proto(&pb::CreateAnnotationResponse::default())
        }

        // MetadataService: record exact tri-state `scope` decoded on wire.
        "/enactr.v1.MetadataService/GetMetadata" => {
            let d = pb::GetMetadataRequest::decode_from_slice(&req.body).unwrap();
            observed_scopes_srv.lock().unwrap().push(d.scope.clone());
            WireResponse::proto(&pb::GetMetadataResponse {
                metadata: MessageField::some(pb::Metadata {
                    key: d.key,
                    value: "val".to_owned(),
                    scope: d.scope.unwrap_or_default(),
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        "/enactr.v1.MetadataService/ListMetadata" => {
            let d = pb::ListMetadataRequest::decode_from_slice(&req.body).unwrap();
            observed_scopes_srv.lock().unwrap().push(d.scope.clone());
            WireResponse::proto(&pb::ListMetadataResponse {
                metadata: vec![pb::Metadata {
                    key: "k1".to_owned(),
                    value: "v1".to_owned(),
                    scope: d.scope.unwrap_or_default(),
                    ..Default::default()
                }],
                ..Default::default()
            })
        }
        "/enactr.v1.MetadataService/DeleteMetadata" => {
            let d = pb::DeleteMetadataRequest::decode_from_slice(&req.body).unwrap();
            observed_scopes_srv.lock().unwrap().push(d.scope.clone());
            WireResponse::proto(&pb::DeleteMetadataResponse::default())
        }

        // SecretService
        "/enactr.v1.SecretService/PutSecret" => {
            let d = pb::PutSecretRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::PutSecretResponse {
                secret: MessageField::some(pb::WorkspaceSecret {
                    id: "sec-1".to_owned(),
                    name: d.name,
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        "/enactr.v1.SecretService/ListSecrets" => WireResponse::proto(&pb::ListSecretsResponse {
            secrets: vec![pb::WorkspaceSecret {
                id: "sec-1".to_owned(),
                name: "API_KEY".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        "/enactr.v1.SecretService/DeleteSecret" => {
            WireResponse::proto(&pb::DeleteSecretResponse::default())
        }

        // VariableService
        "/enactr.v1.VariableService/PutVariable" => {
            let d = pb::PutVariableRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::PutVariableResponse {
                variable: MessageField::some(pb::WorkspaceVariable {
                    id: "var-1".to_owned(),
                    name: d.name,
                    value: d.value,
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        "/enactr.v1.VariableService/GetVariable" => {
            let d = pb::GetVariableRequest::decode_from_slice(&req.body).unwrap();
            WireResponse::proto(&pb::GetVariableResponse {
                variable: MessageField::some(pb::WorkspaceVariable {
                    id: "var-1".to_owned(),
                    name: d.name,
                    value: "us-east-1".to_owned(),
                    ..Default::default()
                }),
                ..Default::default()
            })
        }
        "/enactr.v1.VariableService/ListVariables" => {
            WireResponse::proto(&pb::ListVariablesResponse {
                variables: vec![pb::WorkspaceVariable {
                    id: "var-1".to_owned(),
                    name: "REGION".to_owned(),
                    value: "us-east-1".to_owned(),
                    ..Default::default()
                }],
                ..Default::default()
            })
        }
        "/enactr.v1.VariableService/DeleteVariable" => {
            WireResponse::proto(&pb::DeleteVariableResponse::default())
        }

        other => panic!("unexpected path: {other}"),
    })
    .await;

    let client = EnactrClient::builder(server.url())
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap();

    // Flows
    let page = client
        .flows()
        .list(
            ListFlowsOptions::default()
                .query("rel")
                .health([FlowHealth::Passing])
                .sort(FlowSort::Name)
                .repository_ref("github://acme/app"),
        )
        .await
        .unwrap();
    assert_eq!(page.flows.len(), 1);
    let put = client
        .flows()
        .put(
            "enactr://ops/rel",
            "actions:\n  - label: Test\n    command: true\n",
        )
        .await
        .unwrap();
    assert_eq!(put.sha, "sha-put-1");
    #[cfg(feature = "flow")]
    {
        use enactr_sdk::flow::{CommandAction, Flow};
        let authored = Flow::new("Release").add(CommandAction::new("Build", "cargo test"));
        let put_flow = client
            .flows()
            .put("enactr://ops/rel", &authored)
            .await
            .unwrap();
        assert_eq!(put_flow.sha, "sha-put-1");
    }
    let src = client.flows().get_source("enactr://ops/rel").await.unwrap();
    assert_eq!(src.sha, "sha-src-1");
    let dis = client
        .flows()
        .disable("enactr://ops/rel", "maintenance")
        .await
        .unwrap();
    assert_eq!(dis.state, "disabled");
    let en = client.flows().enable("enactr://ops/rel").await.unwrap();
    assert_eq!(en.state, "active");
    client.flows().delete("enactr://ops/rel").await.unwrap();

    // Runs + ActionGraphEntry fields + Annotation fallback body
    let created = client
        .runs()
        .create(CreateRunInput::new("enactr://ops/rel").git_ref("main"))
        .await
        .unwrap();
    assert_eq!(created.number, 42);
    let inputs = client
        .runs()
        .get_dispatch_inputs("enactr://ops/rel", "main")
        .await
        .unwrap();
    assert_eq!(inputs.inputs[0].name, "env");
    let snap = client.runs().get("enactr://ops/rel", 42).await.unwrap();
    let entry = &snap.graph.entries[0];
    assert_eq!(entry.kind, ActionGraphEntryKind::Fanout);
    assert_eq!(entry.fanout_kind, ActionGraphFanoutKind::Matrix);
    assert!(entry.aggregate_started_at.is_some());
    assert!(entry.aggregate_finished_at.is_some());
    assert_eq!(entry.count, 3);
    assert_eq!(entry.label, "Matrix tests");

    let runs_page = client
        .runs()
        .list(ListRunsOptions::for_flow("enactr://ops/rel"))
        .await
        .unwrap();
    assert_eq!(runs_page.runs.len(), 1);
    assert_eq!(
        client
            .runs()
            .cancel("enactr://ops/rel", 42)
            .await
            .unwrap()
            .state,
        "cancelled"
    );
    assert_eq!(
        client
            .runs()
            .retry("enactr://ops/rel", 42, true)
            .await
            .unwrap()
            .state,
        "queued"
    );
    assert_eq!(
        client
            .runs()
            .approve("enactr://ops/rel#42")
            .await
            .unwrap()
            .number,
        42
    );
    assert_eq!(
        client
            .runs()
            .unblock("act-gate", BTreeMap::new())
            .await
            .unwrap()
            .state,
        "succeeded"
    );
    client
        .runs()
        .set_metadata("run-42", "k", "v1")
        .await
        .unwrap();
    assert_eq!(
        client.runs().get_metadata("run-42", "k").await.unwrap(),
        "v1"
    );
    let ann = client
        .runs()
        .create_annotation("run-42", None, AnnotationStyle::Info, "## Fallback Body")
        .await
        .unwrap();
    assert_eq!(
        ann.body, "## Fallback Body",
        "fallback annotation must preserve caller body"
    );

    // Metadata tri-state scope on wire: None vs Some("") vs Some("staging")
    client
        .metadata()
        .get("enactr://ops/rel", "release.digest", None)
        .await
        .unwrap();
    client
        .metadata()
        .get("enactr://ops/rel", "release.digest", Some(""))
        .await
        .unwrap();
    client
        .metadata()
        .get("enactr://ops/rel", "release.digest", Some("staging"))
        .await
        .unwrap();
    client
        .metadata()
        .list("enactr://ops/rel", None)
        .await
        .unwrap();
    client
        .metadata()
        .list("enactr://ops/rel", Some(""))
        .await
        .unwrap();
    client
        .metadata()
        .delete("enactr://ops/rel", "release.digest", Some("staging"))
        .await
        .unwrap();
    assert_eq!(
        *observed_scopes.lock().unwrap(),
        vec![
            None,
            Some(String::new()),
            Some("staging".to_owned()),
            None,
            Some(String::new()),
            Some("staging".to_owned()),
        ],
        "tri-state scope presence must survive wire round-trip intact"
    );

    // Secrets
    let sec = client.secrets().put("API_KEY", b"secret123").await.unwrap();
    assert_eq!(sec.name, "API_KEY");
    assert_eq!(client.secrets().list().await.unwrap().len(), 1);
    client.secrets().delete("API_KEY").await.unwrap();

    // Variables
    let var = client.variables().put("REGION", "us-east-1").await.unwrap();
    assert_eq!(var.value, "us-east-1");
    assert_eq!(
        client.variables().get("REGION").await.unwrap().value,
        "us-east-1"
    );
    assert_eq!(client.variables().list().await.unwrap().len(), 1);
    client.variables().delete("REGION").await.unwrap();

    // Layer 0 raw() escape hatch
    let opts = client.call_options().await.unwrap();
    let raw_resp = client
        .raw()
        .flow()
        .get_flow_with_options(
            pb::GetFlowRequest {
                flow_ref: "enactr://ops/raw".to_owned(),
                ..Default::default()
            },
            opts,
        )
        .await
        .expect("raw GetFlow")
        .into_owned();
    assert_eq!(
        raw_resp.flow.as_option().unwrap().flow_ref,
        "enactr://ops/raw"
    );
}
