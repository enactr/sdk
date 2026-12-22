## Layout

- `protos/`: Canonical public `.proto` files (`enactr.v1` unary control-plane RPCs and `enactr.runtime.v1.ActionContextService`) plus standalone `buf.yaml`. Nothing from `enactr.internal.*` or internal runtime execution-plane protos may be added here.
- `schemas/`: Canonical Draft 2020-12 JSON Schemas (`flow.v1.schema.json`, `actions.v1.schema.json`) exported from `enactr/enactr`.
- `conformance/`: Shared cross-language golden YAML fixtures (`conformance/fixtures/{flows,actions}/*.yaml`) verified directly by each SDK's native test suite.
- `python/`: Official Python SDK (`enactr`).
- `go/`: Official Go SDK (`github.com/enactr/sdk-go` / Go module).
- `typescript/`: Official TypeScript SDK (`@enactr/sdk`).
- `rust/`: Official Rust SDK (`enactr-sdk`).

## Engineering Conventions

- **Generated code**: Never hand-edit generated protobuf/Connect bindings. Update `protos/` and re-run each SDK's codegen.
- **Public surface boundary**: Keep SDKs strictly scoped to public unary control-plane RPCs, in-pod `ActionContext`, and forward-only Flow authoring. Do not add Console-only/internal services, `from_yaml()` parsers, or streaming log clients.
- **Server-owned semantic validation**: Keep offline flow validation (`validate()` / `ValidateActions()`) limited to pure structural DAG checks (non-empty actions, unique action keys, and valid, acyclic `depends_on` references). Do not add duplicated semantic allowlists, field-level value rules, or numeric/size caps in the SDKs—the Enactr API validates submitted definitions as the single source of truth so SDKs stay drift-free and forward-compatible.
- **Secret redaction**: Never expose raw API tokens, ES256 JWTs, action tokens, or secret values in `Debug`/`Display`/`String`/`__repr__`, logs, or error messages.
- **Idempotent-only retries**: Only `POST /auth/token` and explicitly read-only unary RPCs may be retried automatically; mutations must never be auto-retried.

## Verification

Before committing or opening a PR:

1. Self-review `git diff --stat` and check for cross-language drift, boundary leaks, and error/redaction edge cases.
2. Run unit/type tests for each modified SDK (or `make test` / `make coverage`):
   - Go: `cd go && CGO_ENABLED=0 go vet ./... && CGO_ENABLED=0 go test -count=1 ./... && go test -race -count=1 ./...`
   - TypeScript: `cd typescript && bun run typecheck && bun run build && bun run test`
   - Python: `uv run --directory python pytest`
   - Rust: `cargo test --manifest-path rust/Cargo.toml --all-features`
3. Lint public protos: `make proto-lint`

## Testing

- Tests must verify public contracts, wire behavior, error mapping, redaction, and schema conformance rather than static source layout.
- Every test must earn its place; avoid redundant single-assertion tests.

## Commit messages

Use the project commit format:

`<type>(<scope>): <imperative summary>`

Examples:

- `feat(go): add adaptive retry jitter`
- `fix(typescript): redact action token in error output`
- `docs(readme): document conformance runner`

Use common types (`feat`, `fix`, `docs`, `test`, `refactor`, `chore`). Keep the summary short, imperative, lowercase after the prefix, and without a trailing period. If there is no clear scope, use `<type>: <summary>`.

## Branch names

Use the project branch format:

`<type>/<kebab-summary>`

Examples:

- `feat/go-adaptive-retry-jitter`
- `fix/ts-redact-action-token`
- `docs/conformance-runner`

## Pull requests

Use `.github/pull_request_template.md` when creating or editing pull request descriptions. Keep all template headings intact (`Summary`, `Risks`, `Issue`, `Checklist`) and mark only checklist items that are actually satisfied.
