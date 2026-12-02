# Tournament Software Broadcast Bridge

> [!WARNING]
> **Not Tested Yet:** This project has **not been tested yet** in a live environment or against a real `VISUALXML` scoreboard server. Use at your own risk.

A lightweight, single-binary Rust bridge that polls a `VISUALXML` scoreboard TCP server (e.g., Tournament Planner Livescore) and serves:

- **vMix Data Source JSON API** (`GET /data?court=all`, `GET /data?court=<id>`) with strictly flat JSON arrays.
- **Passive WebSocket Broadcast** (`GET /ws`, optional `?court=<id|all>`) pushing updates only when court state changes.
- **BWF-Style Broadcast Score Overlay** (`GET /court/<court_id>`) with a transparent background for vMix/OBS Browser Input, automatically hidden when no match is active.

Designed for local network (LAN) tournament setups (≤ 20 concurrent clients).

---

## Quick Start (End User)

1. Place the compiled executable (`vmix-tournament-software-bridge` on macOS/Linux or `vmix-tournament-software-bridge.exe` on Windows) in a folder.
2. Copy `config.toml.example` to `config.toml` in the **same folder** and edit it as needed:

   ```toml
   [scoreboard]
   host = "127.0.0.1"
   port = 13334
   poll_interval_ms = 800

   [http]
   host = "0.0.0.0"
   port = 9000
   ```

3. Double-click the executable (or run `./vmix-tournament-software-bridge` from a terminal).
   - You can also pass a custom config path: `--config /path/to/config.toml`
   - Or override any setting via environment variables prefixed with `VMIX_BRIDGE_`, e.g.:
     `VMIX_BRIDGE_SCOREBOARD__HOST=192.168.1.10 VMIX_BRIDGE_HTTP__PORT=9090 ./vmix-tournament-software-bridge`

---

## Endpoints

| Endpoint           | Method      | Description                                                                                                    |
| ------------------ | ----------- | -------------------------------------------------------------------------------------------------------------- |
| `/data?court=all`  | `GET`       | JSON array of **all** courts (including idle courts). Returns `[]` if no courts exist.                         |
| `/data?court=<id>` | `GET`       | JSON array with 1 flat court object if court `<id>` has an active match, otherwise `[]`.                       |
| `/ws`              | `WebSocket` | Passive listener (optional `?court=<id\|all>`, default `all`). Sends initial snapshot on connect, then pushes JSON array whenever state changes. |
| `/court/<id>`      | `GET`       | BWF-style transparent broadcast score overlay for court `<id>` (auto-updates via WebSocket, hidden when idle). |
| `/health`          | `GET`       | JSON health & scoreboard connection status.                                                                    |

---

## Documentation

- **[Livescore Protocol (`docs/livescore-protocol.md`)](./docs/livescore-protocol.md)** — `VISUALXML` TCP wire framing (4-byte big-endian length prefix), `REGISTER`, and `UPDATESCOREBOARD` handshake/polling specification.
- **[Livescore XML Format (`docs/livescore-xml-format.md`)](./docs/livescore-xml-format.md)** — `VISUALXML` `<COURT>` schemas for Singles, Doubles (Variant A & B), set scores, and idle courts.
- **[Data Dictionary (`docs/data-dictionary.md`)](./docs/data-dictionary.md)** — Complete field-by-field mapping from `VISUALXML` tags/attributes to flat `VmixCourtRow` JSON fields and `/health` status.

---

## Production Build Instructions

### macOS (Apple Silicon / Intel)

Ensure Rust is installed (`rustup`):

```bash
# Build optimized release binary for current macOS architecture
cargo build --release

# Output binary:
# target/release/vmix-tournament-software-bridge
```

### Windows x64 (`vmix-tournament-software-bridge.exe`)

#### Option A: Native build on Windows

Install Rust via [rustup-init.exe](https://rustup.rs/), then run in PowerShell / CMD:

```powershell
cargo build --release

# Output binary:
# target\release\vmix-tournament-software-bridge.exe
```

#### Option B: Cross-compile from macOS to Windows x64 (GNU toolchain)

Because this project uses **100% pure Rust** crates (zero OpenSSL/C dependencies), you can cross-compile from macOS:

```bash
# 1. Install MinGW linker (one-time)
brew install mingw-w64

# 2. Add Windows target (one-time)
rustup target add x86_64-pc-windows-gnu

# 3. Build Windows .exe
cargo build --release --target x86_64-pc-windows-gnu

# Output binary:
# target/x86_64-pc-windows-gnu/release/vmix-tournament-software-bridge.exe
```

### Linux x64

```bash
cargo build --release

# Output binary:
# target/release/vmix-tournament-software-bridge
```

---

## Development & Verification

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
