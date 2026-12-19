#![cfg(feature = "client")]

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use connectrpc::{ConnectError, ErrorCode};
use enactr_sdk::transport::{SecretString, bearer_options, validate_server_url};
use enactr_sdk::{AnnotationStyle, CreateRunInput, EnactrClient, Error, SecretBytes, WaitOptions};

const RAW_API_TOKEN: &str = "en_api_super_secret_raw_token_999";
const RAW_ACTION_TOKEN: &str = "eyJhbGciOiJFUzI1NiJ9.action_secret_payload.sig999";

#[tokio::test]
async fn builder_url_and_tls_validation() {
    // Non-loopback plaintext http:// rejected by default.
    let err = EnactrClient::builder("http://api.enactr.io")
        .api_token(RAW_API_TOKEN)
        .build()
        .await
        .unwrap_err();
    assert!(
        matches!(err, Error::Config(_)),
        "expected Config, got {err:?}"
    );

    // Non-loopback plaintext http:// allowed when allow_insecure_http(true).
    let insecure = EnactrClient::builder("http://api.enactr.io///")
        .api_token(RAW_API_TOKEN)
        .allow_insecure_http(true)
        .build()
        .await
        .expect("allow_insecure_http(true) must accept non-loopback http://");
    assert_eq!(insecure.server_url(), "http://api.enactr.io");

    // Loopback http:// hosts and https:// allowed by default with trailing slash normalization.
    for (input, expected) in [
        ("http://127.0.0.1:8080/", "http://127.0.0.1:8080"),
        ("http://localhost:8080///", "http://localhost:8080"),
        ("http://[::1]:8080/", "http://[::1]:8080"),
        ("https://api.enactr.io/", "https://api.enactr.io"),
        ("  https://api.enactr.io/v1/  ", "https://api.enactr.io/v1"),
    ] {
        let client = EnactrClient::builder(input)
            .api_token(RAW_API_TOKEN)
            .build()
            .await
            .unwrap_or_else(|e| panic!("URL {input:?} should succeed, got {e:?}"));
        assert_eq!(client.server_url(), expected);
    }

    // Invalid schemes, empty, and malformed URLs rejected.
    for bad_url in [
        "",
        "   ",
        "ftp://example.com",
        "ws://api.enactr.io",
        "not-a-url",
        "http://",
        "https://",
        "http://10.0.0.5:8080",
    ] {
        assert!(
            matches!(validate_server_url(bad_url, false), Err(Error::Config(_))),
            "expected Config error for {bad_url:?}"
        );
        let built = EnactrClient::builder(bad_url)
            .api_token(RAW_API_TOKEN)
            .build()
            .await;
        assert!(
            matches!(built, Err(Error::Config(_))),
            "builder must reject {bad_url:?}"
        );
    }
}

#[tokio::test]
async fn auth_config_validation_and_workspace_immutability() {
    // Missing token rejected.
    let err = EnactrClient::builder("https://api.enactr.io")
        .build()
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Config(_)));

    // Empty / whitespace token rejected.
    for empty in ["", "   \t\n "] {
        let err = EnactrClient::builder("https://api.enactr.io")
            .api_token(empty)
            .build()
            .await
            .unwrap_err();
        assert!(matches!(err, Error::Config(_)));
    }

    // Mutual exclusion of ENACTR_TOKEN + ENACTR_ACTION_TOKEN rejected.
    let both = HashMap::from([
        ("ENACTR_SERVER_URL", "https://api.enactr.io"),
        ("ENACTR_TOKEN", RAW_API_TOKEN),
        ("ENACTR_ACTION_TOKEN", RAW_ACTION_TOKEN),
    ]);
    let err = EnactrClient::from_env_lookup(|k| both.get(k).map(|v| (*v).to_owned()))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Config(_)));

    // Missing URL or missing ENACTR_TOKEN rejected.
    let no_url = HashMap::from([("ENACTR_TOKEN", RAW_API_TOKEN)]);
    assert!(matches!(
        EnactrClient::from_env_lookup(|k| no_url.get(k).map(|v| (*v).to_owned())).await,
        Err(Error::Config(_))
    ));
    let no_tok = HashMap::from([("ENACTR_SERVER_URL", "https://api.enactr.io")]);
    assert!(matches!(
        EnactrClient::from_env_lookup(|k| no_tok.get(k).map(|v| (*v).to_owned())).await,
        Err(Error::Config(_))
    ));

    // ENACTR_URL fallback and ENACTR_WORKSPACE wiring.
    let env_ok = HashMap::from([
        ("ENACTR_URL", "https://api.enactr.io/"),
        ("ENACTR_TOKEN", RAW_API_TOKEN),
        ("ENACTR_WORKSPACE", "acme-prod"),
    ]);
    let from_env = EnactrClient::from_env_lookup(|k| env_ok.get(k).map(|v| (*v).to_owned()))
        .await
        .expect("from_env_lookup should succeed");
    assert_eq!(from_env.server_url(), "https://api.enactr.io");
    assert_eq!(from_env.workspace(), Some("acme-prod"));

    // with_workspace() immutability: parent remains unchanged.
    let parent = EnactrClient::builder("https://api.enactr.io")
        .api_token(RAW_API_TOKEN)
        .timeout(Duration::from_secs(15))
        .build()
        .await
        .expect("build parent");
    assert_eq!(parent.workspace(), None);

    let scoped_a = parent.with_workspace("acme-a");
    let scoped_b = scoped_a.with_workspace("acme-b");
    let cleared = scoped_b.with_workspace("   ");

    assert_eq!(parent.workspace(), None, "parent must stay unchanged");
    assert_eq!(scoped_a.workspace(), Some("acme-a"));
    assert_eq!(scoped_b.workspace(), Some("acme-b"));
    assert_eq!(cleared.workspace(), None);
}

#[tokio::test]
async fn credential_redaction_across_debug_display_and_errors() {
    let secret_str = SecretString::new(RAW_API_TOKEN);
    assert_eq!(format!("{secret_str}"), "[REDACTED]");
    assert_eq!(format!("{secret_str:?}"), "[REDACTED]");

    let secret_val = "super-sensitive-secret-payload-xyz";
    let secret_bytes = SecretBytes::from(secret_val);
    assert_eq!(format!("{secret_bytes}"), "[REDACTED]");
    assert_eq!(format!("{secret_bytes:?}"), "[REDACTED]");

    let builder = EnactrClient::builder("https://api.enactr.io")
        .api_token(RAW_API_TOKEN)
        .workspace("acme");
    let builder_dbg = format!("{builder:?}");
    assert!(!builder_dbg.contains(RAW_API_TOKEN));
    assert!(builder_dbg.contains("[REDACTED]"));

    let client = builder.build().await.expect("build client");
    let client_dbg = format!("{client:?}");
    assert!(!client_dbg.contains(RAW_API_TOKEN));
    assert!(client_dbg.contains("[REDACTED]"));

    // Invalid header characters in token must NEVER leak token value into Error Display/Debug.
    let poisoned_tok = format!("{RAW_API_TOKEN}\r\nX-Injected: bad");
    let hdr_err = bearer_options(&SecretString::new(&poisoned_tok), None).unwrap_err();
    assert!(matches!(hdr_err, Error::Config(_)));
    assert!(!format!("{hdr_err}").contains(RAW_API_TOKEN));
    assert!(!format!("{hdr_err:?}").contains(RAW_API_TOKEN));

    // Oversized secret validation error must NEVER echo secret bytes.
    let huge_secret = format!("{secret_val}{}", "a".repeat(64 * 1024));
    let sec_err = client
        .secrets()
        .put("MY_SECRET", huge_secret.as_bytes())
        .await
        .unwrap_err();
    assert!(matches!(sec_err, Error::InvalidArgument(_)));
    assert!(!format!("{sec_err}").contains(secret_val));
    assert!(!format!("{sec_err:?}").contains(secret_val));

    // Action token error redaction when both tokens are set in env.
    let both = HashMap::from([
        ("ENACTR_SERVER_URL", "https://api.enactr.io"),
        ("ENACTR_TOKEN", RAW_API_TOKEN),
        ("ENACTR_ACTION_TOKEN", RAW_ACTION_TOKEN),
    ]);
    let cfg_err = EnactrClient::from_env_lookup(|k| both.get(k).map(|v| (*v).to_owned()))
        .await
        .unwrap_err();
    assert!(!format!("{cfg_err}").contains(RAW_API_TOKEN));
    assert!(!format!("{cfg_err:?}").contains(RAW_API_TOKEN));
    assert!(!format!("{cfg_err}").contains(RAW_ACTION_TOKEN));
    assert!(!format!("{cfg_err:?}").contains(RAW_ACTION_TOKEN));
}

#[tokio::test]
async fn client_side_payload_validation_rejects_locally_before_network() {
    // Non-routable TEST-NET-1 address proves zero network calls occur: all checks fail locally.
    let client = EnactrClient::builder("https://192.0.2.1:1")
        .api_token(RAW_API_TOKEN)
        .timeout(Duration::from_millis(50))
        .build()
        .await
        .expect("build client");

    // Secrets: empty name, empty value, >64 KiB, invalid UTF-8.
    assert!(matches!(
        client.secrets().put("", b"val").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.secrets().put("KEY", b"").await,
        Err(Error::InvalidArgument(_))
    ));
    let oversized_secret = vec![b's'; 64 * 1024 + 1];
    assert!(matches!(
        client.secrets().put("KEY", &oversized_secret).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.secrets().put("KEY", &[0xff, 0xfe]).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.secrets().delete("   ").await,
        Err(Error::InvalidArgument(_))
    ));

    // Variables: empty name, >64 KiB value.
    let oversized_var = "v".repeat(64 * 1024 + 1);
    assert!(matches!(
        client.variables().put("", "ok").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.variables().put("VAR", &oversized_var).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.variables().get("").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.variables().delete("").await,
        Err(Error::InvalidArgument(_))
    ));

    // Metadata: invalid keys and empty flow_ref.
    let long_key = "a".repeat(256);
    for bad_key in [
        "",
        ".bad",
        "-bad",
        "_bad",
        "bad key",
        "bad/key",
        long_key.as_str(),
    ] {
        assert!(
            matches!(
                client.metadata().get("enactr://ops/f", bad_key, None).await,
                Err(Error::InvalidArgument(_))
            ),
            "metadata.get must reject invalid key {bad_key:?}"
        );
        assert!(
            matches!(
                client
                    .metadata()
                    .delete("enactr://ops/f", bad_key, None)
                    .await,
                Err(Error::InvalidArgument(_))
            ),
            "metadata.delete must reject invalid key {bad_key:?}"
        );
    }
    assert!(matches!(
        client.metadata().get("", "valid.key", None).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.metadata().list("   ", None).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.metadata().delete("", "valid.key", None).await,
        Err(Error::InvalidArgument(_))
    ));

    // Flows: empty flow_ref across all flow methods.
    for empty_ref in ["", "   "] {
        assert!(matches!(
            client.flows().get(empty_ref).await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.flows().put(empty_ref, "actions: []").await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.flows().get_source(empty_ref).await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.flows().delete(empty_ref).await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.flows().disable(empty_ref, "reason").await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.flows().enable(empty_ref).await,
            Err(Error::InvalidArgument(_))
        ));
    }

    // Runs: empty flow_ref, invalid run numbers (0, negative), empty identifiers.
    assert!(matches!(
        client.runs().create(CreateRunInput::new("")).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.runs().get_dispatch_inputs("", "main").await,
        Err(Error::InvalidArgument(_))
    ));
    for bad_num in [0, -1, i32::MIN] {
        assert!(matches!(
            client.runs().get("enactr://ops/f", bad_num).await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.runs().cancel("enactr://ops/f", bad_num).await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client.runs().retry("enactr://ops/f", bad_num, false).await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            client
                .runs()
                .wait("enactr://ops/f", bad_num, WaitOptions::default())
                .await,
            Err(Error::InvalidArgument(_))
        ));
    }
    assert!(matches!(
        client.runs().get("", 1).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.runs().approve("").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.runs().unblock("", BTreeMap::new()).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.runs().set_metadata("", "k", "v").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.runs().set_metadata("run-1", "", "v").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client.runs().get_metadata("", "k").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        client
            .runs()
            .create_annotation("", None, AnnotationStyle::Info, "hi")
            .await,
        Err(Error::InvalidArgument(_))
    ));

    // Invalid Flow struct rejected offline before network when passed to flows().put().
    #[cfg(feature = "flow")]
    {
        let invalid_flow = enactr_sdk::flow::Flow::new("Empty Flow");
        assert!(matches!(
            client
                .flows()
                .put("enactr://ops/empty", &invalid_flow)
                .await,
            Err(Error::FlowValidation(_))
        ));
    }
}

#[test]
fn error_taxonomy_and_connect_status_mapping() {
    // Exercise every Error variant's Display and Debug.
    let all_variants: Vec<Error> = vec![
        Error::Config("bad cfg".into()),
        Error::TokenExchange("502 bad gateway".into()),
        Error::Unauthenticated("bad token".into()),
        Error::PermissionDenied("viewer cannot write".into()),
        Error::NotFound("missing flow".into()),
        Error::FailedPrecondition("flow disabled".into()),
        Error::InvalidArgument("bad key".into()),
        Error::ResourceExhausted("rate limited".into()),
        Error::Unavailable("try later".into()),
        Error::FlowValidation("cycle detected".into()),
        Error::Rpc(ConnectError::new(ErrorCode::Internal, "internal boom")),
    ];
    assert_eq!(all_variants.len(), 11);
    for err in &all_variants {
        assert!(!err.to_string().is_empty());
        assert!(!format!("{err:?}").is_empty());
    }

    // Exercise Connect ErrorCode -> typed Error mapping for every code.
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::Unauthenticated, "unauth")),
        Error::Unauthenticated(m) if m == "unauth"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::PermissionDenied, "denied")),
        Error::PermissionDenied(m) if m == "denied"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::NotFound, "missing")),
        Error::NotFound(m) if m == "missing"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::FailedPrecondition, "precond")),
        Error::FailedPrecondition(m) if m == "precond"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::InvalidArgument, "invalid")),
        Error::InvalidArgument(m) if m == "invalid"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::ResourceExhausted, "quota")),
        Error::ResourceExhausted(m) if m == "quota"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::Unavailable, "down")),
        Error::Unavailable(m) if m == "down"
    ));
    assert!(matches!(
        Error::from(ConnectError::new(ErrorCode::DeadlineExceeded, "timeout")),
        Error::Unavailable(m) if m == "timeout"
    ));

    // Unmapped Connect codes fall through to Error::Rpc preserving code.
    for code in [
        ErrorCode::Canceled,
        ErrorCode::Unknown,
        ErrorCode::AlreadyExists,
        ErrorCode::Aborted,
        ErrorCode::OutOfRange,
        ErrorCode::Unimplemented,
        ErrorCode::Internal,
        ErrorCode::DataLoss,
    ] {
        let mapped = Error::from_connect_error(ConnectError::new(code, "unmapped"));
        assert!(
            matches!(mapped, Error::Rpc(ref ce) if ce.code == code),
            "expected Error::Rpc for {code:?}, got {mapped:?}"
        );
    }

    // Empty ConnectError message falls back to Display string.
    let empty_msg = Error::from_connect_error(ConnectError::new(ErrorCode::NotFound, ""));
    assert!(matches!(empty_msg, Error::NotFound(m) if !m.is_empty()));
}

#[cfg(feature = "raw-proto")]
mod proto_roundtrip {
    use buffa::{EnumValue, Message, MessageField};
    use buffa_types::google::protobuf::Timestamp;
    use enactr_sdk::proto::enactr::runtime::v1 as rt;
    use enactr_sdk::proto::enactr::v1;
    use enactr_sdk::{
        ActionGraph, ActionInfo, Annotation, DispatchInput, FlowHealth, FlowInfo, Metadata,
        RunInfo, SecretEvent, WorkspaceSecret, WorkspaceVariable,
    };

    fn roundtrip<M: Message + PartialEq + std::fmt::Debug>(msg: &M) -> M {
        let bytes = msg.encode_to_vec();
        let decoded = M::decode_from_slice(&bytes)
            .unwrap_or_else(|e| panic!("decode failed for {}: {e}", std::any::type_name::<M>()));
        assert_eq!(
            &decoded,
            msg,
            "round-trip mismatch for {}",
            std::any::type_name::<M>()
        );
        decoded
    }

    fn ts(seconds: i64, nanos: i32) -> MessageField<Timestamp, buffa::Inline<Timestamp>> {
        MessageField::some(Timestamp {
            seconds,
            nanos,
            ..Default::default()
        })
    }

    fn sample_flow() -> v1::Flow {
        v1::Flow {
            id: "flow-1".into(),
            created_at: ts(1_730_000_000, 123_000_000),
            updated_at: ts(1_730_000_100, 0),
            workspace_id: "ws-1".into(),
            concurrency: 2,
            health: EnumValue::Known(v1::FlowHealth::FLOW_HEALTH_PASSING),
            last_run_at: ts(1_730_000_050, 500_000),
            last_run_number: 42,
            next_scheduled_at: ts(1_730_010_000, 0),
            scheduled: true,
            source: "stored".into(),
            owner: "acme".into(),
            repo: "payments".into(),
            path: ".enactr/flows/release.yaml".into(),
            file: "release.yaml".into(),
            display_name: "Payments Release".into(),
            on_default_branch: true,
            state: "active".into(),
            flow_ref: "enactr://ops/release".into(),
            ..Default::default()
        }
    }

    fn sample_run() -> v1::Run {
        v1::Run {
            id: "run-1".into(),
            flow_id: "flow-1".into(),
            number: 7,
            attempt: 2,
            state: "running".into(),
            is_terminal: false,
            event_name: "pull_request".into(),
            event_action: "synchronize".into(),
            r#ref: "refs/heads/feat/sdk".into(),
            ref_name: "feat/sdk".into(),
            ref_type: "branch".into(),
            sha: "deadbeef".into(),
            message: "test commit".into(),
            head_ref: "feat/sdk".into(),
            base_ref: "main".into(),
            head_sha: "deadbeef".into(),
            pull_request_number: 123,
            actor: "alice".into(),
            triggering_actor: "bob".into(),
            trusted: true,
            inputs: [("env".into(), "staging".into())].into_iter().collect(),
            env: [("CI".into(), "true".into())].into_iter().collect(),
            meta_data: [("ticket".into(), "CHG-1".into())].into_iter().collect(),
            created_at: ts(1_730_000_000, 0),
            started_at: ts(1_730_000_005, 0),
            finished_at: MessageField::none(),
            ..Default::default()
        }
    }

    fn sample_action() -> v1::Action {
        v1::Action {
            id: "act-1".into(),
            run_id: "run-1".into(),
            key: "deploy".into(),
            label: "Deploy service".into(),
            action_type: "helm".into(),
            state: "blocked".into(),
            is_terminal: false,
            exit_code: 0,
            prompt: "Confirm rollout".into(),
            input_fields: vec![v1::DispatchInput {
                name: "ticket".into(),
                r#type: "string".into(),
                description: "Change ticket".into(),
                required: true,
                default: "CHG-0000".into(),
                options: vec!["CHG-0000".into(), "CHG-0001".into()],
                ..Default::default()
            }],
            error_type: String::new(),
            error_reason: String::new(),
            created_at: ts(1_730_000_001, 0),
            started_at: ts(1_730_000_002, 0),
            finished_at: MessageField::none(),
            ..Default::default()
        }
    }

    fn sample_metadata() -> v1::Metadata {
        v1::Metadata {
            flow_id: "flow-1".into(),
            scope: "branch:main".into(),
            key: "release.digest".into(),
            value: "sha256:abc123".into(),
            run_id: "run-1".into(),
            action_id: "act-1".into(),
            created_at: ts(1_730_000_010, 0),
            updated_at: ts(1_730_000_020, 0),
            ..Default::default()
        }
    }

    #[test]
    fn proto3_optional_scope_presence_distinguishes_none_empty_and_value() {
        for (req_none, req_empty, req_val) in [
            (
                v1::GetMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    key: "k".into(),
                    scope: None,
                    ..Default::default()
                }
                .encode_to_vec(),
                v1::GetMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    key: "k".into(),
                    scope: Some(String::new()),
                    ..Default::default()
                }
                .encode_to_vec(),
                v1::GetMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    key: "k".into(),
                    scope: Some("branch:main".into()),
                    ..Default::default()
                }
                .encode_to_vec(),
            ),
            (
                v1::ListMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    scope: None,
                    ..Default::default()
                }
                .encode_to_vec(),
                v1::ListMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    scope: Some(String::new()),
                    ..Default::default()
                }
                .encode_to_vec(),
                v1::ListMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    scope: Some("branch:main".into()),
                    ..Default::default()
                }
                .encode_to_vec(),
            ),
            (
                v1::DeleteMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    key: "k".into(),
                    scope: None,
                    ..Default::default()
                }
                .encode_to_vec(),
                v1::DeleteMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    key: "k".into(),
                    scope: Some(String::new()),
                    ..Default::default()
                }
                .encode_to_vec(),
                v1::DeleteMetadataRequest {
                    flow_ref: "enactr://ops/f".into(),
                    key: "k".into(),
                    scope: Some("branch:main".into()),
                    ..Default::default()
                }
                .encode_to_vec(),
            ),
        ] {
            // Wire bytes MUST differ between absent (`None`), explicit empty (`Some("")`), and value.
            assert_ne!(
                req_none, req_empty,
                "None vs Some(\"\") must differ on wire"
            );
            assert_ne!(req_empty, req_val);
            assert_ne!(req_none, req_val);
        }

        // Verify decoded Option<String> preserves exact presence semantics.
        for scope in [None, Some(String::new()), Some("branch:main".to_owned())] {
            let g = roundtrip(&v1::GetMetadataRequest {
                flow_ref: "enactr://ops/f".into(),
                key: "release.digest".into(),
                scope: scope.clone(),
                ..Default::default()
            });
            assert_eq!(g.scope, scope);

            let l = roundtrip(&v1::ListMetadataRequest {
                flow_ref: "enactr://ops/f".into(),
                scope: scope.clone(),
                ..Default::default()
            });
            assert_eq!(l.scope, scope);

            let d = roundtrip(&v1::DeleteMetadataRequest {
                flow_ref: "enactr://ops/f".into(),
                key: "release.digest".into(),
                scope: scope.clone(),
                ..Default::default()
            });
            assert_eq!(d.scope, scope);
        }
    }

    #[test]
    fn all_31_public_rpc_request_and_response_messages_roundtrip() {
        // Shared common.proto Resources message.
        let res = roundtrip(&v1::Resources {
            cpu: "4".into(),
            memory: "8Gi".into(),
            ..Default::default()
        });
        assert_eq!(res.cpu, "4");
        assert_eq!(res.memory, "8Gi");

        // --- 1..7 FlowService (7 RPCs) ---
        let flow = sample_flow();
        roundtrip(&v1::PutFlowRequest {
            flow_ref: "enactr://ops/release".into(),
            content: "name: Release\nactions:\n  - command: echo ok\n".into(),
            ..Default::default()
        });
        roundtrip(&v1::PutFlowResponse {
            flow: MessageField::some(flow.clone()),
            sha: "sha256:1234".into(),
            ..Default::default()
        });
        roundtrip(&v1::GetFlowSourceRequest {
            flow_ref: "enactr://ops/release".into(),
            ..Default::default()
        });
        roundtrip(&v1::GetFlowSourceResponse {
            content: "actions:\n  - command: echo ok\n".into(),
            sha: "sha256:1234".into(),
            ..Default::default()
        });
        roundtrip(&v1::DeleteFlowRequest {
            flow_ref: "enactr://ops/release".into(),
            ..Default::default()
        });
        roundtrip(&v1::DeleteFlowResponse::default());
        roundtrip(&v1::DisableFlowRequest {
            flow_ref: "enactr://ops/release".into(),
            reason: "maintenance".into(),
            ..Default::default()
        });
        roundtrip(&v1::DisableFlowResponse {
            flow: MessageField::some(flow.clone()),
            ..Default::default()
        });
        roundtrip(&v1::EnableFlowRequest {
            flow_ref: "enactr://ops/release".into(),
            ..Default::default()
        });
        roundtrip(&v1::EnableFlowResponse {
            flow: MessageField::some(flow.clone()),
            ..Default::default()
        });
        roundtrip(&v1::GetFlowRequest {
            flow_ref: "enactr://ops/release".into(),
            ..Default::default()
        });
        roundtrip(&v1::GetFlowResponse {
            flow: MessageField::some(flow.clone()),
            ..Default::default()
        });
        roundtrip(&v1::ListFlowsRequest {
            page_size: 25,
            page_token: "tok-1".into(),
            query: "release".into(),
            health: vec![
                EnumValue::Known(v1::FlowHealth::FLOW_HEALTH_RUNNING),
                EnumValue::Known(v1::FlowHealth::FLOW_HEALTH_FAILING),
                EnumValue::Known(v1::FlowHealth::FLOW_HEALTH_BLOCKED),
            ],
            idle_days: 7,
            sort: EnumValue::Known(v1::FlowSort::FLOW_SORT_LAST_RUN),
            repository_ref: "github://acme/payments".into(),
            ..Default::default()
        });
        roundtrip(&v1::ListFlowsResponse {
            flows: vec![flow.clone()],
            next_page_token: "tok-2".into(),
            total_count: 10,
            ..Default::default()
        });

        // --- 8..18 RunService (11 RPCs) ---
        let run = sample_run();
        let action = sample_action();
        let annotation = v1::Annotation {
            id: "ann-1".into(),
            run_id: "run-1".into(),
            action_id: "act-1".into(),
            style: "success".into(),
            body: "## Deployed".into(),
            created_at: ts(1_730_000_030, 0),
            ..Default::default()
        };
        let graph = v1::ActionGraph {
            entries: vec![v1::ActionGraphEntry {
                kind: EnumValue::Known(v1::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_ACTION),
                level: 1,
                action: MessageField::some(action.clone()),
                fanout_kind: EnumValue::Known(
                    v1::ActionGraphFanoutKind::ACTION_GRAPH_FANOUT_KIND_MATRIX,
                ),
                aggregate_state: "running".into(),
                aggregate_started_at: ts(1_730_000_002, 0),
                aggregate_finished_at: MessageField::none(),
                count: 2,
                label: "Deploy matrix".into(),
                ..Default::default()
            }],
            ..Default::default()
        };

        roundtrip(&v1::CreateRunRequest {
            flow_ref: "enactr://ops/release".into(),
            r#ref: "main".into(),
            env: [("K".into(), "V".into())].into_iter().collect(),
            meta_data: [("m".into(), "1".into())].into_iter().collect(),
            inputs: [("env".into(), "prod".into())].into_iter().collect(),
            ..Default::default()
        });
        roundtrip(&v1::CreateRunResponse {
            run: MessageField::some(run.clone()),
            ..Default::default()
        });
        roundtrip(&v1::GetDispatchInputsRequest {
            flow_ref: "enactr://ops/release".into(),
            r#ref: "main".into(),
            ..Default::default()
        });
        roundtrip(&v1::GetDispatchInputsResponse {
            r#ref: "refs/heads/main".into(),
            ref_type: "branch".into(),
            sha: "abc123".into(),
            inputs: action.input_fields.clone(),
            ..Default::default()
        });
        roundtrip(&v1::GetRunRequest {
            flow_ref: "enactr://ops/release".into(),
            run_number: 7,
            ..Default::default()
        });
        roundtrip(&v1::GetRunResponse {
            run: MessageField::some(run.clone()),
            graph: MessageField::some(graph.clone()),
            commit_url: "https://github.com/acme/payments/commit/deadbeef".into(),
            head_commit_url: "https://github.com/acme/payments/commit/deadbeef".into(),
            pull_request_url: "https://github.com/acme/payments/pull/123".into(),
            superseded_action_ids: [("old-1".into(), "act-1".into())].into_iter().collect(),
            annotations: vec![annotation.clone()],
            ..Default::default()
        });
        roundtrip(&v1::ListRunsRequest {
            flow_ref: "enactr://ops/release".into(),
            state: "running".into(),
            page_size: 20,
            page_token: "next".into(),
            ..Default::default()
        });
        roundtrip(&v1::ListRunsResponse {
            runs: vec![run.clone()],
            next_page_token: "next-2".into(),
            ..Default::default()
        });
        roundtrip(&v1::CancelRunRequest {
            flow_ref: "enactr://ops/release".into(),
            run_number: 7,
            ..Default::default()
        });
        roundtrip(&v1::CancelRunResponse {
            run: MessageField::some(run.clone()),
            ..Default::default()
        });
        roundtrip(&v1::RetryRunRequest {
            flow_ref: "enactr://ops/release".into(),
            run_number: 7,
            failed_only: true,
            ..Default::default()
        });
        roundtrip(&v1::RetryRunResponse {
            run: MessageField::some(run.clone()),
            ..Default::default()
        });
        roundtrip(&v1::ApproveRunRequest {
            run_ref: "enactr://ops/release#7".into(),
            ..Default::default()
        });
        roundtrip(&v1::ApproveRunResponse {
            run: MessageField::some(run.clone()),
            ..Default::default()
        });
        roundtrip(&v1::UnblockActionRequest {
            action_id: "act-1".into(),
            fields: [("ticket".into(), "CHG-42".into())].into_iter().collect(),
            ..Default::default()
        });
        roundtrip(&v1::UnblockActionResponse {
            action: MessageField::some(action.clone()),
            ..Default::default()
        });
        roundtrip(&v1::SetMetaDataRequest {
            run_id: "run-1".into(),
            key: "build.sha".into(),
            value: "deadbeef".into(),
            ..Default::default()
        });
        roundtrip(&v1::SetMetaDataResponse::default());
        roundtrip(&v1::GetMetaDataRequest {
            run_id: "run-1".into(),
            key: "build.sha".into(),
            ..Default::default()
        });
        roundtrip(&v1::GetMetaDataResponse {
            value: "deadbeef".into(),
            ..Default::default()
        });
        roundtrip(&v1::CreateAnnotationRequest {
            run_id: "run-1".into(),
            action_id: "act-1".into(),
            style: "info".into(),
            body: "hello".into(),
            ..Default::default()
        });
        roundtrip(&v1::CreateAnnotationResponse {
            annotation: MessageField::some(annotation.clone()),
            ..Default::default()
        });

        // --- 19..21 MetadataService (3 RPCs) ---
        let meta = sample_metadata();
        roundtrip(&v1::GetMetadataRequest {
            flow_ref: "enactr://ops/release".into(),
            key: "release.digest".into(),
            scope: Some("branch:main".into()),
            ..Default::default()
        });
        roundtrip(&v1::GetMetadataResponse {
            metadata: MessageField::some(meta.clone()),
            ..Default::default()
        });
        roundtrip(&v1::ListMetadataRequest {
            flow_ref: "enactr://ops/release".into(),
            scope: Some(String::new()),
            ..Default::default()
        });
        roundtrip(&v1::ListMetadataResponse {
            metadata: vec![meta.clone()],
            ..Default::default()
        });
        roundtrip(&v1::DeleteMetadataRequest {
            flow_ref: "enactr://ops/release".into(),
            key: "release.digest".into(),
            scope: None,
            ..Default::default()
        });
        roundtrip(&v1::DeleteMetadataResponse::default());

        // --- 22..25 SecretService (4 RPCs) ---
        let ws_secret = v1::WorkspaceSecret {
            id: "sec-1".into(),
            name: "GHCR_TOKEN".into(),
            workspace_id: "ws-1".into(),
            created_by: "user-1".into(),
            created_at: ts(1_730_000_000, 0),
            updated_at: ts(1_730_000_100, 0),
            ..Default::default()
        };
        let ws_event = v1::WorkspaceSecretEvent {
            id: 99,
            event_type: "put".into(),
            secret_names: vec!["GHCR_TOKEN".into()],
            actor_id: "user-1".into(),
            action_id: "act-1".into(),
            run_id: "run-1".into(),
            created_at: ts(1_730_000_100, 0),
            actor_display: "Alice".into(),
            flow_name: "Payments Release".into(),
            run_number: 7,
            action_label: "Deploy service".into(),
            ..Default::default()
        };
        roundtrip(&v1::PutSecretRequest {
            name: "GHCR_TOKEN".into(),
            value: b"secret-bytes".to_vec(),
            ..Default::default()
        });
        roundtrip(&v1::PutSecretResponse {
            secret: MessageField::some(ws_secret.clone()),
            ..Default::default()
        });
        roundtrip(&v1::ListSecretsRequest::default());
        roundtrip(&v1::ListSecretsResponse {
            secrets: vec![ws_secret.clone()],
            ..Default::default()
        });
        roundtrip(&v1::DeleteSecretRequest {
            name: "GHCR_TOKEN".into(),
            ..Default::default()
        });
        roundtrip(&v1::DeleteSecretResponse::default());
        roundtrip(&v1::ListSecretEventsRequest {
            name: "GHCR_TOKEN".into(),
            limit: 50,
            before_id: 100,
            ..Default::default()
        });
        roundtrip(&v1::ListSecretEventsResponse {
            events: vec![ws_event.clone()],
            ..Default::default()
        });

        // --- 26..29 VariableService (4 RPCs) ---
        let ws_var = v1::WorkspaceVariable {
            id: "var-1".into(),
            name: "REGION".into(),
            value: "us-east-1".into(),
            workspace_id: "ws-1".into(),
            created_by: "user-1".into(),
            created_at: ts(1_730_000_000, 0),
            updated_at: ts(1_730_000_100, 0),
            ..Default::default()
        };
        roundtrip(&v1::PutVariableRequest {
            name: "REGION".into(),
            value: "us-east-1".into(),
            ..Default::default()
        });
        roundtrip(&v1::PutVariableResponse {
            variable: MessageField::some(ws_var.clone()),
            ..Default::default()
        });
        roundtrip(&v1::GetVariableRequest {
            name: "REGION".into(),
            ..Default::default()
        });
        roundtrip(&v1::GetVariableResponse {
            variable: MessageField::some(ws_var.clone()),
            ..Default::default()
        });
        roundtrip(&v1::ListVariablesRequest::default());
        roundtrip(&v1::ListVariablesResponse {
            variables: vec![ws_var.clone()],
            ..Default::default()
        });
        roundtrip(&v1::DeleteVariableRequest {
            name: "REGION".into(),
            ..Default::default()
        });
        roundtrip(&v1::DeleteVariableResponse::default());

        // --- 30..31 ActionContextService (2 RPCs) ---
        roundtrip(&rt::UploadActionsRequest {
            run_id: "run-1".into(),
            action_id: "act-1".into(),
            actions_yaml: "actions:\n  - command: echo dynamic\n".into(),
            ..Default::default()
        });
        roundtrip(&rt::UploadActionsResponse {
            actions_created: 1,
            inserted_actions: vec![action.clone()],
            ..Default::default()
        });
        roundtrip(&rt::SetMetadataRequest {
            key: "release.digest".into(),
            value: "sha256:abc123".into(),
            ..Default::default()
        });
        roundtrip(&rt::SetMetadataResponse {
            metadata: MessageField::some(meta.clone()),
            ..Default::default()
        });

        // Verify SDK domain conversions preserve proto fields faithfully.
        let flow_info = FlowInfo::from(flow);
        assert_eq!(flow_info.health, FlowHealth::Passing);
        assert_eq!(flow_info.flow_ref, "enactr://ops/release");
        assert!(flow_info.created_at.is_some());

        let run_info = RunInfo::from(run);
        assert_eq!(run_info.number, 7);
        assert_eq!(
            run_info.inputs.get("env").map(String::as_str),
            Some("staging")
        );

        let act_info = ActionInfo::from(action);
        assert_eq!(act_info.input_fields.len(), 1);
        assert_eq!(
            act_info.input_fields[0],
            DispatchInput::from(v1::DispatchInput {
                name: "ticket".into(),
                r#type: "string".into(),
                description: "Change ticket".into(),
                required: true,
                default: "CHG-0000".into(),
                options: vec!["CHG-0000".into(), "CHG-0001".into()],
                ..Default::default()
            })
        );

        let ag = ActionGraph::from(graph);
        assert_eq!(ag.entries.len(), 1);
        assert_eq!(ag.entries[0].count, 2);

        assert_eq!(Annotation::from(annotation).style, "success");
        assert_eq!(Metadata::from(meta).scope, "branch:main");
        assert_eq!(WorkspaceSecret::from(ws_secret).name, "GHCR_TOKEN");
        assert_eq!(SecretEvent::from(ws_event).id, 99);
        assert_eq!(WorkspaceVariable::from(ws_var).value, "us-east-1");
    }
}
