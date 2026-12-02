# Livescore Client Protocol (`VISUALXML`)

Extracted from the reverse-engineered `TTV.exe` (`TVisualXml` / `VISUALXML` subsystem) documentation, scoped strictly to the **Livescore** protocol used by `vmix-tournament-software-bridge`.

---

## 1. Transport & Wire Framing

- **Transport:** TCP (IPv4)
- **Default Scoreboard Server:** `127.0.0.1:13334` (configurable via `config.toml` or `VMIX_BRIDGE_SCOREBOARD__*`)
- **Wire Framing:**
  1. **Length Prefix (4 bytes):** Signed/unsigned 32-bit **big-endian** integer `N` (`int32be`).
  2. **Payload (`N` bytes):** UTF-8 `VISUALXML` document (uncompressed).

```text
Bridge (Client)                              Scoreboard Server (:13334)
      |                                                |
      |--- TCP Connect ------------------------------->|
      |--- [4B BE Length N][REGISTER XML] ------------>|
      |<-- [4B BE Length M][<REPLY Result Code/>] -----|
      |--- TCP Close --------------------------------->|
      |                                                |
      |   (Every poll_interval_ms, e.g. 800ms)         |
      |--- TCP Connect ------------------------------->|
      |--- [4B BE Length N][UPDATESCOREBOARD XML] ---->|
      |<-- [4B BE Length M][<COURT ...>...</COURT>] ---|
      |--- TCP Close --------------------------------->|
```

---

## 2. Client Actions (`Action`)

`VISUALXML` supports the following `ClientAction` commands observed in `TTV.exe`:

| Action | Direction | Purpose |
|---|---|---|
| `REGISTER` | Client → Server | Registers the display/bridge client; server replies with `<REPLY Result="..." Code="..." />`. |
| `UNREGISTER` | Client → Server | Unregisters the display client. |
| `IDREQUEST` | Client → Server | Requests client/court identifier. |
| `UPDATESCOREBOARD` | Client → Server | Requests live scoreboard state (`<COURT ...>` nodes) using the assigned `Code`. |
| `SETCOURTSTATE` | Client → Server | Updates court state (`CourtCode`, `CourtState`). |
| `SENDPOWERSTATUS` | Client → Server | Reports power/display status. |

---

## 3. Packets Used by This Bridge

### 3.1 `REGISTER`
Sent once on startup (and retried after connection failures unless `skip_register = true`):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<VISUALXML VERSION="1">
  <Header><Version>1</Version><Action>REGISTER</Action></Header>
  <Client><Name>Tournament TV</Name><TypeID>1</TypeID><SubTypeID>0</SubTypeID><Port>13333</Port><SportID>1</SportID></Client>
</VISUALXML>
```

Expected server reply:
```xml
<?xml version="1.0"?>
<VISUALXML>
  <REPLY Result="OK" Code="42" />
</VISUALXML>
```

### 3.2 `UPDATESCOREBOARD`
Sent periodically every `poll_interval_ms` (default `800ms`) with the `Code` returned by `REGISTER`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<VISUALXML VERSION="1">
  <Header><Version>1</Version><Action>UPDATESCOREBOARD</Action></Header>
  <Client><Code>42</Code></Client>
</VISUALXML>
```
