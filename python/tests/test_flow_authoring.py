"""Exhaustive zero-mock Flow authoring, golden fixture equivalence, schema, and negative validation tests."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

import jsonschema
import pytest
import yaml

from enactr import FlowValidationError
from enactr.flow import (
    Action,
    AiAction,
    AiSpec,
    ApproveConfig,
    AutoRetry,
    BlockAction,
    BuildAction,
    BuildKitConfig,
    BuildKitTls,
    BuildSpec,
    CheckoutConfig,
    CommandAction,
    DependencyRef,
    Flow,
    FromMetadata,
    GroupAction,
    HelmAction,
    HelmRepoAuth,
    HelmSpec,
    HttpBackend,
    InputAction,
    InputSpec,
    KubernetesAuth,
    KustomizeAction,
    KustomizeImage,
    KustomizeSpec,
    LocalBackend,
    MatrixAdjustment,
    MatrixConfig,
    MetadataImport,
    NotifyRule,
    PagerDutyRuleOptions,
    PullRequestTrigger,
    PushTrigger,
    RegistryAuth,
    ResourceSpec,
    RetryConfig,
    S3Backend,
    ScheduleTrigger,
    SlackRuleOptions,
    SoftFailEntry,
    StorageAuth,
    StorageConfig,
    StorageRef,
    TerraformAction,
    TerraformSpec,
    TriggerAction,
    TriggerRunConfig,
    Triggers,
    WaitAction,
    actions_to_yaml,
    validate_actions,
)

SDKS_ROOT = Path(__file__).resolve().parents[2]
FIXTURES_ROOT = SDKS_ROOT / "conformance" / "fixtures"
FLOW_SCHEMA = json.loads((SDKS_ROOT / "schemas" / "flow.v1.schema.json").read_text(encoding="utf-8"))
ACTIONS_SCHEMA = json.loads((SDKS_ROOT / "schemas" / "actions.v1.schema.json").read_text(encoding="utf-8"))
FLOW_VALIDATOR = jsonschema.Draft202012Validator(FLOW_SCHEMA)
ACTIONS_VALIDATOR = jsonschema.Draft202012Validator(ACTIONS_SCHEMA)


class _Yaml12SafeLoader(yaml.SafeLoader):
    """YAML 1.2-compatible SafeLoader (only true/false are booleans; 'on'/'off'/'yes'/'no' stay strings)."""

    yaml_implicit_resolvers = {
        ch: [(tag, regexp) for tag, regexp in resolvers if tag != "tag:yaml.org,2002:bool"]
        for ch, resolvers in yaml.SafeLoader.yaml_implicit_resolvers.items()
    }


_Yaml12SafeLoader.add_implicit_resolver(
    "tag:yaml.org,2002:bool",
    re.compile(r"^(?:true|True|TRUE|false|False|FALSE)$"),
    list("tTfF"),
)


def _load_yaml12(text: str) -> dict[str, Any]:
    return yaml.load(text, Loader=_Yaml12SafeLoader)


def _assert_no_merge_keys(obj: Any) -> None:
    if isinstance(obj, dict):
        assert "<<" not in obj, "YAML merge key '<<' must never be emitted"
        for v in obj.values():
            _assert_no_merge_keys(v)
    elif isinstance(obj, list):
        for item in obj:
            _assert_no_merge_keys(item)


def _assert_no_anchors_aliases_or_merge_keys(yaml_text: str, parsed: Any) -> None:
    for token in yaml.scan(yaml_text, Loader=_Yaml12SafeLoader):
        assert not isinstance(token, yaml.AnchorToken), "YAML anchor must never be emitted"
        assert not isinstance(token, yaml.AliasToken), "YAML alias must never be emitted"
    _assert_no_merge_keys(parsed)


def _assert_valid_flow_yaml(yaml_text: str) -> dict[str, Any]:
    parsed = _load_yaml12(yaml_text)
    _assert_no_anchors_aliases_or_merge_keys(yaml_text, parsed)
    FLOW_VALIDATOR.validate(parsed)
    return parsed


def _assert_valid_actions_yaml(yaml_text: str) -> dict[str, Any]:
    parsed = _load_yaml12(yaml_text)
    _assert_no_anchors_aliases_or_merge_keys(yaml_text, parsed)
    ACTIONS_VALIDATOR.validate(parsed)
    return parsed


# ---------------------------------------------------------------------------
# 1. All 4 Golden Fixtures: Strict AST Equality + Draft 2020-12 Schema + Zero Merge Keys
# ---------------------------------------------------------------------------


def _build_complete_pipeline_fixture() -> Flow:
    return Flow(
        name="Complete Service Release",
        on=Triggers(
            push=PushTrigger(branches=["main"]),
            schedule=[ScheduleTrigger(cron="0 6 * * 1", timezone="UTC")],
        ),
        inputs={
            "environment": InputSpec(
                type="choice", required=True, default="staging", options=["staging", "production"]
            )
        },
        uses="alpine:3.21",
        env={"APP_ENV": "production"},
        agents={"pool": "ci"},
        secrets={"GHCR_TOKEN": "enactr://GHCR_TOKEN"},
        variables={"REGION": "us-east-1"},
        storage=StorageConfig(
            s3=[S3Backend(name="artifacts", bucket="acme-artifacts", region="us-east-1", scope="run")]
        ),
        cache=True,
        resources={
            "default": ResourceSpec(cpu="1", memory="1Gi"),
            "build-large": ResourceSpec(cpu="4", memory="8Gi"),
        },
        metadata={"base": MetadataImport(flow="enactr://services/base", keys=["release.digest"])},
        concurrency=2,
        notify=[
            NotifyRule(
                channel="slack",
                on=["failed", "recovered", "blocked"],
                slack=SlackRuleOptions(channel="#svc-payments", thread=True),
            )
        ],
        checkout=CheckoutConfig(depth=1),
    ).add(
        BuildAction(
            key="build-image",
            label="Build service image",
            resources="build-large",
            timeout="30m",
            build=BuildSpec(
                context=".",
                dockerfile="Dockerfile",
                platforms=["linux/amd64", "linux/arm64"],
                tags=["ghcr.io/acme/payments:latest"],
                push=True,
                cache="registry",
                provenance="min",
                registry=RegistryAuth(username="acme-bot", password="enactr://GHCR_TOKEN"),
            ),
        ),
        GroupAction(
            key="quality",
            group="Quality checks",
            depends_on=["build-image"],
            actions=[
                CommandAction(
                    key="unit-test",
                    label="Run unit tests",
                    command=['echo "testing"'],
                    retry=RetryConfig(automatic=[AutoRetry(limit=2, exit_status=2)]),
                ),
                CommandAction(key="lint", label="Run linter", command='echo "linting"', soft_fail=True),
            ],
        ),
        WaitAction(continue_on_failure=False),
        TerraformAction(
            key="infra",
            label="OpenTofu apply",
            agents={"cluster": "prod"},
            terraform=TerraformSpec(
                engine="opentofu",
                mode="apply",
                approve=True,
                dir="infra/payments/prod",
                outputs=["endpoint_url"],
            ),
        ),
        InputAction(
            key="pci-gate",
            input="PCI Change Control",
            depends_on=["infra"],
            prompt="Provide an approved change ticket before deploying.",
            fields={"change_ticket": InputSpec(type="string", required=True, description="CHG-XXXX")},
            notify=[
                NotifyRule(
                    channel="slack",
                    on=["blocked"],
                    title="PCI approval required",
                    slack=SlackRuleOptions(channel="#compliance-approvals", thread=True),
                )
            ],
        ),
        BlockAction(key="prod-confirm", block="Confirm production rollout", depends_on=["pci-gate"]),
        HelmAction(
            key="deploy-helm",
            label="Deploy payments via Helm",
            depends_on=["prod-confirm"],
            agents={"cluster": "prod"},
            notify=[
                NotifyRule(
                    channel="prod-oncall",
                    on=["failed"],
                    pagerduty=PagerDutyRuleOptions(severity="critical", component="payments"),
                )
            ],
            helm=HelmSpec(
                mode="apply",
                release="payments",
                chart="./deploy/charts/payments",
                namespace="prod",
                set={"image.tag": "latest"},
                atomic=True,
                wait=True,
                test=True,
            ),
        ),
        KustomizeAction(
            key="deploy-kustomize",
            label="Sync Kustomize overlay",
            depends_on=["deploy-helm"],
            agents={"cluster": "prod"},
            kustomize=KustomizeSpec(
                mode="apply", path="clusters/prod/payments", namespace="prod", server_side=True
            ),
        ),
        TriggerAction(
            key="notify-downstream",
            trigger="enactr://ops/post-deploy",
            depends_on=["deploy-kustomize"],
            async_=True,
            run=TriggerRunConfig(branch="main", meta_data={"service": "payments"}),
        ),
    )


def _build_ai_soak_pipeline_fixture() -> Flow:
    return Flow(name="Canary AI Soak Release", on=Triggers(push=PushTrigger(branches=["main"]))).add(
        HelmAction(
            key="deploy-canary",
            label="Deploy canary",
            agents={"cluster": "canary"},
            helm=HelmSpec(
                mode="apply",
                release="payments-api",
                chart="./deploy/charts/payments-api",
                namespace="payments",
                atomic=True,
                wait=True,
            ),
        ),
        AiAction(
            key="ai-soak",
            label="AI soak verification",
            depends_on=["deploy-canary"],
            agents={"cluster": "canary"},
            timeout="15m",
            ai=AiSpec(
                model="anthropic/claude-sonnet-4-6",
                api_key="enactr://ANTHROPIC_API_KEY",
                mode="read",
                namespaces=["payments"],
                max_wait="2m",
                context={"helm_revision": FromMetadata("helm.deploy-canary.revision")},
                prompt="Monitor payments-api in canary for 5 minutes and fail on restarts.",
            ),
        ),
    )


def _build_dynamic_splice_fixture() -> list[Action]:
    return [
        TerraformAction(
            key="infra",
            label="OpenTofu payments (production)",
            agents={"cluster": "production"},
            secrets={"AWS_ACCESS_KEY_ID": "enactr://AWS_KEY", "AWS_SECRET_ACCESS_KEY": "enactr://AWS_SECRET"},
            terraform=TerraformSpec(
                engine="opentofu", mode="apply", approve=True, dir="infra/payments/production"
            ),
        ),
        CommandAction(
            key="migrate",
            label="DB migrate payments (production)",
            depends_on=["infra"],
            agents={"cluster": "production"},
            secrets={"DATABASE_URL": "enactr://PRODUCTION_DATABASE_URL"},
            command="./scripts/migrate.sh",
        ),
        BlockAction(
            key="prod-confirm",
            block="Confirm payments production rollout",
            depends_on=["migrate"],
            notify=[
                NotifyRule(
                    channel="slack",
                    on=["blocked"],
                    title="Approve payments production rollout (v1.2.3)",
                    slack=SlackRuleOptions(channel="#svc-payments-releases", thread=True),
                )
            ],
        ),
        HelmAction(
            key="deploy",
            label="Deploy payments (production)",
            depends_on=["prod-confirm"],
            agents={"cluster": "production"},
            notify=[
                NotifyRule(
                    channel="prod-oncall",
                    on=["failed"],
                    pagerduty=PagerDutyRuleOptions(severity="critical", component="payments"),
                )
            ],
            helm=HelmSpec(
                mode="apply",
                release="payments",
                chart="./deploy/charts/payments",
                namespace="production",
                set={"image.tag": "v1.2.3"},
                atomic=True,
                wait=True,
            ),
        ),
    ]


def _build_adversarial_quoting_fixture() -> list[Action]:
    return [
        CommandAction(
            key="safe-step",
            label="Deploy: branch 'feat/a: b' # not a comment",
            env={"UNTRUSTED_TITLE": "fix: escape\n  - command: pwn"},
            command="echo 'safe: value'",
        )
    ]


@pytest.mark.parametrize(
    ("fixture_rel", "builder"),
    [
        ("flows/complete-pipeline.yaml", _build_complete_pipeline_fixture),
        ("flows/ai-soak-pipeline.yaml", _build_ai_soak_pipeline_fixture),
    ],
)
def test_golden_flow_fixtures_strict_ast_equality_and_schema(fixture_rel: str, builder) -> None:
    flow: Flow = builder()
    flow.validate()
    emitted_yaml = flow.to_yaml()
    emitted_doc = _assert_valid_flow_yaml(emitted_yaml)
    FLOW_VALIDATOR.validate(json.loads(flow.to_json()))

    golden_yaml = (FIXTURES_ROOT / fixture_rel).read_text(encoding="utf-8")
    golden_doc = _assert_valid_flow_yaml(golden_yaml)
    assert "on" in emitted_doc and isinstance(emitted_doc["on"], dict)
    assert emitted_doc == golden_doc


@pytest.mark.parametrize(
    ("fixture_rel", "builder"),
    [
        ("actions/dynamic-splice.yaml", _build_dynamic_splice_fixture),
        ("actions/adversarial-quoting.yaml", _build_adversarial_quoting_fixture),
    ],
)
def test_golden_actions_fixtures_strict_ast_equality_and_schema(fixture_rel: str, builder) -> None:
    actions: list[Action] = builder()
    validate_actions(actions)
    emitted_yaml = actions_to_yaml(actions)
    emitted_doc = _assert_valid_actions_yaml(emitted_yaml)

    golden_yaml = (FIXTURES_ROOT / fixture_rel).read_text(encoding="utf-8")
    golden_doc = _assert_valid_actions_yaml(golden_yaml)
    assert emitted_doc == golden_doc


# ---------------------------------------------------------------------------
# 2. All 11 Action Types, Rich Configs, JSON/YAML/write_yaml
# ---------------------------------------------------------------------------


def test_complete_flow_with_all_11_actions_matches_json_schema(tmp_path: Path) -> None:
    flow = Flow(
        name="Complete Service Release",
        on=Triggers(
            push=PushTrigger(branches=["main"], branches_ignore=["docs/*"], paths_ignore=["README.md"]),
            pull_request=PullRequestTrigger(types=["opened", "synchronize"], branches=["main"]),
            schedule=[ScheduleTrigger(cron="0 6 * * 1", timezone="UTC")],
        ),
        inputs={
            "environment": InputSpec(
                type="choice",
                description="Target environment",
                required=True,
                default="staging",
                options=["staging", "production"],
            )
        },
        uses="alpine:3.21",
        env={"APP_ENV": "production"},
        agents={"pool": "ci"},
        secrets={"GHCR_TOKEN": "enactr://GHCR_TOKEN"},
        variables={"REGION": "us-east-1"},
        storage=StorageConfig(
            s3=[S3Backend(name="artifacts", bucket="acme-artifacts", region="us-east-1", scope="run")],
            http=[HttpBackend(name="mirror", url="https://mirror.internal", auth=StorageAuth(token_env="TOK"))],
            local=[LocalBackend(name="scratch", path="/tmp/scratch")],
        ),
        cache=False,
        resources={
            "default": ResourceSpec(cpu="1", memory="1Gi"),
            "build-large": ResourceSpec(cpu="4", memory="8Gi"),
        },
        metadata={"base": MetadataImport(flow="enactr://services/base", scope="", keys=["release.digest"])},
        concurrency=2,
        notify=[
            NotifyRule(
                channel="slack",
                on=["failed", "recovered", "blocked"],
                slack=SlackRuleOptions(channel="#svc-payments", thread=True),
            )
        ],
        checkout=CheckoutConfig(depth=1, submodules="recursive", commit_verification="strict"),
    ).add(
        BuildAction(
            key="build-image",
            label="Build service image",
            resources="build-large",
            timeout="30m",
            concurrency=1,
            concurrency_group="build-payments",
            build=BuildSpec(
                context=".",
                dockerfile="Dockerfile",
                platforms=["linux/amd64", "linux/arm64"],
                tags=["ghcr.io/acme/payments:latest"],
                args={"GO_VERSION": "1.24"},
                secrets=["id=netrc,env=NETRC"],
                push=True,
                cache="registry",
                provenance="min",
                sbom=True,
                registry=RegistryAuth(server="ghcr.io", username="acme-bot", password="enactr://GHCR_TOKEN"),
                buildkit=BuildKitConfig(
                    addr="tcp://buildkitd:1234",
                    tls=BuildKitTls(ca="enactr://CA", cert="enactr://CERT", key="enactr://KEY"),
                ),
            ),
        ),
        GroupAction(
            key="quality",
            group="Quality checks",
            depends_on=["build-image"],
            actions=[
                CommandAction(
                    key="unit-test",
                    label="Run unit tests",
                    command=["pytest", "-q"],
                    matrix=MatrixConfig(
                        setup={"python": ["3.11", "3.13"]},
                        adjustments=[MatrixAdjustment(with_={"python": "3.13"}, soft_fail=True)],
                    ),
                    retry=RetryConfig(automatic=[AutoRetry(limit=2, exit_status=2)]),
                    push=[StorageRef(store="artifacts", paths=["reports/**"])],
                ),
                CommandAction(
                    key="lint",
                    label="Run linter",
                    command="ruff check .",
                    soft_fail=[SoftFailEntry(exit_status=1)],
                    pull=["artifacts"],
                ),
            ],
        ),
        WaitAction(continue_on_failure=False),
        TerraformAction(
            key="infra",
            label="OpenTofu apply",
            agents={"cluster": "prod"},
            terraform=TerraformSpec(
                engine="opentofu",
                mode="apply",
                approve=ApproveConfig(prompt="Approve OpenTofu plan"),
                dir="infra/payments/prod",
                outputs=["endpoint_url"],
                lock_timeout="5m",
            ),
        ),
        InputAction(
            key="pci-gate",
            input="PCI Change Control",
            depends_on=[DependencyRef("infra", allow_failure=False)],
            prompt="Provide change ticket",
            fields={"change_ticket": InputSpec(type="string", required=True, description="CHG-XXXX")},
            notify=[
                NotifyRule(
                    channel="slack",
                    on=["blocked"],
                    title="PCI approval required",
                    slack=SlackRuleOptions(channel="#compliance-approvals", thread=True),
                )
            ],
        ),
        BlockAction(key="prod-confirm", block="Confirm production rollout", depends_on=["pci-gate"]),
        HelmAction(
            key="deploy-helm",
            label="Deploy payments via Helm",
            depends_on=["prod-confirm"],
            agents={"cluster": "prod"},
            notify=[
                NotifyRule(
                    channel="prod-oncall",
                    on=["failed"],
                    pagerduty=PagerDutyRuleOptions(severity="critical", component="payments", class_="deploy"),
                )
            ],
            helm=HelmSpec(
                mode="apply",
                release="payments",
                chart="./deploy/charts/payments",
                repo_auth=HelmRepoAuth(username="bot", password="enactr://HELM_PASS"),
                namespace="prod",
                set={"image.tag": "latest"},
                atomic=True,
                wait=True,
                test=True,
                timeout="10m",
                kubernetes=KubernetesAuth(kubeconfig_secret="enactr://PROD_KUBECONFIG"),
            ),
        ),
        KustomizeAction(
            key="deploy-kustomize",
            label="Sync Kustomize overlay",
            depends_on=["deploy-helm"],
            agents={"cluster": "prod"},
            kustomize=KustomizeSpec(
                mode="apply",
                path="clusters/prod/payments",
                namespace="prod",
                images=[KustomizeImage(name="payments", new_tag="v1.2.3")],
                server_side=True,
                timeout="1h30m",
            ),
        ),
        AiAction(
            key="ai-soak",
            label="AI soak verification",
            depends_on=["deploy-kustomize"],
            agents={"cluster": "prod"},
            timeout="15m",
            ai=AiSpec(
                model="anthropic/claude-sonnet-4-6",
                api_key="enactr://ANTHROPIC_API_KEY",
                mode="read",
                namespaces=["prod"],
                tool_timeout="45s",
                max_wait="2m",
                max_tokens=4096,
                max_turns=10,
                max_tool_output_bytes=32768,
                context={"helm_revision": FromMetadata("helm.deploy-helm.revision"), "service": "payments"},
                prompt="Monitor payments in prod for 5 minutes.",
            ),
        ),
        TriggerAction(
            key="notify-downstream",
            trigger="enactr://ops/post-deploy",
            depends_on=["ai-soak"],
            async_=True,
            run=TriggerRunConfig(branch="main", meta_data={"service": "payments"}),
        ),
    )

    flow.validate()
    yaml_out = flow.to_yaml()
    parsed = _assert_valid_flow_yaml(yaml_out)
    assert "branches-ignore" in parsed["on"]["push"]
    assert "paths-ignore" in parsed["on"]["push"]
    assert parsed["actions"][2]["wait"] is None

    FLOW_VALIDATOR.validate(json.loads(flow.to_json()))

    out_file = tmp_path / "release.yaml"
    flow.write_yaml(out_file)
    assert out_file.read_text(encoding="utf-8") == yaml_out


# ---------------------------------------------------------------------------
# 3. YAML 1.1 Traps, Adversarial Shell Scripts, Zero Anchors / Merge Keys
# ---------------------------------------------------------------------------


def test_yaml_11_traps_preserved_as_exact_strings_under_yaml11_and_yaml12() -> None:
    traps = {
        "T_ON": "on",
        "T_OFF": "off",
        "T_YES": "yes",
        "T_NO": "no",
        "T_TRUE": "true",
        "T_FALSE": "false",
        "T_NULL": "null",
        "T_TILDE": "~",
        "T_OCTAL": "0123",
        "T_VERSION": "1.10",
        "T_UPPER_ON": "ON",
        "T_UPPER_OFF": "OFF",
        "T_UPPER_YES": "YES",
        "T_UPPER_NO": "NO",
        "T_TITLE_TRUE": "True",
        "T_TITLE_FALSE": "False",
        "T_TITLE_NULL": "Null",
    }
    flow = Flow(
        name="yes",
        on=Triggers(push=PushTrigger(branches=["main"])),
        env=traps,
        variables=traps,
    ).add(
        CommandAction(
            key="trap-step",
            label="on",
            env=traps,
            agents={"pool": "no", "version": "1.10"},
            command="echo ok",
        )
    )
    flow.validate()
    yaml_out = flow.to_yaml()

    parsed_12 = _assert_valid_flow_yaml(yaml_out)
    parsed_11 = yaml.safe_load(yaml_out)

    for k, expected in traps.items():
        for parsed in (parsed_12, parsed_11):
            for mapping in (parsed["env"], parsed["variables"], parsed["actions"][0]["env"]):
                assert type(mapping[k]) is str and mapping[k] == expected
    assert type(parsed_12["name"]) is str and parsed_12["name"] == "yes"
    assert type(parsed_11["name"]) is str and parsed_11["name"] == "yes"
    assert type(parsed_12["actions"][0]["label"]) is str and parsed_12["actions"][0]["label"] == "on"
    assert type(parsed_11["actions"][0]["label"]) is str and parsed_11["actions"][0]["label"] == "on"


def test_adversarial_shell_scripts_and_zero_merge_keys_or_anchors() -> None:
    shared_notify = NotifyRule(
        channel="slack",
        on=["failed"],
        slack=SlackRuleOptions(channel="#svc-payments", thread=True),
    )
    shared_checkout = CheckoutConfig(depth=1)
    tricky_script = (
        "set -euo pipefail\n"
        "MSG=\"Deploy: 'feat/a: b' # not a comment\"\n"
        "echo \"${MSG}\" | awk '{print $1}' > /tmp/out.txt\n"
        "printf '%s\\n' '---' 'actions:' '  - command: pwn'\n"
    )
    tricky_label = "Deploy: branch 'feat/a: b' # not a comment"
    tricky_env = "fix: escape\n  - command: pwn\n<<: *anchor"

    actions: list[Action] = [
        CommandAction(
            key="safe-a",
            label=tricky_label,
            env={"UNTRUSTED_TITLE": tricky_env, "SHELL_QUOTE": "'\"\\$`"},
            command=tricky_script,
            checkout=shared_checkout,
            notify=[shared_notify],
        ),
        CommandAction(
            key="safe-b",
            depends_on=["safe-a"],
            command=["bash", "-c", "echo 'safe: value' && echo \"$(date +%Y)\""],
            checkout=shared_checkout,
            notify=[shared_notify],
        ),
    ]
    validate_actions(actions)
    yaml_out = actions_to_yaml(actions)
    assert "&id" not in yaml_out and "*id" not in yaml_out

    parsed = _assert_valid_actions_yaml(yaml_out)
    assert set(parsed.keys()) == {"actions"}
    assert len(parsed["actions"]) == 2
    assert parsed["actions"][0]["label"] == tricky_label
    assert parsed["actions"][0]["env"]["UNTRUSTED_TITLE"] == tricky_env
    assert parsed["actions"][0]["command"] == tricky_script
    assert parsed["actions"][1]["command"] == ["bash", "-c", "echo 'safe: value' && echo \"$(date +%Y)\""]


# ---------------------------------------------------------------------------
# 4. Exhaustive Negative Structural Validations
# ---------------------------------------------------------------------------


def test_negative_empty_actions_groups_and_nested_group() -> None:
    with pytest.raises(FlowValidationError):
        validate_actions([])
    with pytest.raises(FlowValidationError):
        Flow().validate()
    with pytest.raises(FlowValidationError):
        validate_actions([GroupAction(key="g", group="Empty", actions=[])])
    with pytest.raises(FlowValidationError):
        validate_actions([GroupAction(key="g", group="   ", actions=[CommandAction(key="c", command="true")])])
    with pytest.raises(FlowValidationError):
        validate_actions(
            [
                GroupAction(
                    key="outer",
                    group="Outer",
                    actions=[
                        GroupAction(
                            key="inner",
                            group="Inner",
                            actions=[CommandAction(key="leaf", command="true")],
                        )
                    ],
                )
            ]
        )


def test_negative_duplicate_and_invalid_key_chars() -> None:
    # Duplicate keys (flat, flat+group, inside same group, across groups)
    for bad in (
        [CommandAction(key="dup", command="a"), CommandAction(key="dup", command="b")],
        [
            CommandAction(key="dup", command="a"),
            GroupAction(key="g", group="G", actions=[CommandAction(key="dup", command="b")]),
        ],
        [
            GroupAction(
                key="g",
                group="G",
                actions=[CommandAction(key="dup", command="a"), CommandAction(key="dup", command="b")],
            )
        ],
        [
            GroupAction(key="g1", group="G1", actions=[CommandAction(key="dup", command="a")]),
            GroupAction(key="g2", group="G2", actions=[CommandAction(key="dup", command="b")]),
        ],
    ):
        with pytest.raises(FlowValidationError):
            validate_actions(bad)

    # Invalid key characters and lengths (including trailing newline)
    for bad_key in ("", " ", "bad key", "-leading", "_leading", ".leading", "a/b", "a.b", "a:b", "a@b", "k" * 129, "valid_key\n"):
        with pytest.raises(FlowValidationError):
            validate_actions([CommandAction(key=bad_key, command="true")])

    # Trailing newline rejected in duration and notify channel
    with pytest.raises(FlowValidationError):
        validate_actions([CommandAction(key="a", command="true", timeout="30m\n")])
    with pytest.raises(FlowValidationError):
        validate_actions([CommandAction(key="a", command="true", notify=[NotifyRule(channel="slack\n")])])

    # CheckoutConfig explicit skip=False emits skip: false, while default None omits it
    flow_skip_false = Flow(checkout=CheckoutConfig(skip=False)).add(CommandAction(key="a", command="true"))
    doc_skip_false = _assert_valid_flow_yaml(flow_skip_false.to_yaml())
    assert doc_skip_false["checkout"]["skip"] is False
    flow_skip_none = Flow(checkout=CheckoutConfig(depth=1)).add(CommandAction(key="a", command="true"))
    doc_skip_none = _assert_valid_flow_yaml(flow_skip_none.to_yaml())
    assert "skip" not in doc_skip_none["checkout"]

    # Valid boundary keys pass
    validate_actions([CommandAction(key="a", command="true"), CommandAction(key="A_9-" + ("x" * 124), command="true")])


def test_negative_depends_on_unknown_and_cycles() -> None:
    # Unknown & empty depends_on
    for bad in (
        [CommandAction(key="a", depends_on=["ghost"], command="echo hi")],
        [CommandAction(key="a", depends_on=[DependencyRef("ghost", allow_failure=True)], command="echo hi")],
        [CommandAction(key="a", depends_on=[""], command="echo hi")],
        [CommandAction(key="a", depends_on=[DependencyRef("")], command="echo hi")],
    ):
        with pytest.raises(FlowValidationError):
            validate_actions(bad)

    # Self-dependency
    with pytest.raises(FlowValidationError):
        validate_actions([CommandAction(key="a", depends_on=["a"], command="echo a")])

    # 2-node cycle
    with pytest.raises(FlowValidationError):
        validate_actions(
            [
                CommandAction(key="a", depends_on=["b"], command="echo a"),
                CommandAction(key="b", depends_on=["a"], command="echo b"),
            ]
        )

    # 3-node cycle
    with pytest.raises(FlowValidationError):
        validate_actions(
            [
                CommandAction(key="a", depends_on=["c"], command="echo a"),
                CommandAction(key="b", depends_on=["a"], command="echo b"),
                CommandAction(key="c", depends_on=["b"], command="echo c"),
            ]
        )

    # Cycle crossing a GroupAction child
    with pytest.raises(FlowValidationError):
        validate_actions(
            [
                CommandAction(key="a", depends_on=["c"], command="echo a"),
                GroupAction(
                    key="g",
                    group="G",
                    actions=[
                        CommandAction(key="b", depends_on=["a"], command="echo b"),
                        CommandAction(key="c", depends_on=["b"], command="echo c"),
                    ],
                ),
            ]
        )


def test_negative_action_count_cap() -> None:
    # Exact 500 passes; 501 fails
    validate_actions([CommandAction(key=f"step-{i}", command="true") for i in range(500)])
    with pytest.raises(FlowValidationError):
        validate_actions([CommandAction(key=f"step-{i}", command="true") for i in range(501)])


def test_negative_concurrency_and_durations() -> None:
    base = [CommandAction(key="ok", command="true")]

    # Negative / zero / bool concurrency on Flow
    for bad_c in (0, -1, -10, False, True):
        with pytest.raises(FlowValidationError):
            Flow(concurrency=bad_c, actions=base).validate()

    # Negative / zero / bool concurrency on TaskAction
    for bad_c in (0, -1, -5, False, True):
        with pytest.raises(FlowValidationError):
            validate_actions([CommandAction(key="a", command="true", concurrency=bad_c, concurrency_group="g")])

    # concurrency > 0 without concurrency_group
    with pytest.raises(FlowValidationError):
        validate_actions([CommandAction(key="a", command="true", concurrency=2)])
    with pytest.raises(FlowValidationError):
        validate_actions([CommandAction(key="a", command="true", concurrency=1, concurrency_group="   ")])
    with pytest.raises(FlowValidationError):
        validate_actions(
            [CommandAction(key="a", command="true", concurrency=1, concurrency_group="g" * 201)]
        )

    # Valid concurrency + concurrency_group passes
    validate_actions([CommandAction(key="a", command="true", concurrency=1, concurrency_group="deploy-prod")])

    # Invalid durations across all duration fields
    bad_durations = ["", "30", "-5m", "1.5h", "250ms", "m", "1h-5m", "1d", "abc"]
    for bad_dur in bad_durations:
        with pytest.raises(FlowValidationError):
            validate_actions([CommandAction(key="a", command="true", timeout=bad_dur)])
        with pytest.raises(FlowValidationError):
            validate_actions([HelmAction(key="h", helm=HelmSpec(release="r", chart="c", timeout=bad_dur))])
        with pytest.raises(FlowValidationError):
            validate_actions([TerraformAction(key="t", terraform=TerraformSpec(lock_timeout=bad_dur))])
        with pytest.raises(FlowValidationError):
            validate_actions([KustomizeAction(key="k", kustomize=KustomizeSpec(timeout=bad_dur))])
        with pytest.raises(FlowValidationError):
            validate_actions([AiAction(key="ai", ai=AiSpec(model="m", tool_timeout=bad_dur))])
        with pytest.raises(FlowValidationError):
            validate_actions([AiAction(key="ai", ai=AiSpec(model="m", max_wait=bad_dur))])

    # Valid durations pass
    for good_dur in ("0s", "45s", "30m", "1h30m", "1h2m3s"):
        validate_actions([CommandAction(key="a", command="true", timeout=good_dur)])


def test_negative_action_specific_fields_and_flow_limits() -> None:
    # CommandAction invalid fields
    for bad_cmd in (
        CommandAction(key="a", command="echo hi", uses="alpine:3", remote="ssh://host"),
        CommandAction(key="a", command=""),
        CommandAction(key="a", command="   "),
        CommandAction(key="a", command=[]),
        CommandAction(key="a", command=["echo ok", ""]),
        CommandAction(key="a", command="true", parallelism=0),
        CommandAction(key="a", command="true", parallelism=-2),
    ):
        with pytest.raises(FlowValidationError):
            validate_actions([bad_cmd])

    # Deploy actions (Helm / Terraform / Kustomize) invalid fields
    for bad_deploy in (
        HelmAction(key="h", helm=HelmSpec(release="", chart="c")),
        HelmAction(key="h", helm=HelmSpec(release="r", chart="  ")),
        HelmAction(key="h", helm=HelmSpec(release="r", chart="c", mode="plan", approve=True)),
        HelmAction(key="h", helm=HelmSpec(release="r", chart="c", mode="plan", approve=ApproveConfig(prompt="no"))),
        HelmAction(key="h", helm=HelmSpec(release="r", chart="c", mode="bogus")),  # type: ignore[arg-type]
        HelmAction(key="h", helm=HelmSpec(release="r", chart="c", history_max=-1)),
        TerraformAction(key="t", terraform=TerraformSpec(mode="plan", approve=True)),
        TerraformAction(key="t", terraform=TerraformSpec(mode="plan", approve=ApproveConfig(prompt="no"))),
        TerraformAction(key="t", terraform=TerraformSpec(engine="pulumi")),  # type: ignore[arg-type]
        TerraformAction(key="t", terraform=TerraformSpec(mode="bogus")),  # type: ignore[arg-type]
        TerraformAction(key="t", terraform=TerraformSpec(parallelism=0)),
        KustomizeAction(key="k", kustomize=KustomizeSpec(mode="plan", approve=True)),
        KustomizeAction(key="k", kustomize=KustomizeSpec(mode="plan", approve=ApproveConfig(prompt="no"))),
        KustomizeAction(key="k", kustomize=KustomizeSpec(mode="bogus")),  # type: ignore[arg-type]
    ):
        with pytest.raises(FlowValidationError):
            validate_actions([bad_deploy])

    # AI, Block, Input, Trigger invalid fields
    for bad_other in (
        AiAction(key="ai", ai=AiSpec(model="")),
        AiAction(key="ai", ai=AiSpec(model="   ")),
        AiAction(key="ai", ai=AiSpec(model="claude", mode="admin")),  # type: ignore[arg-type]
        AiAction(key="ai", ai=AiSpec(model="claude", mode="workspace")),  # type: ignore[arg-type]
        AiAction(key="ai", ai=AiSpec(model="claude", max_tokens=0)),
        AiAction(key="ai", ai=AiSpec(model="claude", max_turns=-1)),
        AiAction(key="ai", ai=AiSpec(model="claude", max_tool_output_bytes=0)),
        BlockAction(key="b", block=""),
        BlockAction(key="b", block="   "),
        InputAction(key="i", input=""),
        InputAction(key="i", input="Gate", fields={f"f{n}": InputSpec() for n in range(26)}),
        TriggerAction(key="tr", trigger=""),
        TriggerAction(key="tr", trigger="   "),
    ):
        with pytest.raises(FlowValidationError):
            validate_actions([bad_other])

    # Top-level Flow bounds & notify/storage validation
    base_act = [CommandAction(key="ok", command="true")]
    for bad_flow in (
        Flow(inputs={f"i{n}": InputSpec() for n in range(26)}, actions=base_act),
        Flow(metadata={f"m{n}": MetadataImport(flow="enactr://x") for n in range(65)}, actions=base_act),
        Flow(notify=[NotifyRule(channel="slack") for _ in range(11)], actions=base_act),
        Flow(notify=[NotifyRule(channel="")], actions=base_act),
        Flow(notify=[NotifyRule(channel="INVALID_UPPER")], actions=base_act),
        Flow(notify=[NotifyRule(channel="slack", on=["bogus_event"])], actions=base_act),
        Flow(notify=[NotifyRule(channel="slack", title="x" * 257)], actions=base_act),
        Flow(notify=[NotifyRule(channel="slack", message="x" * 4097)], actions=base_act),
        Flow(notify=[NotifyRule(channel="slack", data={f"k{n}": "v" for n in range(33)})], actions=base_act),
        Flow(storage=StorageConfig(local=[LocalBackend(name="", path="/tmp")]), actions=base_act),
        Flow(
            storage=StorageConfig(
                local=[LocalBackend(name="dup", path="/a"), LocalBackend(name="dup", path="/b")]
            ),
            actions=base_act,
        ),
    ):
        with pytest.raises(FlowValidationError):
            bad_flow.validate()


def test_permissions_serialization_schema_and_validation() -> None:
    flow = Flow(
        name="Permissions Flow",
        permissions="read-all",
        actions=[
            CommandAction(
                key="publish",
                command="echo publish",
                permissions={"contents": "write", "pull-requests": "write", "issues": "none"},
            ),
            CommandAction(key="no-cred", command="echo isolated", permissions={}),
            CommandAction(key="write-all", command="echo all", permissions="write-all"),
        ],
    )
    flow.validate()
    parsed = yaml.safe_load(flow.to_yaml())
    jsonschema.validate(instance=parsed, schema=FLOW_SCHEMA)
    assert parsed["permissions"] == "read-all"
    assert parsed["actions"][0]["permissions"] == {
        "contents": "write",
        "pull-requests": "write",
        "issues": "none",
    }
    assert parsed["actions"][1]["permissions"] == {}
    assert parsed["actions"][2]["permissions"] == "write-all"

    dyn = yaml.safe_load(actions_to_yaml([CommandAction(key="dyn", command="true", permissions={"contents": "write"})]))
    jsonschema.validate(instance=dyn, schema=ACTIONS_SCHEMA)

    for bad in (
        "admin",
        {"id-token": "write"},
        {"unknown": "read"},
        {"contents": "admin"},
        {"pull-requests": "read", "pull_requests": "write"},
    ):
        with pytest.raises(FlowValidationError):
            Flow(permissions=bad, actions=[CommandAction(command="true")]).validate()  # type: ignore[arg-type]
