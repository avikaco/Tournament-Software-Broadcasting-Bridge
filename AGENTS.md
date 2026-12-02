# AGENTS.md — Coding Agent Guidelines

## Project Purpose
Pure-Rust bridge polling a `VISUALXML` TCP scoreboard server and serving:
1. Flat JSON arrays for vMix Data Sources (`GET /data?court=all`, `GET /data?court=<id>`).
2. Passive WebSocket state broadcasts (`GET /ws` with optional `?court=<id|all>`).
3. A BWF-style HTML broadcast score overlay (`GET /court/<court_id>`).

## Architecture Rules
- **Pure Rust only**: Never add dependencies that require OpenSSL, C toolchains, or OS-specific native libraries. Cross-compilation to Windows x64 from macOS/Linux must remain frictionless.
- **Flat vMix JSON invariant**: `VmixCourtRow` MUST remain strictly flat (primitive fields only: `String`, `u16`, `u8`, `bool`). Never introduce nested structs or arrays inside `VmixCourtRow`.
- **Array root invariant**: `/data` and `/ws` payloads MUST always serialize as a JSON array (`[...]`), never a root object (`{...}`).
- **Court filtering invariant**:
  - `court=all` returns **all** courts reported by the scoreboard server (including idle courts).
  - `court=<id>` returns `[court]` only if that court exists **and** `is_active()` is true; otherwise returns `[]`.
- **No hardcoded runtime config**: All server hosts, ports, and intervals must flow through `AppConfig` (`config.toml`, env vars, or CLI flags).
- **Zero `unsafe` code**: `[lints.rust] unsafe_code = "forbid"` is enforced in `Cargo.toml`.

## Module Map
- `src/config.rs` — TOML + `.env` + `VMIX_BRIDGE_*` env + CLI `--config` loader.
- `src/model.rs` — `VmixCourtRow`, `HealthStatus`, `CourtQuery`, and `is_active()`.
- `src/xml_parser.rs` — `VISUALXML` packet builder (`REGISTER`, `UPDATESCOREBOARD`) and `roxmltree` parser (Singles & Doubles Variant A/B).
- `src/poller.rs` — Resilient TCP poller with 4-byte big-endian framing, backoff, `watch` snapshot, and change-only `broadcast`.
- `src/server.rs` — Axum handlers (`/data`, `/ws`, `/court/{id}`, `/health`) and embedded HTML overlay.
- `src/lib.rs` — Router & `AppState` assembly (used by both `main.rs` and `tests/integration_test.rs`).

## Verification Commands
Run all three before finishing any change:
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
