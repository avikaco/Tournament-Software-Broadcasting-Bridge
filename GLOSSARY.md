# Domain Glossary

## VISUALXML
The XML-over-TCP protocol used by Tournament Planner / Tournament TV Livescore servers. Packets are framed with a **4-byte big-endian signed/unsigned integer length prefix** followed by a UTF-8 XML payload.

## Handshake (`REGISTER` / `UPDATESCOREBOARD`)
- **`REGISTER`**: Initial client action sent to the scoreboard server to obtain a session `Code` in `<REPLY Result="..." Code="..." />`.
- **`UPDATESCOREBOARD`**: Periodic polling action requesting current `<COURT>` states using the assigned `Code`.

## Court
A physical playing court (`<COURT ID="..." MATCHID="..." MATCHNR="...">`).
- **Active Court**: A court with a non-zero `match_id`, `match_state != 0`, and at least one non-empty team name (`team1_name` or `team2_name`).
- **Idle Court**: A court with no ongoing match (`match_id == "0"`, `match_state == 0`, or empty team names). Returned in `court=all` queries, but omitted (returns `[]`) on specific `court=<id>` queries and hidden on `/court/<id>` overlays.

## Match Variants
- **Singles (`DOUBLE="0"`)**: One player per team (`<TEAM1>`, `<TEAM2>`).
- **Doubles (`DOUBLE="1"`)**: Two players per team, serialized in `VISUALXML` either as nested `<PLAYER1>/<PLAYER2>` tags (**Variant A**) or flat `<P1FNAME>/<P1LNAME>/<P2FNAME>/<P2LNAME>` tags (**Variant B**).

## vMix Flat Row (`VmixCourtRow`)
A single JSON object representing one court, where all fields are top-level primitives (no nested objects or arrays) so vMix Data Sources map each key directly to a column.
