# Enactr Python SDK (`enactr`)

Official pure-Python SDK for [Enactr](https://enactr.io) supporting Python 3.11+ with both synchronous (`EnactrClient`, `ActionContext`) and asynchronous (`AsyncEnactrClient`, `AsyncActionContext`) clients over 100% unary ConnectRPC (`httpx`, `protobuf`, `pyyaml`).

## Features

- **Control-Plane API (`enactr`)**: Full sync and async clients for `flows`, `runs` (with adaptive `wait()`), `metadata`, `secrets` (`iter_events` descending keyset pagination), and `variables`, plus Layer 0 escape hatch `client.raw`.
- **Singleflight Auth (`enactr.auth`)**: Exchanges `ENACTR_TOKEN` via `POST /auth/token` into 15-minute ES256 JWTs with proactive `T-120s` singleflight refresh, reactive 401 retry-once, mutual exclusion against `ENACTR_ACTION_TOKEN`, optional `enactr-workspace` fail-closed guard, and automatic credential redaction.
- **In-Pod Action Context (`enactr.action`)**: Direct `ENACTR_ACTION_TOKEN` bearer authentication with typed `ENACTR_*` properties, `read_event()`, `upload_actions()`, run/flow metadata helpers, and `annotate()`.
- **Zero-Network Flow Authoring (`enactr.flow`)**: Forward-only typed dataclasses for `Flow` and all 11 Enactr action types, offline structural validation (`validate()` / `validate_actions()`), and canonical YAML/JSON serialization.

## Development

```bash
cd python
./generate_proto.sh
uv sync --dev
uv run pytest
```
