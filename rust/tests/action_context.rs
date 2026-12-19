#![cfg(feature = "client")]

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use enactr_sdk::{ActionContext, ActionEnv, Error};
use serde::Deserialize;

const ACTION_TOKEN: &str = "eyJhbGciOiJFUzI1NiJ9.action_ctx_secret_payload.sig777";
const API_TOKEN: &str = "en_api_conflicting_token_777";

fn full_env_map() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        ("ENACTR_URL", "https://api.enactr.io/"),
        ("ENACTR_ACTION_TOKEN", ACTION_TOKEN),
        ("ENACTR_RUN_ID", "run-0195a000-0000-7000-8000-000000000001"),
        ("ENACTR_RUN_NUMBER", "42"),
        ("ENACTR_RUN_ATTEMPT", "3"),
        (
            "ENACTR_ACTION_ID",
            "act-0195a000-0000-7000-8000-000000000002",
        ),
        ("ENACTR_ACTION_KEY", "deploy-prod"),
        (
            "ENACTR_FLOW_ID",
            "flow-0195a000-0000-7000-8000-000000000003",
        ),
        (
            "ENACTR_FLOW_REF",
            "acme/payments/.enactr/flows/release.yaml@refs/heads/main",
        ),
        ("ENACTR_WORKSPACE", "acme-prod"),
        ("ENACTR_COMMIT", "deadbeefcafebabe0123456789abcdef01234567"),
        ("ENACTR_BRANCH", "release/v2"),
        ("ENACTR_TAG", "v2.1.0"),
        ("ENACTR_PR_NUMBER", "88"),
        ("ENACTR_TRUSTED", "true"),
        ("ENACTR_CACHE_DIR", "/var/cache/enactr"),
        (
            "ENACTR_INPUTS",
            r#"{"env":"production","retries":5,"dry_run":false,"targets":["us-east-1","eu-west-1"],"meta":{"owner":"platform","tier":1}}"#,
        ),
        (
            "ENACTR_UNBLOCK_INPUTS",
            r#"{"change_ticket":"CHG-9001","confirmed":true,"window_mins":30}"#,
        ),
    ])
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct MetaInput {
    owner: String,
    tier: u32,
}

#[test]
fn parses_all_18_enactr_env_vars_via_action_context_and_action_env() {
    let vars = full_env_map();

    let env = ActionEnv::from_map(&vars).expect("ActionEnv::from_map");
    assert_eq!(env.run_id(), "run-0195a000-0000-7000-8000-000000000001");
    assert_eq!(env.run_number(), 42);
    assert_eq!(env.run_attempt(), 3);
    assert_eq!(env.action_id(), "act-0195a000-0000-7000-8000-000000000002");
    assert_eq!(env.action_key(), "deploy-prod");
    assert_eq!(env.flow_id(), "flow-0195a000-0000-7000-8000-000000000003");
    assert_eq!(
        env.flow_ref(),
        "acme/payments/.enactr/flows/release.yaml@refs/heads/main"
    );
    assert_eq!(env.workspace(), Some("acme-prod"));
    assert_eq!(env.commit(), "deadbeefcafebabe0123456789abcdef01234567");
    assert_eq!(env.branch(), "release/v2");
    assert_eq!(env.tag(), Some("v2.1.0"));
    assert_eq!(env.pr_number(), Some(88));
    assert!(env.trusted());
    assert_eq!(env.cache_dir(), Some(Path::new("/var/cache/enactr")));
    assert_eq!(
        env.inputs().get("env").map(String::as_str),
        Some("production")
    );
    assert_eq!(env.inputs().get("retries").map(String::as_str), Some("5"));
    assert_eq!(
        env.unblock_inputs()
            .get("change_ticket")
            .map(String::as_str),
        Some("CHG-9001")
    );

    let ctx = ActionContext::from_map(&vars).expect("ActionContext::from_map");
    assert_eq!(ctx.server_url(), "https://api.enactr.io");
    assert_eq!(ctx.run_id(), env.run_id());
    assert_eq!(ctx.run_number(), 42);
    assert_eq!(ctx.run_attempt(), 3);
    assert_eq!(ctx.action_id(), env.action_id());
    assert_eq!(ctx.action_key(), "deploy-prod");
    assert_eq!(ctx.flow_id(), env.flow_id());
    assert_eq!(ctx.flow_ref(), env.flow_ref());
    assert_eq!(ctx.workspace(), Some("acme-prod"));
    assert_eq!(ctx.commit(), env.commit());
    assert_eq!(ctx.sha(), env.commit());
    assert_eq!(ctx.branch(), "release/v2");
    assert_eq!(ctx.ref_name(), "release/v2");
    assert_eq!(ctx.tag(), Some("v2.1.0"));
    assert_eq!(ctx.pr_number(), Some(88));
    assert_eq!(ctx.pull_request(), Some(88));
    assert!(ctx.trusted());
    assert_eq!(ctx.cache_dir(), Some(Path::new("/var/cache/enactr")));
    assert_eq!(ctx.env().run_id(), env.run_id());

    // ENACTR_SERVER_URL takes precedence over ENACTR_URL when both are provided.
    let mut with_server_url = vars.clone();
    with_server_url.insert("ENACTR_SERVER_URL", "https://override.enactr.io///");
    let ctx2 = ActionContext::from_map(&with_server_url).expect("server_url precedence");
    assert_eq!(ctx2.server_url(), "https://override.enactr.io");

    // ENACTR_TRUSTED variants ("1", "TRUE", "false", "0", absent).
    for (raw, expected) in [("1", true), ("TRUE", true), ("false", false), ("0", false)] {
        let mut m = vars.clone();
        m.insert("ENACTR_TRUSTED", raw);
        let e = ActionEnv::from_map(&m).unwrap();
        assert_eq!(e.trusted(), expected, "ENACTR_TRUSTED={raw:?}");
    }
}

#[test]
fn typed_input_and_unblock_input_deserialization_and_event_file() {
    let vars = full_env_map();
    let ctx = ActionContext::from_map(&vars).expect("ActionContext::from_map");

    assert_eq!(
        ctx.input::<String>("env").unwrap(),
        Some("production".to_owned())
    );
    assert_eq!(ctx.input::<u32>("retries").unwrap(), Some(5));
    assert_eq!(ctx.input::<bool>("dry_run").unwrap(), Some(false));
    assert_eq!(
        ctx.input::<Vec<String>>("targets").unwrap(),
        Some(vec!["us-east-1".to_owned(), "eu-west-1".to_owned()])
    );
    assert_eq!(
        ctx.input::<MetaInput>("meta").unwrap(),
        Some(MetaInput {
            owner: "platform".to_owned(),
            tier: 1,
        })
    );
    assert_eq!(ctx.input::<String>("nonexistent").unwrap(), None);

    // Type mismatch returns Error::InvalidArgument.
    assert!(matches!(
        ctx.input::<u32>("env"),
        Err(Error::InvalidArgument(_))
    ));

    // Unblock inputs typed decoding.
    assert_eq!(
        ctx.unblock_input::<String>("change_ticket").unwrap(),
        Some("CHG-9001".to_owned())
    );
    assert_eq!(ctx.unblock_input::<bool>("confirmed").unwrap(), Some(true));
    assert_eq!(ctx.unblock_input::<i32>("window_mins").unwrap(), Some(30));
    assert_eq!(ctx.unblock_input::<String>("missing").unwrap(), None);
    assert!(matches!(
        ctx.unblock_input::<u32>("change_ticket"),
        Err(Error::InvalidArgument(_))
    ));

    // ENACTR_EVENT_PATH JSON file reading via a real temp file.
    let tmp = tempfile::NamedTempFile::new().expect("temp event file");
    std::fs::write(tmp.path(), r#"{"owner":"platform","tier":2}"#).expect("write event");
    let mut btree: BTreeMap<String, String> = vars
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    btree.insert(
        "ENACTR_EVENT_PATH".to_owned(),
        tmp.path().display().to_string(),
    );
    let ctx_ev = ActionContext::from_map(&btree).expect("ctx with event");
    assert_eq!(
        ctx_ev.read_event::<MetaInput>().unwrap(),
        Some(MetaInput {
            owner: "platform".to_owned(),
            tier: 2,
        })
    );
}

#[test]
fn rejects_missing_required_env_malformed_json_invalid_ints_and_insecure_http() {
    // Missing URL.
    assert!(matches!(
        ActionContext::from_map([("ENACTR_ACTION_TOKEN", ACTION_TOKEN)]),
        Err(Error::Config(_))
    ));

    // Missing action token.
    assert!(matches!(
        ActionContext::from_map([("ENACTR_URL", "https://api.enactr.io")]),
        Err(Error::Config(_))
    ));

    // Empty / whitespace action token.
    assert!(matches!(
        ActionContext::from_map([
            ("ENACTR_URL", "https://api.enactr.io"),
            ("ENACTR_ACTION_TOKEN", "   "),
        ]),
        Err(Error::Config(_))
    ));

    // Mutual exclusion with ENACTR_TOKEN.
    assert!(matches!(
        ActionContext::from_map([
            ("ENACTR_URL", "https://api.enactr.io"),
            ("ENACTR_ACTION_TOKEN", ACTION_TOKEN),
            ("ENACTR_TOKEN", API_TOKEN),
        ]),
        Err(Error::Config(_))
    ));

    // Malformed JSON and non-object JSON in ENACTR_INPUTS and ENACTR_UNBLOCK_INPUTS.
    for key in ["ENACTR_INPUTS", "ENACTR_UNBLOCK_INPUTS"] {
        for bad_json in ["{not valid json", "[1, 2, 3]", "\"just a string\"", "42"] {
            let err = ActionContext::from_map([
                ("ENACTR_URL", "https://api.enactr.io"),
                ("ENACTR_ACTION_TOKEN", ACTION_TOKEN),
                (key, bad_json),
            ])
            .unwrap_err();
            assert!(
                matches!(err, Error::Config(_)),
                "expected Config error for {key}={bad_json:?}, got {err:?}"
            );
        }
    }

    // Invalid integer env vars.
    for int_key in [
        "ENACTR_RUN_NUMBER",
        "ENACTR_RUN_ATTEMPT",
        "ENACTR_PR_NUMBER",
        "ENACTR_PULL_REQUEST",
        "ENACTR_PARALLEL_JOB",
        "ENACTR_PARALLEL_JOB_COUNT",
    ] {
        for bad_int in ["abc", "12.5", "999999999999999999999"] {
            let err = ActionEnv::from_map([(int_key, bad_int)]).unwrap_err();
            assert!(
                matches!(err, Error::Config(_)),
                "expected Config error for {int_key}={bad_int:?}, got {err:?}"
            );
        }
    }

    // Non-loopback plaintext http:// rejected by default.
    assert!(matches!(
        ActionContext::from_map([
            ("ENACTR_URL", "http://api.enactr.io"),
            ("ENACTR_ACTION_TOKEN", ACTION_TOKEN),
        ]),
        Err(Error::Config(_))
    ));

    // Non-loopback plaintext http:// allowed with explicit opt-in.
    let insecure = ActionContext::from_map_with_options(
        [
            ("ENACTR_URL", "http://api.enactr.io/"),
            ("ENACTR_ACTION_TOKEN", ACTION_TOKEN),
        ],
        true,
    )
    .expect("allow_insecure_http=true");
    assert_eq!(insecure.server_url(), "http://api.enactr.io");

    // Loopback http:// hosts accepted by default.
    for url in [
        "http://127.0.0.1:8080",
        "http://localhost:8080",
        "http://[::1]:8080",
    ] {
        ActionContext::from_map([("ENACTR_URL", url), ("ENACTR_ACTION_TOKEN", ACTION_TOKEN)])
            .unwrap_or_else(|e| panic!("loopback {url:?} must be allowed, got {e:?}"));
    }
}

#[test]
fn debug_redacts_action_token() {
    let ctx = ActionContext::from_map(&full_env_map()).expect("build ActionContext");
    let cloned = ctx.clone();
    assert_eq!(cloned.run_id(), ctx.run_id());
    let dbg = format!("{ctx:?}");
    assert!(
        !dbg.contains(ACTION_TOKEN),
        "Debug must never leak action token"
    );
    assert!(dbg.contains("[REDACTED]"));
}

#[tokio::test]
async fn local_validation_on_metadata_and_upload_actions_fails_before_network() {
    // Non-routable TEST-NET-1 address guarantees all assertions fail strictly locally.
    let ctx = ActionContext::from_map([
        ("ENACTR_URL", "https://192.0.2.1:1"),
        ("ENACTR_ACTION_TOKEN", ACTION_TOKEN),
        ("ENACTR_RUN_ID", "run-local-1"),
        ("ENACTR_ACTION_ID", "act-local-1"),
    ])
    .expect("build ActionContext");

    // set_flow_metadata: invalid keys, oversized value (>32 KiB), NUL byte.
    let long_key = "k".repeat(256);
    for bad_key in ["", ".bad", "-bad", "has space", "a/b", long_key.as_str()] {
        assert!(matches!(
            ctx.set_flow_metadata(bad_key, "ok").await,
            Err(Error::InvalidArgument(_))
        ));
        assert!(matches!(
            ctx.get_flow_metadata("", bad_key, None).await,
            Err(Error::InvalidArgument(_))
        ));
    }
    let oversized = "x".repeat(32 * 1024 + 1);
    assert!(matches!(
        ctx.set_flow_metadata("release.digest", &oversized).await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        ctx.set_flow_metadata("release.digest", "bad\0value").await,
        Err(Error::InvalidArgument(_))
    ));

    // Run metadata empty key rejected locally.
    assert!(matches!(
        ctx.set_run_metadata("", "v").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        ctx.get_run_metadata("   ").await,
        Err(Error::InvalidArgument(_))
    ));

    // upload_actions_yaml rejects empty YAML locally.
    assert!(matches!(
        ctx.upload_actions_yaml("").await,
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        ctx.upload_actions_yaml("   \n  ").await,
        Err(Error::InvalidArgument(_))
    ));

    // upload_actions runs offline structural validation before any network call.
    #[cfg(feature = "flow")]
    {
        use enactr_sdk::flow::{Action, CommandAction};

        assert!(matches!(
            ctx.upload_actions(&[]).await,
            Err(Error::FlowValidation(_))
        ));

        let cycle: Vec<Action> = vec![
            CommandAction::new("A", "echo a")
                .key("a")
                .depends_on(["b"])
                .into(),
            CommandAction::new("B", "echo b")
                .key("b")
                .depends_on(["a"])
                .into(),
        ];
        assert!(matches!(
            ctx.upload_actions(&cycle).await,
            Err(Error::FlowValidation(_))
        ));
    }
}
