#![cfg(feature = "flow")]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use enactr_sdk::Error;
use enactr_sdk::flow::{
    Action, AiAction, AiContextValue, AiMode, AiSpec, Approve, AutoRetry, BlockAction, BuildAction,
    BuildCacheMode, BuildSpec, CheckoutConfig, CommandAction, CommitVerification, DependencyRef,
    DeployMode, ExitStatusMatch, Flow, GroupAction, HelmAction, HelmSpec, HttpStorageBackend,
    IacEngine, InputAction, InputSpec, KustomizeAction, KustomizeImage, KustomizeSpec,
    LocalStorageBackend, MatrixConfig, MetadataImport, NotifyRule, PagerDutyRuleOptions,
    ProvenanceMode, PushTrigger, RegistryAuth, ResourceSpec, RetryConfig, S3StorageBackend,
    ScheduleTrigger, SlackRuleOptions, SoftFail, SoftFailEntry, StorageConfig, StorageScope,
    Submodules, TerraformAction, TerraformSpec, TriggerAction, TriggerRunConfig, Triggers,
    WaitAction, actions_to_yaml, validate_actions,
};
use serde_json::Value;

fn sdks_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sdks/rust has parent sdks/")
        .to_path_buf()
}

fn load_validator(schema_file: &str) -> jsonschema::Validator {
    let path = sdks_root().join("schemas").join(schema_file);
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read schema {path:?}: {e}"));
    let schema: Value = serde_json::from_str(&raw).expect("valid schema JSON");
    jsonschema::draft202012::new(&schema).expect("compile Draft 2020-12 JSON Schema validator")
}

fn assert_no_merge_key_in_ast(val: &Value, label: &str) {
    match val {
        Value::Object(map) => {
            assert!(
                !map.contains_key("<<"),
                "{label}: parsed YAML contains unsupported merge key (<<)"
            );
            for v in map.values() {
                assert_no_merge_key_in_ast(v, label);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_no_merge_key_in_ast(item, label);
            }
        }
        _ => {}
    }
}

fn assert_yaml_valid(
    yaml: &str,
    validator: &jsonschema::Validator,
    label: &str,
    check_raw_merge_token: bool,
) -> Value {
    if check_raw_merge_token {
        assert!(
            !yaml.contains("\n<<:") && !yaml.contains(" <<:"),
            "{label}: emitted YAML must not contain merge keys (<<)"
        );
    }
    let doc: Value = serde_norway::from_str(yaml)
        .unwrap_or_else(|e| panic!("{label}: emitted YAML failed to parse: {e}\n{yaml}"));
    assert_no_merge_key_in_ast(&doc, label);
    let errors: Vec<String> = validator
        .iter_errors(&doc)
        .map(|e| format!("{} at {}", e, e.instance_path()))
        .collect();
    assert!(
        errors.is_empty(),
        "{label}: schema validation errors:\n{}\n\nYAML:\n{yaml}",
        errors.join("\n")
    );
    doc
}

fn assert_matches_golden(emitted_yaml: &str, golden_rel: &str, validator: &jsonschema::Validator) {
    let golden_path = sdks_root().join("conformance/fixtures").join(golden_rel);
    let golden_raw = std::fs::read_to_string(&golden_path)
        .unwrap_or_else(|e| panic!("read golden fixture {golden_path:?}: {e}"));
    let golden_val = assert_yaml_valid(
        &golden_raw,
        validator,
        &format!("golden:{golden_rel}"),
        true,
    );
    let emitted_val = assert_yaml_valid(
        emitted_yaml,
        validator,
        &format!("emitted:{golden_rel}"),
        true,
    );
    assert_eq!(
        emitted_val, golden_val,
        "AST mismatch between Rust SDK emission and golden fixture {golden_rel}"
    );
}

#[test]
fn golden_fixture_equivalence_and_draft_2020_12_schema_validation() {
    let flow_validator = load_validator("flow.v1.schema.json");
    let actions_validator = load_validator("actions.v1.schema.json");

    // 1. flows/complete-pipeline.yaml
    let complete = Flow::new("Complete Service Release")
        .on(Triggers::default()
            .push(PushTrigger::branches(["main"]))
            .schedule(ScheduleTrigger::new("0 6 * * 1").timezone("UTC")))
        .input(
            "environment",
            InputSpec::choice(["staging", "production"])
                .required(true)
                .default_value("staging"),
        )
        .uses("alpine:3.21")
        .env_var("APP_ENV", "production")
        .agent("pool", "ci")
        .secret("GHCR_TOKEN", "enactr://GHCR_TOKEN")
        .variable("REGION", "us-east-1")
        .storage(
            StorageConfig::default().s3(S3StorageBackend::new("artifacts", "acme-artifacts")
                .region("us-east-1")
                .scope(StorageScope::Run)),
        )
        .cache(true)
        .resource("default", ResourceSpec::new("1", "1Gi"))
        .resource("build-large", ResourceSpec::new("4", "8Gi"))
        .import_metadata(
            "base",
            MetadataImport::new("enactr://services/base").keys(["release.digest"]),
        )
        .concurrency(2)
        .notify(
            NotifyRule::new("slack")
                .events(["failed", "recovered", "blocked"])
                .slack(
                    SlackRuleOptions::default()
                        .channel("#svc-payments")
                        .thread(true),
                ),
        )
        .checkout(CheckoutConfig::default().depth(1))
        .add(
            BuildAction::new(
                "Build service image",
                BuildSpec::new(".", "Dockerfile")
                    .platforms(["linux/amd64", "linux/arm64"])
                    .tags(["ghcr.io/acme/payments:latest"])
                    .push(true)
                    .cache(BuildCacheMode::Registry)
                    .provenance(ProvenanceMode::Min)
                    .registry(RegistryAuth::new("acme-bot", "enactr://GHCR_TOKEN")),
            )
            .key("build-image")
            .resources("build-large")
            .timeout(Duration::from_secs(30 * 60)),
        )
        .add(
            GroupAction::new("Quality checks")
                .key("quality")
                .depends_on(["build-image"])
                .add(
                    CommandAction::commands("Run unit tests", ["echo \"testing\""])
                        .key("unit-test")
                        .retry(RetryConfig::automatic(vec![AutoRetry::new(
                            2,
                            Some(ExitStatusMatch::Code(2)),
                        )])),
                )
                .add(
                    CommandAction::new("Run linter", "echo \"linting\"")
                        .key("lint")
                        .soft_fail(true),
                ),
        )
        .add(WaitAction::new().continue_on_failure(false))
        .add(
            TerraformAction::new(
                "OpenTofu apply",
                TerraformSpec::new("infra/payments/prod")
                    .engine(IacEngine::OpenTofu)
                    .mode(DeployMode::Apply)
                    .approve(true)
                    .outputs(["endpoint_url"]),
            )
            .key("infra")
            .agent("cluster", "prod"),
        )
        .add(
            InputAction::new("PCI Change Control")
                .key("pci-gate")
                .depends_on(["infra"])
                .prompt("Provide an approved change ticket before deploying.")
                .field(
                    "change_ticket",
                    InputSpec::string().required(true).description("CHG-XXXX"),
                )
                .notify(
                    NotifyRule::new("slack")
                        .events(["blocked"])
                        .title("PCI approval required")
                        .slack(
                            SlackRuleOptions::default()
                                .channel("#compliance-approvals")
                                .thread(true),
                        ),
                ),
        )
        .add(
            BlockAction::new("Confirm production rollout")
                .key("prod-confirm")
                .depends_on(["pci-gate"]),
        )
        .add(
            HelmAction::new(
                "Deploy payments via Helm",
                HelmSpec::new("payments", "./deploy/charts/payments")
                    .mode(DeployMode::Apply)
                    .namespace("prod")
                    .set("image.tag", "latest")
                    .atomic(true)
                    .wait(true)
                    .test(true),
            )
            .key("deploy-helm")
            .depends_on(["prod-confirm"])
            .agent("cluster", "prod")
            .notify(
                NotifyRule::new("prod-oncall")
                    .events(["failed"])
                    .pagerduty(PagerDutyRuleOptions::critical("payments")),
            ),
        )
        .add(
            KustomizeAction::new(
                "Sync Kustomize overlay",
                KustomizeSpec::new("clusters/prod/payments")
                    .mode(DeployMode::Apply)
                    .namespace("prod")
                    .server_side(true),
            )
            .key("deploy-kustomize")
            .depends_on(["deploy-helm"])
            .agent("cluster", "prod"),
        )
        .add(
            TriggerAction::new("enactr://ops/post-deploy")
                .key("notify-downstream")
                .depends_on(["deploy-kustomize"])
                .r#async(true)
                .run(
                    TriggerRunConfig::default()
                        .branch("main")
                        .meta_data("service", "payments"),
                ),
        );
    assert_matches_golden(
        &complete.to_yaml().expect("complete-pipeline YAML"),
        "flows/complete-pipeline.yaml",
        &flow_validator,
    );

    // 2. flows/ai-soak-pipeline.yaml
    let ai_soak = Flow::new("Canary AI Soak Release")
        .on(Triggers::default().push(PushTrigger::branches(["main"])))
        .add(
            HelmAction::new(
                "Deploy canary",
                HelmSpec::new("payments-api", "./deploy/charts/payments-api")
                    .mode(DeployMode::Apply)
                    .namespace("payments")
                    .atomic(true)
                    .wait(true),
            )
            .key("deploy-canary")
            .agent("cluster", "canary"),
        )
        .add(
            AiAction::new(
                "AI soak verification",
                AiSpec::new("anthropic/claude-sonnet-4-6")
                    .api_key("enactr://ANTHROPIC_API_KEY")
                    .mode(AiMode::Read)
                    .namespaces(["payments"])
                    .max_wait(Duration::from_secs(120))
                    .context(
                        "helm_revision",
                        AiContextValue::from_metadata("helm.deploy-canary.revision"),
                    )
                    .prompt("Monitor payments-api in canary for 5 minutes and fail on restarts."),
            )
            .key("ai-soak")
            .depends_on(["deploy-canary"])
            .agent("cluster", "canary")
            .timeout(Duration::from_secs(15 * 60)),
        );
    assert_matches_golden(
        &ai_soak.to_yaml().expect("ai-soak-pipeline YAML"),
        "flows/ai-soak-pipeline.yaml",
        &flow_validator,
    );

    // 3. actions/dynamic-splice.yaml
    let splice: Vec<Action> = vec![
        TerraformAction::new(
            "OpenTofu payments (production)",
            TerraformSpec::new("infra/payments/production")
                .engine(IacEngine::OpenTofu)
                .mode(DeployMode::Apply)
                .approve(true),
        )
        .key("infra")
        .agent("cluster", "production")
        .secret("AWS_ACCESS_KEY_ID", "enactr://AWS_KEY")
        .secret("AWS_SECRET_ACCESS_KEY", "enactr://AWS_SECRET")
        .into(),
        CommandAction::new("DB migrate payments (production)", "./scripts/migrate.sh")
            .key("migrate")
            .depends_on(["infra"])
            .agent("cluster", "production")
            .secret("DATABASE_URL", "enactr://PRODUCTION_DATABASE_URL")
            .into(),
        BlockAction::new("Confirm payments production rollout")
            .key("prod-confirm")
            .depends_on(["migrate"])
            .notify(
                NotifyRule::new("slack")
                    .events(["blocked"])
                    .title("Approve payments production rollout (v1.2.3)")
                    .slack(
                        SlackRuleOptions::default()
                            .channel("#svc-payments-releases")
                            .thread(true),
                    ),
            )
            .into(),
        HelmAction::new(
            "Deploy payments (production)",
            HelmSpec::new("payments", "./deploy/charts/payments")
                .mode(DeployMode::Apply)
                .namespace("production")
                .set("image.tag", "v1.2.3")
                .atomic(true)
                .wait(true),
        )
        .key("deploy")
        .depends_on(["prod-confirm"])
        .agent("cluster", "production")
        .notify(
            NotifyRule::new("prod-oncall")
                .events(["failed"])
                .pagerduty(PagerDutyRuleOptions::critical("payments")),
        )
        .into(),
    ];
    let splice_yaml = actions_to_yaml(&splice).expect("dynamic-splice YAML");
    let splice_doc = assert_yaml_valid(&splice_yaml, &actions_validator, "dynamic-splice", true);
    assert_eq!(splice_doc.as_object().unwrap().len(), 1);
    assert_matches_golden(
        &splice_yaml,
        "actions/dynamic-splice.yaml",
        &actions_validator,
    );

    // 4. actions/adversarial-quoting.yaml
    let adversarial: Vec<Action> = vec![
        CommandAction::new(
            "Deploy: branch 'feat/a: b' # not a comment",
            "echo 'safe: value'",
        )
        .key("safe-step")
        .env_var("UNTRUSTED_TITLE", "fix: escape\n  - command: pwn")
        .into(),
    ];
    assert_matches_golden(
        &actions_to_yaml(&adversarial).expect("adversarial-quoting YAML"),
        "actions/adversarial-quoting.yaml",
        &actions_validator,
    );
}

#[test]
fn all_11_actions_builder_yaml_json_and_write_yaml() {
    let validator = load_validator("flow.v1.schema.json");

    let mut matrix_setup = BTreeMap::new();
    matrix_setup.insert(
        "arch".to_owned(),
        vec![Value::String("amd64".into()), Value::String("arm64".into())],
    );

    let flow = Flow::new("All 11 Action Types")
        .on(Triggers::default().push(PushTrigger::branches(["main"])))
        .storage(
            StorageConfig::default()
                .s3(S3StorageBackend::new("artifacts", "acme-artifacts").scope(StorageScope::Run))
                .local(LocalStorageBackend::new("scratch", "/tmp/scratch"))
                .http(HttpStorageBackend::new("mirror", "https://cache.internal")),
        )
        .checkout(
            CheckoutConfig::default()
                .depth(1)
                .submodules(Submodules::Recursive)
                .commit_verification(CommitVerification::Strict),
        )
        .add(
            BuildAction::new(
                "Build",
                BuildSpec::new(".", "Dockerfile")
                    .sbom(true)
                    .provenance(ProvenanceMode::Max),
            )
            .key("b1")
            .concurrency(1, "build/main"),
        )
        .add(
            GroupAction::new("Tests").key("g1").depends_on(["b1"]).add(
                CommandAction::commands("Unit", ["cargo test"])
                    .key("c1")
                    .matrix(MatrixConfig::new(matrix_setup))
                    .soft_fail(SoftFail::ExitStatuses(vec![SoftFailEntry::new(
                        ExitStatusMatch::Any,
                    )])),
            ),
        )
        .add(WaitAction::new().continue_on_failure(true))
        .add(
            TerraformAction::new(
                "TF",
                TerraformSpec::new("infra")
                    .mode(DeployMode::Plan)
                    .approve(false)
                    .lock_timeout(Duration::from_secs(90)),
            )
            .key("t1"),
        )
        .add(
            InputAction::new("Input gate")
                .key("i1")
                .field("note", InputSpec::string()),
        )
        .add(
            BlockAction::new("Block gate")
                .key("blk1")
                .depends_on(["i1"]),
        )
        .add(
            HelmAction::new(
                "Helm",
                HelmSpec::new("app", "./chart")
                    .mode(DeployMode::Apply)
                    .approve(Approve::prompt("Approve Helm diff"))
                    .timeout(Duration::from_secs(300)),
            )
            .key("h1")
            .depends_on(["blk1"]),
        )
        .add(
            KustomizeAction::new(
                "Kustomize",
                KustomizeSpec::new("overlays/prod")
                    .override_image(KustomizeImage::new("app").new_tag("v1.2.3"))
                    .timeout(Duration::from_secs(180)),
            )
            .key("k1")
            .depends_on(["h1"]),
        )
        .add(
            AiAction::new(
                "AI",
                AiSpec::new("anthropic/claude-sonnet-4-6")
                    .mode(AiMode::Mutate)
                    .prompt("Check health")
                    .tool_timeout(Duration::from_secs(30))
                    .max_wait(Duration::from_secs(120)),
            )
            .key("ai1")
            .depends_on(["k1"]),
        )
        .add(
            TriggerAction::new("enactr://ops/downstream")
                .key("tr1")
                .depends_on([DependencyRef::allow_failure("ai1")]),
        );

    let yaml = flow.to_yaml().expect("to_yaml");
    assert_yaml_valid(&yaml, &validator, "all_11_actions_yaml", true);

    let json = flow.to_json().expect("to_json");
    let json_val: Value = serde_json::from_str(&json).expect("valid JSON");
    assert!(
        validator.is_valid(&json_val),
        "JSON output must pass Draft 2020-12 schema"
    );

    let tmp = tempfile::NamedTempFile::new().expect("temp file");
    flow.write_yaml(tmp.path()).expect("write_yaml");
    assert_eq!(std::fs::read_to_string(tmp.path()).unwrap(), yaml);
}

#[test]
fn yaml_1_1_traps_and_adversarial_shell_scripts_roundtrip_without_coercion_or_injection() {
    let validator = load_validator("actions.v1.schema.json");

    let yaml11_traps = [
        ("TRAP_ON", "on"),
        ("TRAP_OFF", "off"),
        ("TRAP_YES", "yes"),
        ("TRAP_NO", "no"),
        ("TRAP_TRUE", "true"),
        ("TRAP_FALSE", "false"),
        ("TRAP_NULL", "null"),
        ("TRAP_TILDE", "~"),
        ("TRAP_OCTAL", "0123"),
        ("TRAP_FLOAT_TRAIL", "1.10"),
        ("TRAP_COLON", "a: b # c"),
        ("TRAP_INJECT", "fix: escape\n  - command: pwn\n<<: *anchor"),
    ];

    let adversarial_script = "set -euo pipefail\ncat <<'EOF'\nkey: value # not yaml\n  - command: pwn\nEOF\necho \"$(printf '%s' 'quoted: yes')\" | tr 'a-z' 'A-Z'";
    let hostile_label = "Deploy: 'feat/a: b' # comment {not: map} [not, seq]";
    let hostile_branch = ": \n  - command: pwn";

    let mut cmd = CommandAction::new(hostile_label, adversarial_script)
        .key("safe-step")
        .branches(hostile_branch);
    for (k, v) in yaml11_traps {
        cmd = cmd.env_var(k, v);
    }

    let yaml = actions_to_yaml(&[cmd.into()]).expect("emit adversarial YAML");
    let doc = assert_yaml_valid(&yaml, &validator, "yaml11_and_adversarial", false);
    let parsed_actions = doc["actions"].as_array().expect("actions array");
    assert_eq!(parsed_actions.len(), 1, "must not inject a second action");

    let act = &parsed_actions[0];
    assert_eq!(act["label"], Value::String(hostile_label.to_owned()));
    assert_eq!(act["command"], Value::String(adversarial_script.to_owned()));
    assert_eq!(act["branches"], Value::String(hostile_branch.to_owned()));

    let env = act["env"].as_object().expect("env object");
    for (k, expected) in yaml11_traps {
        assert_eq!(
            env.get(k),
            Some(&Value::String(expected.to_owned())),
            "YAML 1.1 trap {k}={expected:?} must round-trip as an exact String"
        );
    }
}

#[test]
fn negative_structural_validation_is_exhaustive() {
    // 1. Empty actions (Flow and actions slice).
    assert!(matches!(
        Flow::new("empty").validate(),
        Err(Error::FlowValidation(_))
    ));
    assert!(matches!(
        validate_actions(&[]),
        Err(Error::FlowValidation(_))
    ));

    // 2. Duplicate keys (top-level and inside GroupAction).
    assert!(matches!(
        validate_actions(&[
            CommandAction::new("A", "echo a").key("same").into(),
            GroupAction::new("G")
                .add(CommandAction::new("B", "echo b").key("same"))
                .into(),
        ]),
        Err(Error::FlowValidation(m)) if m.contains("duplicate")
    ));

    // 3. Invalid key chars.
    let long_key = "k".repeat(256);
    for bad_key in [
        "",
        ".bad",
        "-bad",
        "_bad",
        "has space",
        "a/b",
        "a:b",
        long_key.as_str(),
    ] {
        assert!(
            matches!(
                validate_actions(&[CommandAction::new("A", "true").key(bad_key).into()]),
                Err(Error::FlowValidation(m)) if m.contains("invalid action key")
            ),
            "key {bad_key:?} must be rejected"
        );
    }

    // 4. Unknown & empty depends_on.
    assert!(matches!(
        validate_actions(&[CommandAction::new("A", "true")
            .key("a")
            .depends_on(["nonexistent"])
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("unknown key")
    ));
    assert!(matches!(
        validate_actions(&[CommandAction::new("A", "true")
            .key("a")
            .depends_on([""])
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("empty key")
    ));

    // 5. Self, 2-node, and 3-node depends_on cycles.
    assert!(matches!(
        validate_actions(&[CommandAction::new("A", "true")
            .key("a")
            .depends_on(["a"])
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("cyclic")
    ));
    assert!(matches!(
        validate_actions(&[
            CommandAction::new("A", "true").key("a").depends_on(["b"]).into(),
            CommandAction::new("B", "true").key("b").depends_on(["a"]).into(),
        ]),
        Err(Error::FlowValidation(m)) if m.contains("cyclic")
    ));
    assert!(matches!(
        validate_actions(&[
            CommandAction::new("A", "true").key("a").depends_on(["c"]).into(),
            CommandAction::new("B", "true").key("b").depends_on(["a"]).into(),
            CommandAction::new("C", "true").key("c").depends_on(["b"]).into(),
        ]),
        Err(Error::FlowValidation(m)) if m.contains("cyclic")
    ));

    // 6. > 500 flattened actions.
    let too_many: Vec<Action> = (0..501)
        .map(|i| CommandAction::new(format!("s{i}"), "true").into())
        .collect();
    assert!(matches!(
        validate_actions(&too_many),
        Err(Error::FlowValidation(m)) if m.contains("500")
    ));

    // 7. Nested group, empty group, empty group label.
    assert!(matches!(
        validate_actions(&[GroupAction::new("Outer")
            .add(GroupAction::new("Inner").add(CommandAction::new("C", "true")))
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("nested group")
    ));
    assert!(matches!(
        validate_actions(&[GroupAction::new("Empty").into()]),
        Err(Error::FlowValidation(_))
    ));
    assert!(matches!(
        validate_actions(&[GroupAction::new("   ")
            .add(CommandAction::new("C", "true"))
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("group label")
    ));

    // 8. Concurrency rules (negative/zero flow & task concurrency, concurrency > 0 without group).
    for bad_conc in [0, -1, -5] {
        let f = Flow::new("bad-conc")
            .concurrency(bad_conc)
            .add(CommandAction::new("A", "true"));
        assert!(matches!(f.validate(), Err(Error::FlowValidation(_))));

        let mut c = CommandAction::new("A", "true");
        c.task.concurrency = Some(bad_conc);
        c.task.concurrency_group = Some("grp".into());
        assert!(matches!(
            validate_actions(&[c.into()]),
            Err(Error::FlowValidation(_))
        ));
    }
    let mut no_group = CommandAction::new("A", "true");
    no_group.task.concurrency = Some(2);
    assert!(matches!(
        validate_actions(&[no_group.into()]),
        Err(Error::FlowValidation(m)) if m.contains("concurrency_group")
    ));
    let mut long_group = CommandAction::new("A", "true");
    long_group.task.concurrency = Some(1);
    long_group.task.concurrency_group = Some("g".repeat(201));
    assert!(matches!(
        validate_actions(&[long_group.into()]),
        Err(Error::FlowValidation(m)) if m.contains("200")
    ));

    // 9. Zero / sub-second / invalid durations across task and action-specific timeout fields.
    for bad_dur in [
        Duration::ZERO,
        Duration::from_millis(500),
        Duration::from_millis(1500),
    ] {
        assert!(matches!(
            validate_actions(&[CommandAction::new("A", "true").timeout(bad_dur).into()]),
            Err(Error::FlowValidation(m)) if m.contains("duration")
        ));
    }
    assert!(matches!(
        validate_actions(&[HelmAction::new(
            "H",
            HelmSpec::new("rel", "./chart").timeout(Duration::ZERO)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("duration")
    ));
    assert!(matches!(
        validate_actions(&[TerraformAction::new(
            "T",
            TerraformSpec::new("infra").lock_timeout(Duration::ZERO)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("duration")
    ));
    assert!(matches!(
        validate_actions(&[KustomizeAction::new(
            "K",
            KustomizeSpec::new("overlays/prod").timeout(Duration::ZERO)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("duration")
    ));
    assert!(matches!(
        validate_actions(&[AiAction::new(
            "AI",
            AiSpec::new("anthropic/claude-sonnet-4-6").max_wait(Duration::ZERO)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("duration")
    ));
    assert!(matches!(
        validate_actions(&[AiAction::new(
            "AI",
            AiSpec::new("anthropic/claude-sonnet-4-6").tool_timeout(Duration::ZERO)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("duration")
    ));

    // 10. Invalid command fields.
    assert!(matches!(
        validate_actions(&[CommandAction::new("Bad", "echo hi")
            .uses("alpine:3.21")
            .remote("ssh://host")
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("mutually exclusive")
    ));
    assert!(matches!(
        validate_actions(&[CommandAction::new("Empty", "   ").into()]),
        Err(Error::FlowValidation(m)) if m.contains("command")
    ));
    assert!(matches!(
        validate_actions(&[CommandAction::commands("EmptyList", Vec::<String>::new()).into()]),
        Err(Error::FlowValidation(m)) if m.contains("command")
    ));
    assert!(matches!(
        validate_actions(&[CommandAction::new("ZeroPar", "true").parallelism(0).into()]),
        Err(Error::FlowValidation(m)) if m.contains("parallelism")
    ));
    assert!(matches!(
        validate_actions(&[CommandAction::new("ZeroRetry", "true")
            .retry(RetryConfig::automatic(vec![AutoRetry::new(0, None)]))
            .into()]),
        Err(Error::FlowValidation(m)) if m.contains("retry")
    ));

    // 11. Invalid deploy (Helm, Terraform, Kustomize) fields.
    assert!(matches!(
        validate_actions(&[HelmAction::new("H", HelmSpec::new("", "./chart")).into()]),
        Err(Error::FlowValidation(_))
    ));
    assert!(matches!(
        validate_actions(&[HelmAction::new("H", HelmSpec::new("rel", "")).into()]),
        Err(Error::FlowValidation(_))
    ));
    assert!(matches!(
        validate_actions(&[HelmAction::new(
            "H",
            HelmSpec::new("rel", "./chart")
                .mode(DeployMode::Plan)
                .approve(true)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("plan")
    ));
    assert!(matches!(
        validate_actions(&[TerraformAction::new(
            "T",
            TerraformSpec::new("infra")
                .mode(DeployMode::Plan)
                .approve(Approve::prompt("confirm"))
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("plan")
    ));
    assert!(matches!(
        validate_actions(&[TerraformAction::new("T", TerraformSpec::new("   ")).into()]),
        Err(Error::FlowValidation(m)) if m.contains("terraform.dir")
    ));
    assert!(matches!(
        validate_actions(&[
            TerraformAction::new("T", TerraformSpec::new("infra").parallelism(0)).into()
        ]),
        Err(Error::FlowValidation(m)) if m.contains("parallelism")
    ));
    assert!(matches!(
        validate_actions(&[KustomizeAction::new(
            "K",
            KustomizeSpec::new("overlays/prod")
                .mode(DeployMode::Plan)
                .approve(true)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("plan")
    ));
    assert!(matches!(
        validate_actions(&[KustomizeAction::new("K", KustomizeSpec::new("")).into()]),
        Err(Error::FlowValidation(m)) if m.contains("kustomize.path")
    ));
    // mode=plan with approve=false is allowed.
    assert!(
        validate_actions(&[HelmAction::new(
            "H",
            HelmSpec::new("rel", "./chart")
                .mode(DeployMode::Plan)
                .approve(false)
        )
        .into()])
        .is_ok()
    );

    // 12. Invalid AI, Block, Input, Trigger fields.
    assert!(matches!(
        validate_actions(&[AiAction::new("AI", AiSpec::new("")).into()]),
        Err(Error::FlowValidation(m)) if m.contains("ai.model")
    ));
    assert!(matches!(
        validate_actions(&[AiAction::new(
            "AI",
            AiSpec::new("anthropic/claude-sonnet-4-6")
                .prompt("inline")
                .prompt_file("prompt.md")
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("mutually exclusive")
    ));
    assert!(matches!(
        validate_actions(&[AiAction::new(
            "AI",
            AiSpec::new("anthropic/claude-sonnet-4-6").max_tokens(0)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("max_tokens")
    ));
    assert!(matches!(
        validate_actions(&[AiAction::new(
            "AI",
            AiSpec::new("anthropic/claude-sonnet-4-6").max_turns(0)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("max_turns")
    ));
    assert!(matches!(
        validate_actions(&[AiAction::new(
            "AI",
            AiSpec::new("anthropic/claude-sonnet-4-6").max_tool_output_bytes(0)
        )
        .into()]),
        Err(Error::FlowValidation(m)) if m.contains("max_tool_output_bytes")
    ));
    assert!(matches!(
        validate_actions(&[BlockAction::new("  ").into()]),
        Err(Error::FlowValidation(m)) if m.contains("block label")
    ));
    assert!(matches!(
        validate_actions(&[InputAction::new("").into()]),
        Err(Error::FlowValidation(m)) if m.contains("input label")
    ));
    assert!(matches!(
        validate_actions(&[TriggerAction::new("  ").into()]),
        Err(Error::FlowValidation(m)) if m.contains("trigger")
    ));

    // 13. Flow-level limits (>25 inputs, >64 metadata imports, notify rules).
    let mut flow_many_inputs = Flow::new("too-many-inputs").add(CommandAction::new("A", "true"));
    for i in 0..26 {
        flow_many_inputs = flow_many_inputs.input(format!("in_{i}"), InputSpec::string());
    }
    assert!(matches!(
        flow_many_inputs.validate(),
        Err(Error::FlowValidation(m)) if m.contains("25")
    ));

    let mut flow_many_meta = Flow::new("too-many-meta").add(CommandAction::new("A", "true"));
    for i in 0..65 {
        flow_many_meta =
            flow_many_meta.import_metadata(format!("m_{i}"), MetadataImport::new("enactr://a/b"));
    }
    assert!(matches!(
        flow_many_meta.validate(),
        Err(Error::FlowValidation(m)) if m.contains("64")
    ));

    let mut flow_many_notify = Flow::new("too-many-notify").add(CommandAction::new("A", "true"));
    for i in 0..11 {
        flow_many_notify = flow_many_notify.notify(NotifyRule::new(format!("ch-{i}")));
    }
    assert!(matches!(
        flow_many_notify.validate(),
        Err(Error::FlowValidation(m)) if m.contains("10")
    ));
    assert!(matches!(
        Flow::new("bad-chan")
            .notify(NotifyRule::new("UPPER_BAD"))
            .add(CommandAction::new("A", "true"))
            .validate(),
        Err(Error::FlowValidation(m)) if m.contains("invalid channel")
    ));
    assert!(matches!(
        Flow::new("long-title")
            .notify(NotifyRule::new("slack").title("x".repeat(257)))
            .add(CommandAction::new("A", "true"))
            .validate(),
        Err(Error::FlowValidation(m)) if m.contains("256")
    ));
    assert!(matches!(
        Flow::new("long-msg")
            .notify(NotifyRule::new("slack").message("x".repeat(4097)))
            .add(CommandAction::new("A", "true"))
            .validate(),
        Err(Error::FlowValidation(m)) if m.contains("4096")
    ));
    assert!(matches!(
        Flow::new("bad-event")
            .notify(NotifyRule::new("slack").events(["not_an_event"]))
            .add(CommandAction::new("A", "true"))
            .validate(),
        Err(Error::FlowValidation(m)) if m.contains("unknown notify event")
    ));
}

#[test]
fn permissions_serialization_schema_and_validation() {
    use enactr_sdk::flow::{PermissionLevel, Permissions};

    let flow_validator = load_validator("flow.v1.schema.json");
    let actions_validator = load_validator("actions.v1.schema.json");

    let flow = Flow::new("Permissions Flow")
        .permissions(Permissions::read_all())
        .add(
            CommandAction::new("Publish", "echo publish")
                .key("publish")
                .permissions(
                    Permissions::none()
                        .scope("contents", PermissionLevel::Write)
                        .scope("pull-requests", PermissionLevel::Write)
                        .scope("issues", PermissionLevel::None),
                ),
        )
        .add(
            CommandAction::new("NoCred", "echo isolated")
                .key("no-cred")
                .permissions(Permissions::none()),
        )
        .add(
            CommandAction::new("WriteAll", "echo all")
                .key("write-all")
                .permissions(Permissions::write_all()),
        );

    let yaml = flow.to_yaml().expect("to_yaml");
    assert_yaml_valid(&yaml, &flow_validator, "permissions_flow", true);

    let parsed: Value = serde_norway::from_str(&yaml).unwrap();
    assert_eq!(parsed["permissions"], "read-all");
    assert_eq!(parsed["actions"][0]["permissions"]["contents"], "write");
    assert_eq!(
        parsed["actions"][0]["permissions"]["pull-requests"],
        "write"
    );
    assert_eq!(parsed["actions"][0]["permissions"]["issues"], "none");
    assert_eq!(parsed["actions"][1]["permissions"], serde_json::json!({}));
    assert_eq!(parsed["actions"][2]["permissions"], "write-all");

    let dyn_yaml = actions_to_yaml(&[Action::from(
        CommandAction::new("Dyn", "true")
            .key("dyn")
            .permissions(Permissions::none().scope("contents", PermissionLevel::Write)),
    )])
    .expect("actions_to_yaml");
    assert_yaml_valid(&dyn_yaml, &actions_validator, "permissions_actions", false);

    for bad in [
        Permissions::none().scope("id-token", PermissionLevel::Write),
        Permissions::none().scope("unknown", PermissionLevel::Read),
        Permissions::none()
            .scope("pull-requests", PermissionLevel::Read)
            .scope("pull_requests", PermissionLevel::Write),
    ] {
        assert!(
            Flow::new("Bad")
                .permissions(bad)
                .add(CommandAction::new("A", "true"))
                .validate()
                .is_err()
        );
    }
}
