# Enactr SDKs

Official multi-language SDKs, public protobuf definitions, JSON Schemas, and cross-language conformance suite for [Enactr](https://github.com/enactr/enactr).

## Repository Layout

- `protos/` — Public `.proto` contract (`enactr.v1` and `enactr.runtime.v1.ActionContextService`)
- `schemas/` — Canonical Draft 2020-12 JSON Schemas (`flow.v1.schema.json`, `actions.v1.schema.json`)
- `conformance/` — Cross-language protocol and YAML emission conformance suite (`./conformance/run.sh`)
- `python/` — Python SDK (`enactr`)
- `go/` — Go SDK
- `typescript/` — TypeScript SDK (`@enactr/sdk`)
- `rust/` — Rust SDK (`enactr-sdk`)

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
