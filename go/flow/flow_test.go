package flow

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"

	"gopkg.in/yaml.v3"
)

func TestCompleteFlowAll11ActionsYAMLAndJSON(t *testing.T) {
	depth := 1
	temp := 0.2
	annotate := true
	historyMax := 5
	refresh := false
	savePlan := true
	pluginCache := true

	f := New("Complete Service Release").
		On(Triggers{
			Push:     &PushTrigger{Branches: []string{"main"}},
			Schedule: []ScheduleTrigger{{Cron: "0 6 * * 1", Timezone: "UTC"}},
		}).
		Input("environment", InputSpec{
			Type:     InputChoice,
			Required: true,
			Default:  "staging",
			Options:  []string{"staging", "production"},
		}).
		Uses("alpine:3.21").
		EnvVar("APP_ENV", "production").
		Agent("pool", "ci").
		Secret("GHCR_TOKEN", "enactr://GHCR_TOKEN").
		Variable("REGION", "us-east-1").
		Storage(StorageConfig{
			S3: []S3Storage{{Name: "artifacts", Bucket: "acme-artifacts", Region: "us-east-1", Scope: ScopeRun}},
			HTTP: []HTTPStorage{{
				Name:  "http-store",
				URL:   "https://artifacts.acme.internal",
				Auth:  &StorageAuth{TokenEnv: "STORE_TOKEN"},
				Scope: ScopeGlobal,
			}},
			Local: []LocalStorage{{Name: "local-cache", Path: "/tmp/cache", Scope: ScopeRun}},
		}).
		Cache(true).
		Resource("default", "1", "1Gi").
		Resource("build-large", "4", "8Gi").
		ImportMetadata("base", MetadataImport{Flow: "enactr://services/base", Scope: "branch:main", Keys: []string{"release.digest"}}).
		Concurrency(2).
		Notify(NotifyRule{
			Channel: "slack",
			On:      []string{"failed", "recovered", "blocked"},
			Slack:   &SlackRuleOptions{Channel: "#svc-payments", Thread: true},
		}).
		Checkout(CheckoutConfig{Depth: &depth, Submodules: SubmodulesRecursive()}).
		Add(
			// 1. Build
			Build("Build service image", BuildSpec{
				Context:    ".",
				Dockerfile: "Dockerfile",
				Target:     "prod",
				Platforms:  []string{"linux/amd64", "linux/arm64"},
				Tags:       []string{"ghcr.io/acme/payments:latest"},
				Args:       map[string]string{"VERSION": "1.2.3"},
				Push:       true,
				Cache:      CacheRegistry,
				Provenance: "min",
				SBOM:       true,
				Registry:   &RegistryAuth{Username: "acme-bot", Password: "enactr://GHCR_TOKEN"},
				Buildkit:   BuildkitAddr("tcp://buildkitd:1234"),
			}).Key("build-image").Resources("build-large").Timeout(30*time.Minute).Concurrency(1, "build-payments"),

			// 2. Group + 3. Command (RunLines & Run)
			Group("Quality checks",
				Command("Run unit tests").
					Key("unit-test").
					RunLines(`echo "testing"`, `go test ./...`).
					Parallelism(2).
					Priority(5).
					Arg("suite", "unit").
					Matrix(MatrixConfig{
						Setup: map[string][]any{"os": {"linux", "darwin"}},
						Adjustments: []MatrixAdjustment{{
							With:     map[string]any{"os": "darwin"},
							SoftFail: SoftFailCodes(ExitCode(1), ExitAny()),
						}},
					}).
					Retry(RetryConfig{Automatic: []AutoRetry{{Limit: 2, ExitStatus: ExitCode(2)}}}).
					Pull(StoreName("artifacts"), StorageRef{Store: "local-cache", From: "dist", To: "./dist", Paths: []string{"*.tar.gz"}}).
					Push(StoreName("artifacts")),
				Command("Run linter").
					Key("lint").
					Run(`echo "linting"`).
					SoftFail(true).
					Skip("nightly only").
					Checkout(CheckoutConfig{Submodules: SubmodulesBool(false)}),
			).Key("quality").DependsOn("build-image").Agent("tier", "fast"),

			// 4. Wait
			Wait().ContinueOnFailure(false),

			// 5. Terraform (OpenTofu)
			Terraform("OpenTofu apply", TerraformSpec{
				Engine:        EngineOpenTofu,
				Mode:          DeployApply,
				Approve:       ApproveBool(true),
				Annotate:      &annotate,
				Dir:           "infra/payments/prod",
				Workspace:     "prod",
				VarFiles:      []string{"prod.tfvars"},
				Vars:          map[string]string{"env": "prod"},
				BackendConfig: map[string]string{"bucket": "tfstate"},
				Targets:       []string{"module.app"},
				Parallelism:   4,
				Refresh:       &refresh,
				LockTimeout:   90 * time.Second,
				SavePlan:      &savePlan,
				PlanStore:     "artifacts",
				PluginCache:   &pluginCache,
				Outputs:       []string{"endpoint_url"},
			}).Key("infra").Agent("cluster", "prod"),

			// 6. Input
			Input("PCI Change Control").
				Key("pci-gate").
				DependsOn("infra").
				Prompt("Provide an approved change ticket before deploying.").
				Field("change_ticket", InputSpec{Type: InputString, Required: true, Description: "CHG-XXXX"}).
				Field("dry_run", InputSpec{Type: InputBoolean, Default: false}).
				Field("canary_pct", InputSpec{Type: InputNumber, Default: 10}).
				Notify(NotifyRule{
					Channel: "slack",
					On:      []string{"blocked"},
					Title:   "PCI approval required",
					Slack:   &SlackRuleOptions{Channel: "#compliance-approvals", Thread: true},
				}),

			// 7. Block
			Block("Confirm production rollout").
				Key("prod-confirm").
				Prompt("Double check canary dashboards.").
				DependsOn("pci-gate"),

			// 8. Helm
			Helm("Deploy payments via Helm", HelmSpec{
				Mode:             DeployApply,
				Approve:          ApprovePrompt("Approve Helm diff"),
				Release:          "payments",
				Chart:            "./deploy/charts/payments",
				Repo:             "https://charts.acme.internal",
				RepoAuth:         &HelmRepoAuth{Username: "bot", Password: "enactr://HELM_PASS"},
				Namespace:        "prod",
				CreateNamespace:  true,
				Values:           []string{"values-prod.yaml"},
				Set:              map[string]string{"image.tag": "latest"},
				SetString:        map[string]string{"version": "1.10"},
				Atomic:           true,
				Wait:             true,
				Test:             true,
				HistoryMax:       &historyMax,
				DependencyUpdate: true,
				Timeout:          5 * time.Minute,
				Kubernetes:       &KubernetesAuth{KubeconfigSecret: "enactr://KUBECONFIG", Context: "prod"},
			}).Key("deploy-helm").DependsOn("prod-confirm").Agent("cluster", "prod").
				Notify(NotifyRule{
					Channel:   "prod-oncall",
					On:        []string{"failed"},
					PagerDuty: &PagerDutyRuleOptions{Severity: "critical", Component: "payments"},
				}),

			// 9. Kustomize
			Kustomize("Sync Kustomize overlay", KustomizeSpec{
				Mode:           DeployApply,
				Path:           "clusters/prod/payments",
				Namespace:      "prod",
				Images:         []KustomizeImage{{Name: "payments", NewTag: "v1.2.3"}},
				ServerSide:     true,
				ForceConflicts: true,
				FieldManager:   "enactr",
				Prune:          "app=payments",
				EnableHelm:     true,
				WaitFor:        []string{"deployment/payments"},
				Timeout:        3 * time.Minute,
			}).Key("deploy-kustomize").DependsOn("deploy-helm").Agent("cluster", "prod"),

			// 10. AI
			AI("AI soak verification", AISpec{
				Model:              "anthropic/claude-sonnet-4-6",
				APIKey:             "enactr://ANTHROPIC_API_KEY",
				Mode:               AIModeRead,
				Namespaces:         []string{"payments"},
				Temperature:        &temp,
				MaxTokens:          4096,
				MaxTurns:           8,
				ReasoningEffort:    "medium",
				ToolTimeout:        30 * time.Second,
				MaxToolOutputBytes: 16384,
				MaxWait:            2 * time.Minute,
				Annotate:           &annotate,
				Context: map[string]AIContextValue{
					"helm_revision": FromMetadata("helm.deploy-helm.revision"),
					"ring":          Literal("prod"),
				},
				Prompt: "Monitor payments for 5 minutes and fail on restarts.",
			}).Key("ai-soak").DependsOn("deploy-kustomize").Timeout(15*time.Minute),

			// 11. Trigger
			Trigger("enactr://ops/post-deploy").
				Key("notify-downstream").
				DependsOnAllowFailure("ai-soak").
				Async(true).
				SoftFail(true).
				Run(TriggerRunConfig{Branch: "main", MetaData: map[string]string{"service": "payments"}}),
		).
		Build()

	yamlBytes, err := f.ToYAML()
	if err != nil {
		t.Fatalf("ToYAML failed: %v", err)
	}
	yamlText := string(yamlBytes)

	if strings.Contains(yamlText, "<<:") || strings.Contains(yamlText, "&") {
		t.Fatalf("unexpected YAML anchor/merge key in output:\n%s", yamlText)
	}

	var parsed map[string]any
	if err := yaml.Unmarshal(yamlBytes, &parsed); err != nil {
		t.Fatalf("emitted YAML did not parse: %v\n%s", err, yamlText)
	}
	if parsed["name"] != "Complete Service Release" {
		t.Fatalf("unexpected name: %v", parsed["name"])
	}
	acts, ok := parsed["actions"].([]any)
	if !ok || len(acts) != 10 {
		t.Fatalf("expected 10 top-level actions (11 total incl. group children), got %T len=%d", parsed["actions"], len(acts))
	}
	waitAct := acts[2].(map[string]any)
	if _, exists := waitAct["wait"]; !exists || waitAct["wait"] != nil {
		t.Fatalf("expected wait: null, got %#v", waitAct)
	}
	aiAct := acts[8].(map[string]any)["ai"].(map[string]any)
	if aiAct["max_wait"] != "2m" || aiAct["tool_timeout"] != "30s" {
		t.Fatalf("unexpected AI durations: %#v", aiAct)
	}

	jsonBytes, err := f.ToJSON()
	if err != nil {
		t.Fatalf("ToJSON failed: %v", err)
	}
	var jsonParsed map[string]any
	if err := json.Unmarshal(jsonBytes, &jsonParsed); err != nil {
		t.Fatalf("emitted JSON invalid: %v\n%s", err, string(jsonBytes))
	}

	outPath := filepath.Join(t.TempDir(), "release.yaml")
	if err := f.WriteYAML(outPath); err != nil {
		t.Fatalf("WriteYAML failed: %v", err)
	}
	disk, err := os.ReadFile(outPath)
	if err != nil || string(disk) != yamlText {
		t.Fatalf("WriteYAML content mismatch")
	}

	// Duration formatting edge cases.
	for _, tc := range []struct {
		d    time.Duration
		want string
	}{
		{0, ""},
		{500 * time.Millisecond, "1s"},
		{90 * time.Second, "1m30s"},
		{90 * time.Minute, "1h30m"},
		{time.Hour + 2*time.Minute + 3*time.Second, "1h2m3s"},
	} {
		if got := Duration(tc.d).String(); got != tc.want {
			t.Fatalf("Duration(%v).String() = %q, want %q", tc.d, got, tc.want)
		}
	}
}

func TestYAML11TrapsAndAdversarialShellScripts(t *testing.T) {
	t.Run("YAML 1.1 scalar traps remain strings across round-trip", func(t *testing.T) {
		traps := map[string]string{
			"K_ON":    "on",
			"K_OFF":   "off",
			"K_YES":   "yes",
			"K_NO":    "no",
			"K_TRUE":  "true",
			"K_FALSE": "false",
			"K_NULL":  "null",
			"K_TILDE": "~",
			"K_OCTAL": "0123",
			"K_FLOAT": "1.10",
			"K_UP_NO": "NO",
			"K_UP_ON": "ON",
		}
		cmd := Command("yes").Key("traps").Run("echo ok")
		for k, v := range traps {
			cmd.EnvVar(k, v)
		}
		raw, err := ActionsYAML([]Action{cmd})
		if err != nil {
			t.Fatalf("ActionsYAML failed: %v", err)
		}
		if strings.Contains(string(raw), "<<") {
			t.Fatalf("unexpected merge key in YAML:\n%s", string(raw))
		}
		var doc struct {
			Actions []map[string]any `yaml:"actions"`
		}
		if err := yaml.Unmarshal(raw, &doc); err != nil {
			t.Fatalf("unmarshal YAML 1.1 traps: %v\n%s", err, string(raw))
		}
		label, ok := doc.Actions[0]["label"].(string)
		if !ok || label != "yes" {
			t.Fatalf("label was coerced: %T (%#v)", doc.Actions[0]["label"], doc.Actions[0]["label"])
		}
		envMap := doc.Actions[0]["env"].(map[string]any)
		for k, want := range traps {
			got, ok := envMap[k].(string)
			if !ok || got != want {
				t.Fatalf("env[%q] coerced or corrupted: got %T (%#v), want string %q\nYAML:\n%s",
					k, envMap[k], envMap[k], want, string(raw))
			}
		}
	})

	t.Run("adversarial quoting and multi-line shell scripts", func(t *testing.T) {
		evilLabel := `Deploy: branch 'feat/a: b' # not a comment`
		evilEnv := "fix: escape\n  - command: pwn\n<<: *anchor"
		evilScript := strings.Join([]string{
			`set -euo pipefail`,
			`cat <<'EOF' > /tmp/msg.txt`,
			`  - key: injected`,
			`    command: "rm -rf / # 'quoted' {{ inputs.x }}"`,
			`EOF`,
			`echo "done: $(date +%s)"`,
		}, "\n")

		raw, err := ActionsYAML([]Action{
			Command(evilLabel).
				Key("safe-step").
				EnvVar("UNTRUSTED_TITLE", evilEnv).
				Run(evilScript),
		})
		if err != nil {
			t.Fatalf("ActionsYAML failed: %v", err)
		}
		var doc struct {
			Actions []map[string]any `yaml:"actions"`
		}
		if err := yaml.Unmarshal(raw, &doc); err != nil {
			t.Fatalf("adversarial YAML failed to parse: %v\n%s", err, string(raw))
		}
		if len(doc.Actions) != 1 {
			t.Fatalf("YAML injection occurred: expected 1 action, got %d:\n%s", len(doc.Actions), string(raw))
		}
		if doc.Actions[0]["label"] != evilLabel {
			t.Fatalf("label corrupted: got %q want %q", doc.Actions[0]["label"], evilLabel)
		}
		if doc.Actions[0]["command"] != evilScript {
			t.Fatalf("command script corrupted:\ngot:  %q\nwant: %q", doc.Actions[0]["command"], evilScript)
		}
		envMap := doc.Actions[0]["env"].(map[string]any)
		if envMap["UNTRUSTED_TITLE"] != evilEnv {
			t.Fatalf("env corrupted: got %q want %q", envMap["UNTRUSTED_TITLE"], evilEnv)
		}
	})
}

func TestAll4GoldenConformanceFixturesStrictASTParity(t *testing.T) {
	compareYAML := func(t *testing.T, fixtureRel string, gotYAML []byte) {
		t.Helper()
		if strings.Contains(string(gotYAML), "<<") {
			t.Fatalf("%s emitted YAML contains forbidden merge key (<<):\n%s", fixtureRel, string(gotYAML))
		}
		wantBytes, err := os.ReadFile(filepath.Join("..", "..", "conformance", "fixtures", fixtureRel))
		if err != nil {
			t.Fatalf("read fixture %s: %v", fixtureRel, err)
		}
		var wantObj, gotObj any
		if err := yaml.Unmarshal(wantBytes, &wantObj); err != nil {
			t.Fatalf("parse fixture %s: %v", fixtureRel, err)
		}
		if err := yaml.Unmarshal(gotYAML, &gotObj); err != nil {
			t.Fatalf("parse emitted YAML for %s: %v\n%s", fixtureRel, err, string(gotYAML))
		}
		if !reflect.DeepEqual(gotObj, wantObj) {
			t.Fatalf("fixture %s AST mismatch:\ngot:\n%s\nwant:\n%s", fixtureRel, string(gotYAML), string(wantBytes))
		}
	}

	// 1. flows/complete-pipeline.yaml
	t.Run("flows/complete-pipeline.yaml", func(t *testing.T) {
		depth := 1
		complete := New("Complete Service Release").
			On(Triggers{
				Push:     &PushTrigger{Branches: []string{"main"}},
				Schedule: []ScheduleTrigger{{Cron: "0 6 * * 1", Timezone: "UTC"}},
			}).
			Input("environment", InputSpec{
				Type:     InputChoice,
				Required: true,
				Default:  "staging",
				Options:  []string{"staging", "production"},
			}).
			Uses("alpine:3.21").
			EnvVar("APP_ENV", "production").
			Agent("pool", "ci").
			Secret("GHCR_TOKEN", "enactr://GHCR_TOKEN").
			Variable("REGION", "us-east-1").
			Storage(StorageConfig{
				S3: []S3Storage{{
					Name:   "artifacts",
					Bucket: "acme-artifacts",
					Region: "us-east-1",
					Scope:  ScopeRun,
				}},
			}).
			Cache(true).
			Resource("default", "1", "1Gi").
			Resource("build-large", "4", "8Gi").
			ImportMetadata("base", MetadataImport{
				Flow: "enactr://services/base",
				Keys: []string{"release.digest"},
			}).
			Concurrency(2).
			Notify(NotifyRule{
				Channel: "slack",
				On:      []string{"failed", "recovered", "blocked"},
				Slack:   &SlackRuleOptions{Channel: "#svc-payments", Thread: true},
			}).
			Checkout(CheckoutConfig{Depth: &depth}).
			Add(
				Build("Build service image", BuildSpec{
					Context:    ".",
					Dockerfile: "Dockerfile",
					Platforms:  []string{"linux/amd64", "linux/arm64"},
					Tags:       []string{"ghcr.io/acme/payments:latest"},
					Push:       true,
					Cache:      CacheRegistry,
					Provenance: "min",
					Registry:   &RegistryAuth{Username: "acme-bot", Password: "enactr://GHCR_TOKEN"},
				}).Key("build-image").Resources("build-large").Timeout(30*time.Minute),

				Group("Quality checks",
					Command("Run unit tests").
						Key("unit-test").
						RunLines(`echo "testing"`).
						Retry(RetryConfig{Automatic: []AutoRetry{{Limit: 2, ExitStatus: ExitCode(2)}}}),
					Command("Run linter").
						Key("lint").
						Run(`echo "linting"`).
						SoftFail(true),
				).Key("quality").DependsOn("build-image"),

				Wait().ContinueOnFailure(false),

				Terraform("OpenTofu apply", TerraformSpec{
					Engine:  EngineOpenTofu,
					Mode:    DeployApply,
					Approve: ApproveBool(true),
					Dir:     "infra/payments/prod",
					Outputs: []string{"endpoint_url"},
				}).Key("infra").Agent("cluster", "prod"),

				Input("PCI Change Control").
					Key("pci-gate").
					DependsOn("infra").
					Prompt("Provide an approved change ticket before deploying.").
					Field("change_ticket", InputSpec{
						Type:        InputString,
						Required:    true,
						Description: "CHG-XXXX",
					}).
					Notify(NotifyRule{
						Channel: "slack",
						On:      []string{"blocked"},
						Title:   "PCI approval required",
						Slack:   &SlackRuleOptions{Channel: "#compliance-approvals", Thread: true},
					}),

				Block("Confirm production rollout").
					Key("prod-confirm").
					DependsOn("pci-gate"),

				Helm("Deploy payments via Helm", HelmSpec{
					Mode:      DeployApply,
					Release:   "payments",
					Chart:     "./deploy/charts/payments",
					Namespace: "prod",
					Set:       map[string]string{"image.tag": "latest"},
					Atomic:    true,
					Wait:      true,
					Test:      true,
				}).Key("deploy-helm").DependsOn("prod-confirm").Agent("cluster", "prod").
					Notify(NotifyRule{
						Channel:   "prod-oncall",
						On:        []string{"failed"},
						PagerDuty: &PagerDutyRuleOptions{Severity: "critical", Component: "payments"},
					}),

				Kustomize("Sync Kustomize overlay", KustomizeSpec{
					Mode:       DeployApply,
					Path:       "clusters/prod/payments",
					Namespace:  "prod",
					ServerSide: true,
				}).Key("deploy-kustomize").DependsOn("deploy-helm").Agent("cluster", "prod"),

				Trigger("enactr://ops/post-deploy").
					Key("notify-downstream").
					DependsOn("deploy-kustomize").
					Async(true).
					Run(TriggerRunConfig{
						Branch:   "main",
						MetaData: map[string]string{"service": "payments"},
					}),
			).
			Build()

		got, err := complete.ToYAML()
		if err != nil {
			t.Fatalf("complete.ToYAML: %v", err)
		}
		compareYAML(t, filepath.Join("flows", "complete-pipeline.yaml"), got)
	})

	// 2. flows/ai-soak-pipeline.yaml
	t.Run("flows/ai-soak-pipeline.yaml", func(t *testing.T) {
		aiFlow := New("Canary AI Soak Release").
			On(Triggers{Push: &PushTrigger{Branches: []string{"main"}}}).
			Add(
				Helm("Deploy canary", HelmSpec{
					Mode: DeployApply, Release: "payments-api", Chart: "./deploy/charts/payments-api",
					Namespace: "payments", Atomic: true, Wait: true,
				}).Key("deploy-canary").Agent("cluster", "canary"),
				AI("AI soak verification", AISpec{
					Model: "anthropic/claude-sonnet-4-6", APIKey: "enactr://ANTHROPIC_API_KEY",
					Mode: AIModeRead, Namespaces: []string{"payments"}, MaxWait: 2 * time.Minute,
					Context: map[string]AIContextValue{"helm_revision": FromMetadata("helm.deploy-canary.revision")},
					Prompt:  "Monitor payments-api in canary for 5 minutes and fail on restarts.",
				}).Key("ai-soak").DependsOn("deploy-canary").Agent("cluster", "canary").Timeout(15*time.Minute),
			).
			Build()
		got, err := aiFlow.ToYAML()
		if err != nil {
			t.Fatalf("aiFlow.ToYAML: %v", err)
		}
		compareYAML(t, filepath.Join("flows", "ai-soak-pipeline.yaml"), got)
	})

	// 3. actions/dynamic-splice.yaml
	t.Run("actions/dynamic-splice.yaml", func(t *testing.T) {
		got, err := ActionsYAML([]Action{
			Terraform("OpenTofu payments (production)", TerraformSpec{
				Engine: EngineOpenTofu, Mode: DeployApply, Approve: ApproveBool(true),
				Dir: "infra/payments/production",
			}).Key("infra").Agent("cluster", "production").
				Secret("AWS_ACCESS_KEY_ID", "enactr://AWS_KEY").
				Secret("AWS_SECRET_ACCESS_KEY", "enactr://AWS_SECRET"),
			Command("DB migrate payments (production)").
				Key("migrate").DependsOn("infra").Agent("cluster", "production").
				Secret("DATABASE_URL", "enactr://PRODUCTION_DATABASE_URL").
				Run("./scripts/migrate.sh"),
			Block("Confirm payments production rollout").
				Key("prod-confirm").DependsOn("migrate").
				Notify(NotifyRule{
					Channel: "slack", On: []string{"blocked"},
					Title: "Approve payments production rollout (v1.2.3)",
					Slack: &SlackRuleOptions{Channel: "#svc-payments-releases", Thread: true},
				}),
			Helm("Deploy payments (production)", HelmSpec{
				Mode: DeployApply, Release: "payments", Chart: "./deploy/charts/payments",
				Namespace: "production", Set: map[string]string{"image.tag": "v1.2.3"},
				Atomic: true, Wait: true,
			}).Key("deploy").DependsOn("prod-confirm").Agent("cluster", "production").
				Notify(NotifyRule{
					Channel: "prod-oncall", On: []string{"failed"},
					PagerDuty: &PagerDutyRuleOptions{Severity: "critical", Component: "payments"},
				}),
		})
		if err != nil {
			t.Fatalf("ActionsYAML dynamic-splice: %v", err)
		}
		compareYAML(t, filepath.Join("actions", "dynamic-splice.yaml"), got)
	})

	// 4. actions/adversarial-quoting.yaml
	t.Run("actions/adversarial-quoting.yaml", func(t *testing.T) {
		got, err := ActionsYAML([]Action{
			Command(`Deploy: branch 'feat/a: b' # not a comment`).
				Key("safe-step").
				EnvVar("UNTRUSTED_TITLE", "fix: escape\n  - command: pwn").
				Run(`echo 'safe: value'`),
		})
		if err != nil {
			t.Fatalf("ActionsYAML adversarial-quoting: %v", err)
		}
		compareYAML(t, filepath.Join("actions", "adversarial-quoting.yaml"), got)
	})
}

func TestValidationNegativeCases(t *testing.T) {
	assertValidationErr := func(t *testing.T, err error, substr string) {
		t.Helper()
		var ve *ValidationError
		if !errors.As(err, &ve) {
			t.Fatalf("expected *ValidationError containing %q, got %T (%v)", substr, err, err)
		}
		if !strings.Contains(ve.Error(), substr) {
			t.Fatalf("expected ValidationError containing %q, got %q", substr, ve.Error())
		}
	}

	t.Run("nil flow and empty actions", func(t *testing.T) {
		var nilFlow *Flow
		assertValidationErr(t, nilFlow.Validate(), "nil")
		assertValidationErr(t, ValidateActions(nil), "empty")
		assertValidationErr(t, ValidateActions([]Action{}), "empty")
		assertValidationErr(t, New("empty").Validate(), "empty")
		assertValidationErr(t, ValidateActions([]Action{nil}), "action is nil")
	})

	t.Run("duplicate keys and invalid key chars", func(t *testing.T) {
		assertValidationErr(t, ValidateActions([]Action{
			Command("a").Key("dup").Run("echo a"),
			Group("g", Command("b").Key("dup").Run("echo b")),
		}), "duplicate action key")

		for _, badKey := range []string{"-leading", ".dot", "has space", "a/b", "a:b", "a.b", strings.Repeat("k", 129)} {
			assertValidationErr(t, ValidateActions([]Action{
				Command("a").Key(badKey).Run("echo a"),
			}), "invalid action key")
		}
	})

	t.Run("depends_on unknown, empty, self, 2-node, and 3-node cycles", func(t *testing.T) {
		assertValidationErr(t, ValidateActions([]Action{
			Command("a").Key("a").DependsOn("missing").Run("echo a"),
		}), "unknown key")

		assertValidationErr(t, ValidateActions([]Action{
			Command("a").Key("a").DependsOn("").Run("echo a"),
		}), "empty key")

		assertValidationErr(t, ValidateActions([]Action{
			Command("a").Key("a").DependsOn("a").Run("echo a"),
		}), "depend on itself")

		assertValidationErr(t, ValidateActions([]Action{
			Command("a").Key("a").DependsOn("b").Run("echo a"),
			Command("b").Key("b").DependsOn("a").Run("echo b"),
		}), "cycle")

		assertValidationErr(t, ValidateActions([]Action{
			Command("a").Key("a").DependsOn("c").Run("echo a"),
			Command("b").Key("b").DependsOn("a").Run("echo b"),
			Command("c").Key("c").DependsOn("b").Run("echo c"),
		}), "cycle")
	})

	t.Run("empty group and nested group", func(t *testing.T) {
		assertValidationErr(t, ValidateActions([]Action{
			Group("empty-group"),
		}), "at least one action")

		assertValidationErr(t, ValidateActions([]Action{
			Group("outer", Group("inner", Command("x").Run("true"))),
		}), "nested group")
	})

	t.Run("over 500 actions", func(t *testing.T) {
		acts := make([]Action, 501)
		for i := range acts {
			acts[i] = Command("x").Run("echo x")
		}
		assertValidationErr(t, ValidateActions(acts), "max 500")
	})

	t.Run("concurrency bounds and missing concurrency_group", func(t *testing.T) {
		assertValidationErr(t, New("neg-flow-conc").Concurrency(0).Add(Command("a").Run("true")).Validate(), "concurrency must be >= 1")
		assertValidationErr(t, New("neg-flow-conc2").Concurrency(-3).Add(Command("a").Run("true")).Validate(), "concurrency must be >= 1")

		assertValidationErr(t, ValidateActions([]Action{
			Command("c").Concurrency(2, "").Run("true"),
		}), "non-empty concurrency_group")
		assertValidationErr(t, ValidateActions([]Action{
			Command("c").Concurrency(2, "   ").Run("true"),
		}), "non-empty concurrency_group")
		assertValidationErr(t, ValidateActions([]Action{
			Command("c").Concurrency(-1, "grp").Run("true"),
		}), "concurrency must be >= 1")
		assertValidationErr(t, ValidateActions([]Action{
			Command("c").Concurrency(0, "grp").Run("true"),
		}), "concurrency must be >= 1")
		assertValidationErr(t, ValidateActions([]Action{
			Command("c").Concurrency(1, strings.Repeat("g", 201)).Run("true"),
		}), "exceeds 200")
		assertValidationErr(t, ValidateActions([]Action{
			Build("b", BuildSpec{}).Concurrency(1, ""),
		}), "non-empty concurrency_group")
	})

	t.Run("invalid negative durations", func(t *testing.T) {
		assertValidationErr(t, ValidateActions([]Action{
			Command("c").Timeout(-time.Second).Run("true"),
		}), "timeout must not be negative")
		assertValidationErr(t, ValidateActions([]Action{
			Helm("h", HelmSpec{Release: "app", Chart: "./c", Timeout: -time.Second}),
		}), "helm.timeout must not be negative")
		assertValidationErr(t, ValidateActions([]Action{
			Kustomize("k", KustomizeSpec{Timeout: -time.Second}),
		}), "kustomize.timeout must not be negative")
		assertValidationErr(t, ValidateActions([]Action{
			Terraform("tf", TerraformSpec{LockTimeout: -time.Second}),
		}), "terraform.lock_timeout must not be negative")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", MaxWait: -time.Second}),
		}), "ai.max_wait must not be negative")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", ToolTimeout: -time.Second}),
		}), "ai.tool_timeout must not be negative")
	})

	t.Run("invalid command, build, deploy, ai, block, input, and trigger fields", func(t *testing.T) {
		// Command
		assertValidationErr(t, ValidateActions([]Action{Command("empty")}), "at least one command")
		assertValidationErr(t, ValidateActions([]Action{
			Command("bad").Uses("alpine:3.21").Remote("host:22").Run("echo bad"),
		}), "mutually exclusive")
		assertValidationErr(t, ValidateActions([]Action{
			Command("bad").Parallelism(-1).Run("true"),
		}), "parallelism")

		// Build
		assertValidationErr(t, ValidateActions([]Action{
			Build("b", BuildSpec{Cache: CacheMode("invalid")}),
		}), "invalid build.cache")

		// Helm
		assertValidationErr(t, ValidateActions([]Action{
			Helm("h", HelmSpec{Chart: "./c"}),
		}), "helm.release is required")
		assertValidationErr(t, ValidateActions([]Action{
			Helm("h", HelmSpec{Release: "app"}),
		}), "helm.chart is required")
		assertValidationErr(t, ValidateActions([]Action{
			Helm("h", HelmSpec{Release: "app", Chart: "./c", Mode: DeployMode("bogus")}),
		}), "invalid helm mode")
		assertValidationErr(t, ValidateActions([]Action{
			Helm("h", HelmSpec{Release: "app", Chart: "./c", Mode: DeployPlan, Approve: ApproveBool(true)}),
		}), "mode=plan cannot enable approve")

		// Terraform
		assertValidationErr(t, ValidateActions([]Action{
			Terraform("tf", TerraformSpec{Engine: TerraformEngine("pulumi")}),
		}), "invalid terraform.engine")
		assertValidationErr(t, ValidateActions([]Action{
			Terraform("tf", TerraformSpec{Mode: DeployMode("bogus")}),
		}), "invalid terraform mode")
		assertValidationErr(t, ValidateActions([]Action{
			Terraform("tf", TerraformSpec{Mode: DeployPlan, Approve: ApprovePrompt("ok?")}),
		}), "mode=plan cannot enable approve")
		assertValidationErr(t, ValidateActions([]Action{
			Terraform("tf", TerraformSpec{Parallelism: -2}),
		}), "terraform.parallelism")
		if err := ValidateActions([]Action{
			Terraform("tf", TerraformSpec{Mode: DeployPlan, Approve: ApproveBool(false)}),
		}); err != nil {
			t.Fatalf("DeployPlan with ApproveBool(false) should pass, got %v", err)
		}

		// Kustomize
		assertValidationErr(t, ValidateActions([]Action{
			Kustomize("k", KustomizeSpec{Mode: DeployMode("bogus")}),
		}), "invalid kustomize mode")
		assertValidationErr(t, ValidateActions([]Action{
			Kustomize("k", KustomizeSpec{Mode: DeployPlan, Approve: ApproveBool(true)}),
		}), "mode=plan cannot enable approve")

		// AI
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{}),
		}), "ai.model is required")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", Mode: AIMode("root")}),
		}), "invalid ai.mode")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", Mode: AIMode("workspace")}),
		}), "invalid ai.mode")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", MaxTokens: -1}),
		}), "ai.max_tokens")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", MaxTurns: -1}),
		}), "ai.max_turns")
		assertValidationErr(t, ValidateActions([]Action{
			AI("a", AISpec{Model: "m", MaxToolOutputBytes: -1}),
		}), "ai.max_tool_output_bytes")

		// Block, Input, Trigger
		assertValidationErr(t, ValidateActions([]Action{Block("")}), "block label is required")
		assertValidationErr(t, ValidateActions([]Action{Input("")}), "input label is required")
		ib := Input("gate")
		for i := range 26 {
			ib.Field("f_"+string(rune('a'+i)), InputSpec{Type: InputString})
		}
		assertValidationErr(t, ValidateActions([]Action{ib}), "max 25")
		assertValidationErr(t, ValidateActions([]Action{Trigger("")}), "trigger flow reference is required")
	})

	t.Run("top-level limits and notify bounds", func(t *testing.T) {
		fb := New("limits").Add(Command("ok").Run("true"))
		for i := range 26 {
			fb.Input("in_"+string(rune('a'+i)), InputSpec{Type: InputString})
		}
		assertValidationErr(t, fb.Validate(), "max 25")

		fbMeta := New("meta-limits").Add(Command("ok").Run("true"))
		for i := range 65 {
			fbMeta.ImportMetadata(strings.Repeat("a", 1)+string(rune('0'+i/10))+string(rune('0'+i%10)), MetadataImport{Flow: "enactr://x/y"})
		}
		assertValidationErr(t, fbMeta.Validate(), "max 64")

		fbNotifyCount := New("notify-count").Add(Command("ok").Run("true"))
		for range 11 {
			fbNotifyCount.Notify(NotifyRule{Channel: "slack"})
		}
		assertValidationErr(t, fbNotifyCount.Validate(), "max 10")

		fbNotifyEmptyChan := New("notify-chan").Add(Command("ok").Run("true")).Notify(NotifyRule{})
		assertValidationErr(t, fbNotifyEmptyChan.Validate(), "channel is required")

		fbNotifyTitle := New("notify-title").Add(Command("ok").Run("true")).
			Notify(NotifyRule{Channel: "slack", Title: strings.Repeat("a", 257)})
		assertValidationErr(t, fbNotifyTitle.Validate(), "exceeds 256")

		fbNotifyMsg := New("notify-msg").Add(Command("ok").Run("true")).
			Notify(NotifyRule{Channel: "slack", Message: strings.Repeat("b", 4097)})
		assertValidationErr(t, fbNotifyMsg.Validate(), "exceeds 4096")
	})
}

func TestSkipMarshalingAndExplicitFalseFlags(t *testing.T) {
	f := New("Skip and Async False").Add(
		Command("Matrix test").
			Key("matrix").
			Run("go test ./...").
			SkipBool(false).
			Matrix(MatrixConfig{
				Setup: map[string][]any{"os": {"linux", "darwin", "windows"}},
				Adjustments: []MatrixAdjustment{
					{
						With: map[string]any{"os": "windows"},
						Skip: SkipBool(true),
					},
					{
						With: map[string]any{"os": "darwin"},
						Skip: SkipReason("no mac runners"),
					},
					{
						With: map[string]any{"os": "linux"},
					},
				},
			}),
		Trigger("enactr://ops/downstream").
			Key("sync-trigger").
			Async(false),
	).Build()

	yamlBytes, err := f.ToYAML()
	if err != nil {
		t.Fatalf("ToYAML failed: %v", err)
	}
	jsonBytes, err := f.ToJSON()
	if err != nil {
		t.Fatalf("ToJSON failed: %v", err)
	}

	checkDoc := func(format string, doc map[string]any) {
		t.Helper()
		acts := doc["actions"].([]any)

		cmd := acts[0].(map[string]any)
		if skipVal, ok := cmd["skip"].(bool); !ok || skipVal != false {
			t.Fatalf("%s: command skip = %#v, want false", format, cmd["skip"])
		}
		mat := cmd["matrix"].(map[string]any)
		adjs := mat["adjustments"].([]any)

		adj0 := adjs[0].(map[string]any)
		if skipVal, ok := adj0["skip"].(bool); !ok || skipVal != true {
			t.Fatalf("%s: adjustment[0].skip = %#v, want true", format, adj0["skip"])
		}
		adj1 := adjs[1].(map[string]any)
		if skipVal, ok := adj1["skip"].(string); !ok || skipVal != "no mac runners" {
			t.Fatalf("%s: adjustment[1].skip = %#v, want \"no mac runners\"", format, adj1["skip"])
		}
		adj2 := adjs[2].(map[string]any)
		if _, exists := adj2["skip"]; exists {
			t.Fatalf("%s: adjustment[2].skip should be omitted when zero, got %#v", format, adj2["skip"])
		}

		trig := acts[1].(map[string]any)
		if asyncVal, ok := trig["async"].(bool); !ok || asyncVal != false {
			t.Fatalf("%s: trigger async = %#v, want false", format, trig["async"])
		}
	}

	var yamlDoc map[string]any
	if err := yaml.Unmarshal(yamlBytes, &yamlDoc); err != nil {
		t.Fatalf("unmarshal YAML: %v\n%s", err, string(yamlBytes))
	}
	checkDoc("YAML", yamlDoc)

	var jsonDoc map[string]any
	if err := json.Unmarshal(jsonBytes, &jsonDoc); err != nil {
		t.Fatalf("unmarshal JSON: %v\n%s", err, string(jsonBytes))
	}
	checkDoc("JSON", jsonDoc)
}

func TestPermissionsSerializationAndValidation(t *testing.T) {
	f := New("Permissions Flow").
		Permissions(PermissionsReadAll()).
		Add(
			Command("Publish").
				Key("publish").
				Permissions(PermissionsScopes(map[string]PermissionLevel{
					"contents":      PermissionWrite,
					"pull-requests": PermissionWrite,
					"issues":        PermissionNone,
				})).
				Run("echo publish"),
			Command("NoCred").
				Key("no-cred").
				Permissions(PermissionsNone()).
				Run("echo isolated"),
			Command("WriteAll").
				Key("write-all").
				Permissions(PermissionsWriteAll()).
				Run("echo write-all"),
		)

	raw, err := f.ToYAML()
	if err != nil {
		t.Fatalf("ToYAML failed: %v", err)
	}
	var doc map[string]any
	if err := yaml.Unmarshal(raw, &doc); err != nil {
		t.Fatalf("unmarshal YAML: %v\n%s", err, string(raw))
	}
	if doc["permissions"] != "read-all" {
		t.Fatalf("flow permissions = %#v, want read-all", doc["permissions"])
	}
	acts := doc["actions"].([]any)
	pubPerms := acts[0].(map[string]any)["permissions"].(map[string]any)
	if pubPerms["contents"] != "write" || pubPerms["pull-requests"] != "write" || pubPerms["issues"] != "none" {
		t.Fatalf("unexpected publish permissions: %#v", pubPerms)
	}
	nonePerms := acts[1].(map[string]any)["permissions"].(map[string]any)
	if len(nonePerms) != 0 {
		t.Fatalf("expected empty permissions map, got %#v", nonePerms)
	}
	if acts[2].(map[string]any)["permissions"] != "write-all" {
		t.Fatalf("write-all permissions = %#v", acts[2].(map[string]any)["permissions"])
	}

	for _, bad := range []Permissions{
		PermissionsScopes(map[string]PermissionLevel{"id-token": PermissionWrite}),
		PermissionsScopes(map[string]PermissionLevel{"unknown": PermissionRead}),
		PermissionsScopes(map[string]PermissionLevel{"contents": PermissionLevel("admin")}),
		PermissionsScopes(map[string]PermissionLevel{
			"pull-requests": PermissionRead,
			"pull_requests": PermissionWrite,
		}),
	} {
		if err := New("Bad").Permissions(bad).Add(Command("A").Run("true")).Validate(); err == nil {
			t.Fatalf("expected validation error for %#v", bad)
		}
	}
}
