# Data Dictionary

This document defines every field exposed by `vmix-tournament-software-bridge` in its HTTP JSON (`/data`), WebSocket (`/ws`), and Health (`/health`) payloads, along with its exact `VISUALXML` source mapping.

---

## 1. `VmixCourtRow` (Flat vMix JSON Array Element)

Both `/data` and `/ws` always return a **JSON array** (`[...]`) of `VmixCourtRow` objects. Every field is a top-level primitive (no nested objects or arrays) so vMix Data Sources map each key directly to a column.

### 1.1 Court & Match Metadata

| Field | JSON Type | Default | `VISUALXML` Source | Description |
|---|---|---|---|---|
| `court_id` | `string` | `""` | `<COURT ID="...">` | Unique court identifier (e.g. `"1"`, `"2"`). |
| `court_name` | `string` | `""` | `<COURT><NAME>` | Display name of the court (e.g. `"Court 1"`). |
| `match_id` | `string` | `""` | `<COURT MATCHID="...">` | Match identifier; `"0"` or `""` indicates no active match. |
| `match_nr` | `string` | `""` | `<COURT MATCHNR="...">` | Match number within the tournament/order of play. |
| `tournament_name` | `string` | `""` | `<COURT><TOURNAMENTNAME>` | Tournament title. |
| `event` | `string` | `""` | `<COURT><EVENT>` | Event category name (e.g. `"Men's Singles"`). |
| `round` | `string` | `""` | `<COURT><ROUND>` | Round name (e.g. `"Quarterfinal"`, `"Final"`). |
| `draw` | `string` | `""` | `<COURT><DRAW>` | Draw name (e.g. `"Main Draw"`). |
| `is_double` | `boolean` | `false` | `<EVENT DOUBLE="1">` | `true` for doubles (`DOUBLE="1"`), `false` for singles. |
| `match_state` | `number` (`u16`) | `0` | `<COURT><MATCHSTATE>` | Numeric match state; `0` indicates idle/no active match. |
| `duration` | `string` | `""` | `<COURT><DURATION>` | Elapsed match duration string (e.g. `"00:24"`). |
| `winner` | `number` (`u16`) | `0` | `<COURT><WINNER>` | `0` = in progress/none, `1` = Team 1 won, `2` = Team 2 won. |

### 1.2 Team 1 & Team 2 Fields

| Field | JSON Type | Default | `VISUALXML` Source | Description |
|---|---|---|---|---|
| `team1_name` | `string` | `""` | `<TEAM1><NAME>` (fallback: `p1 / p2`) | Full display name for Team 1. |
| `team1_country` | `string` | `""` | `<TEAM1><COUNTRY>` | 3-letter country/club code (e.g. `"INA"`). |
| `team1_seed` | `string` | `""` | `<TEAM1><SEED1>` | Seeding number/label for Team 1. |
| `team1_player1_name` | `string` | `""` | `<PLAYER1><NAME>` or `<P1FNAME> <P1LNAME>` (fallback: `team1_name`) | Player 1 name on Team 1. |
| `team1_player2_name` | `string` | `""` | `<PLAYER2><NAME>` or `<P2FNAME> <P2LNAME>` | Player 2 name on Team 1 (`""` when `is_double == false`). |
| `team2_name` | `string` | `""` | `<TEAM2><NAME>` (fallback: `p1 / p2`) | Full display name for Team 2. |
| `team2_country` | `string` | `""` | `<TEAM2><COUNTRY>` | 3-letter country/club code (e.g. `"MAS"`). |
| `team2_seed` | `string` | `""` | `<TEAM2><SEED1>` | Seeding number/label for Team 2. |
| `team2_player1_name` | `string` | `""` | `<PLAYER1><NAME>` or `<P1FNAME> <P1LNAME>` (fallback: `team2_name`) | Player 1 name on Team 2. |
| `team2_player2_name` | `string` | `""` | `<PLAYER2><NAME>` or `<P2FNAME> <P2LNAME>` | Player 2 name on Team 2 (`""` when `is_double == false`). |

### 1.3 Service & Score Fields

| Field | JSON Type | Default | `VISUALXML` Source / Derivation | Description |
|---|---|---|---|---|
| `service` | `number` (`u16`) | `0` | `<COURT><SERVICE>` | Raw service value (`0` = none, `1` = Team 1, `2` = Team 2). |
| `team1_serving` | `boolean` | `false` | Derived (`service == 1`) | `true` when Team 1 is serving. |
| `team2_serving` | `boolean` | `false` | Derived (`service == 2`) | `true` when Team 2 is serving. |
| `set1_t1` | `number` (`u16`) | `0` | `<SET>` index `0` (`T1` / `A` / `S1`) | Team 1 points in Set 1. |
| `set1_t2` | `number` (`u16`) | `0` | `<SET>` index `0` (`T2` / `B` / `S2`) | Team 2 points in Set 1. |
| `set2_t1` | `number` (`u16`) | `0` | `<SET>` index `1` (`T1` / `A` / `S1`) | Team 1 points in Set 2. |
| `set2_t2` | `number` (`u16`) | `0` | `<SET>` index `1` (`T2` / `B` / `S2`) | Team 2 points in Set 2. |
| `set3_t1` | `number` (`u16`) | `0` | `<SET>` index `2` (`T1` / `A` / `S1`) | Team 1 points in Set 3. |
| `set3_t2` | `number` (`u16`) | `0` | `<SET>` index `2` (`T2` / `B` / `S2`) | Team 2 points in Set 3. |
| `current_set_t1` | `number` (`u16`) | `0` | Last `<SET>` score for Team 1 | Team 1 points in the active/latest set. |
| `current_set_t2` | `number` (`u16`) | `0` | Last `<SET>` score for Team 2 | Team 2 points in the active/latest set. |
| `sets_won_t1` | `number` (`u16`) | `0` | Count of completed sets where `t1 > t2` | Number of sets won by Team 1. |
| `sets_won_t2` | `number` (`u16`) | `0` | Count of completed sets where `t2 > t1` | Number of sets won by Team 2. |

> **Active Court Rule (`is_active`):** A court is considered **active** when `match_id != ""` and `match_id != "0"` and `match_state != 0` and (`team1_name != ""` or `team2_name != ""`).

---

## 2. `HealthStatus` (`GET /health`)

| Field | JSON Type | Description |
|---|---|---|
| `status` | `string` | `"starting"`, `"ok"`, or `"degraded"`. |
| `scoreboard_connected` | `boolean` | `true` when the latest poll succeeded. |
| `consecutive_failures` | `number` (`u32`) | Consecutive failed poll attempts since last success. |
| `current_poll_interval_ms` | `number` (`u64`) | Active polling interval in milliseconds (reflects backoff). |
| `court_count` | `number` (`usize`) | Total number of `<COURT>` entries in memory. |
| `active_court_count` | `number` (`usize`) | Number of courts currently matching `is_active()`. |
