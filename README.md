# Enactr SDKs

Official multi-language SDKs, public protobuf definitions, JSON Schemas, and golden YAML conformance fixtures for [Enactr](https://github.com/enactr/enactr).

## Repository Layout

- `protos/` — Public `.proto` contract (`enactr.v1` and `enactr.runtime.v1.ActionContextService`)
- `schemas/` — Canonical Draft 2020-12 JSON Schemas (`flow.v1.schema.json`, `actions.v1.schema.json`)
- `conformance/fixtures/` — Golden Flow and UploadActions YAML fixtures verified directly by every SDK's native test suite
- `python/` — Python SDK (`enactr`)
- `go/` — Go SDK (`github.com/enactr/sdk-go`)
- `typescript/` — TypeScript SDK (`@enactr/sdk`)
- `rust/` — Rust SDK (`enactr-sdk`)

## Common Commands

```sh
make proto-lint  # Lint public protos and enforce import boundaries
make proto       # Regenerate Connect/protobuf bindings for all 4 SDKs
make test        # Run zero-mock native test suites across all 4 SDKs
make coverage    # Generate coverage reports for all 4 SDKs (excluding generated code)
```

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
