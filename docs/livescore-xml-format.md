# Livescore XML Format (`VISUALXML` / `<COURT>`)

Extracted from the reverse-engineered `TTV.exe` (`0x00923788`–`0x00925ba4`) specification, scoped strictly to **Livescore `<COURT>`** payloads.

---

## 1. Singles Match (`DOUBLE="0"`)

```xml
<VISUALXML VERSION="1">
  <COURT ID="1" MATCHID="101" MATCHNR="1" SPORTID="1">
    <MATCHSTATE>1</MATCHSTATE>
    <PACKETID>42</PACKETID>
    <TOURNAMENTNAME><![CDATA[Open Championship]]></TOURNAMENTNAME>
    <TOURNAMENTCODE><![CDATA[OPEN2026]]></TOURNAMENTCODE>
    <NAME><![CDATA[Court 1]]></NAME>
    <EVENT DOUBLE="0"><![CDATA[Men's Singles]]></EVENT>
    <DRAW><![CDATA[Main Draw]]></DRAW>
    <SERVICE SECOND="0">1</SERVICE>
    <BESTOF>3</BESTOF>
    <SETFORMAT>21</SETFORMAT>
    <LASTSETFORMAT>21</LASTSETFORMAT>
    <WINNER>0</WINNER>
    <DURATION>00:24</DURATION>
    <ROUND>Quarterfinal</ROUND>
    <TEAM1 XTPID="1001">
      <COUNTRY>INA</COUNTRY>
      <NAME><![CDATA[Player A]]></NAME>
      <SEED1>1</SEED1>
    </TEAM1>
    <TEAM2 XTPID="1002">
      <COUNTRY>MAS</COUNTRY>
      <NAME><![CDATA[Player B]]></NAME>
      <SEED1>2</SEED1>
    </TEAM2>
    <SETS>
      <SET ID="1">
        <GAMES>
          <GAME ID="1">
            <SCORES><SCORE T1="21" T2="18" /></SCORES>
          </GAME>
        </GAMES>
      </SET>
    </SETS>
  </COURT>
</VISUALXML>
```

---

## 2. Doubles Match (`DOUBLE="1"`)

For doubles (`MD`, `WD`, `XD`), `<EVENT DOUBLE="1">` is set, and `<TEAM1>` / `<TEAM2>` include two players. `TTV.exe` contains two observed XML serialization variants, both supported by this bridge:

### Variant A — Nested `<PLAYER1>` / `<PLAYER2>`
```xml
<TEAM1>
  <COUNTRY>INA</COUNTRY>
  <NAME><![CDATA[Player A / Player C]]></NAME>
  <PLAYER1>
    <MEMBERID><![CDATA[1001]]></MEMBERID>
    <NAME><![CDATA[Player A]]></NAME>
    <COUNTRY>INA</COUNTRY>
  </PLAYER1>
  <PLAYER2>
    <MEMBERID><![CDATA[1003]]></MEMBERID>
    <NAME><![CDATA[Player C]]></NAME>
    <COUNTRY>INA</COUNTRY>
  </PLAYER2>
</TEAM1>
```

### Variant B — Flat `P1*` / `P2*` Tags
```xml
<TEAM2>
  <COUNTRY>JPN</COUNTRY>
  <P1FNAME>Takuro</P1FNAME>
  <P1LNAME>Hoki</P1LNAME>
  <P2FNAME>Yugo</P2FNAME>
  <P2LNAME>Kobayashi</P2LNAME>
  <P1COUNTRY>JPN</P1COUNTRY>
  <P2COUNTRY>JPN</P2COUNTRY>
  <SEED1>2</SEED1>
</TEAM2>
```
Other observed flat tags: `<P1MNAME>`, `<P2MNAME>`, `<P1XTPID>`, `<P2XTPID>`, `<SEED2>`.

---

## 3. Set / Score Variants

The parser reads `<SETS><SET ...>` nodes in order:
1. **Standard `<SCORE>` child:** Reads the last `<SCORE>` inside `<SET>` using attributes `T1` / `T2` (or fallback `A` / `B`).
2. **Direct `<SET>` attributes:** Fallback to `<SET S1="..." S2="..." />` if no `<SCORE>` child is present.

---

## 4. Empty / Idle Court

*(Inferred from `TTV.exe` schema tags `<Courts>`, `<MATCHSTATE>`, and `MATCHID`.)*

When no match is active, the server either returns:
- An empty `<Courts />` / `<VISUALXML />` element, **or**
- A `<COURT>` node with `MATCHID="0"`, `<MATCHSTATE>0</MATCHSTATE>`, and empty `<TEAM1>`, `<TEAM2>`, and `<SETS />`.

In this bridge:
- `GET /data?court=all` returns **all** `<COURT>` nodes (including idle courts).
- `GET /data?court=<id>` and `GET /ws?court=<id>` return `[]` when the requested court is idle or missing.
