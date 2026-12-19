.PHONY: proto proto-lint test test-go test-typescript test-python test-rust coverage

BUF ?= buf
BUN ?= bun
CARGO ?= cargo

proto-lint: ## Build and lint public protos and enforce zero internal/runtime leaks
	$(BUF) build protos
	$(BUF) lint protos
	@if grep -rnE '^import "enactr/(runtime|internal)/' protos/enactr/v1; then \
		echo "enactr.v1 protos must not import runtime or internal protos"; exit 1; fi
	@if grep -rnE '^import "enactr/(runtime|internal)/' protos/enactr/runtime/v1/action_context.proto; then \
		echo "action_context.proto must not import internal runtime or internal protos"; exit 1; fi

proto: ## Regenerate Connect/protobuf bindings for all 4 SDKs from protos/
	cd go && $(BUF) generate
	cd typescript && $(BUN) run proto
	./python/generate_proto.sh
	cd rust && $(BUF) generate ../protos --template buf.gen.yaml

test-go: ## Vet and test the Go SDK (including race detector)
	cd go && CGO_ENABLED=0 go vet ./... && CGO_ENABLED=0 go test -count=1 ./... && go test -race -count=1 ./...

test-typescript: ## Typecheck, build, and test the TypeScript SDK
	cd typescript && $(BUN) run typecheck && $(BUN) run build && $(BUN) run test

test-python: ## Run Python SDK pytest suite
	uv run --directory python pytest -q

test-rust: ## Format-check, clippy, feature-check, and test the Rust SDK
	$(CARGO) fmt --manifest-path rust/Cargo.toml -- --check
	$(CARGO) check --manifest-path rust/Cargo.toml --no-default-features --features flow
	$(CARGO) clippy --manifest-path rust/Cargo.toml --all-targets --all-features -- -D warnings
	$(CARGO) test --manifest-path rust/Cargo.toml --all-features

test: proto-lint test-go test-typescript test-python test-rust ## Run all SDK test suites

coverage: ## Generate code coverage reports for all 4 SDKs (excluding generated proto bindings)
	@echo "==> Go SDK coverage"
	cd go && CGO_ENABLED=0 go test -count=1 -covermode=atomic -coverpkg=./,./actionctx,./flow,./internal/wire -coverprofile=coverage.out ./... && go tool cover -func=coverage.out | tail -n 1 && rm -f coverage.out
	@echo "==> TypeScript SDK coverage"
	cd typescript && $(BUN) run test:coverage
	@echo "==> Python SDK coverage"
	uv run --directory python pytest --cov=enactr --cov-report=term-missing -q
	@echo "==> Rust SDK coverage"
	$(CARGO) llvm-cov --manifest-path rust/Cargo.toml --all-features --ignore-filename-regex 'src/generated/' --summary-only
