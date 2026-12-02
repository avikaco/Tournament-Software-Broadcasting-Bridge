use roxmltree::{Document, Node};
use thiserror::Error;

use crate::model::VmixCourtRow;

#[derive(Debug, Error)]
pub enum XmlParseError {
    #[error("invalid XML from scoreboard server: {0}")]
    Malformed(#[from] roxmltree::Error),
}

/// Parsed result of a `VISUALXML` response packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedVisualXml {
    pub reply_result: String,
    pub code: String,
    pub courts: Vec<VmixCourtRow>,
}

/// Builds a `VISUALXML` `REGISTER` request packet.
pub fn build_register_xml(client_name: &str, client_port: u16) -> String {
    let escaped_name = escape_xml_text(client_name);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <VISUALXML VERSION=\"1\">\n\
           <Header><Version>1</Version><Action>REGISTER</Action></Header>\n\
           <Client><Name>{escaped_name}</Name><TypeID>1</TypeID><SubTypeID>0</SubTypeID><Port>{client_port}</Port><SportID>1</SportID></Client>\n\
         </VISUALXML>"
    )
}

/// Builds a `VISUALXML` `UPDATESCOREBOARD` request packet.
pub fn build_update_scoreboard_xml(client_code: &str) -> String {
    let client_block = if client_code.is_empty() {
        String::new()
    } else {
        let escaped_code = escape_xml_text(client_code);
        format!("\n  <Client><Code>{escaped_code}</Code></Client>")
    };

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <VISUALXML VERSION=\"1\">\n\
           <Header><Version>1</Version><Action>UPDATESCOREBOARD</Action></Header>{client_block}\n\
         </VISUALXML>"
    )
}

/// Parses a `VISUALXML` response into reply metadata and flat `VmixCourtRow` items.
pub fn parse_visual_xml(xml: &str) -> Result<ParsedVisualXml, XmlParseError> {
    let doc = Document::parse(xml)?;

    let reply_node = find_first_tag(&doc.root(), "REPLY");
    let reply_result = reply_node
        .and_then(|n| attr_ci(n, "Result"))
        .or_else(|| find_first_tag(&doc.root(), "Result").map(|n| text_content(n)))
        .unwrap_or_default();
    let code = reply_node
        .and_then(|n| attr_ci(n, "Code"))
        .unwrap_or_default();

    let courts = doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("COURT"))
        .map(parse_court_node)
        .collect();

    Ok(ParsedVisualXml {
        reply_result,
        code,
        courts,
    })
}

fn parse_court_node(court: Node<'_, '_>) -> VmixCourtRow {
    let court_id = attr_ci(court, "ID").unwrap_or_default();
    let match_id = attr_ci(court, "MATCHID").unwrap_or_default();
    let match_nr = attr_ci(court, "MATCHNR").unwrap_or_default();

    let event_node = child_ci(court, "EVENT");
    let is_double = event_node
        .and_then(|n| attr_ci(n, "DOUBLE"))
        .is_some_and(|v| v == "1");
    let event = event_node.map(text_content).unwrap_or_default();

    let team1 = child_ci(court, "TEAM1")
        .map(parse_team_node)
        .unwrap_or_default();
    let team2 = child_ci(court, "TEAM2")
        .map(parse_team_node)
        .unwrap_or_default();

    let sets = parse_sets(court);
    let service = child_text(court, "SERVICE").parse::<u16>().unwrap_or(0);
    let match_state = child_text(court, "MATCHSTATE").parse::<u16>().unwrap_or(0);
    let winner = child_text(court, "WINNER").parse::<u16>().unwrap_or(0);

    let s1 = sets.first().copied().unwrap_or((0, 0));
    let s2 = sets.get(1).copied().unwrap_or((0, 0));
    let s3 = sets.get(2).copied().unwrap_or((0, 0));
    let current = sets.last().copied().unwrap_or((0, 0));

    let (mut sets_won_t1, mut sets_won_t2) = (0_u16, 0_u16);
    for (idx, (t1, t2)) in sets.iter().enumerate() {
        let is_finished_set = idx + 1 < sets.len() || winner > 0;
        if is_finished_set {
            if t1 > t2 {
                sets_won_t1 += 1;
            } else if t2 > t1 {
                sets_won_t2 += 1;
            }
        }
    }

    VmixCourtRow {
        court_id,
        court_name: child_text(court, "NAME"),
        match_id,
        match_nr,
        tournament_name: child_text(court, "TOURNAMENTNAME"),
        event,
        round: child_text(court, "ROUND"),
        draw: child_text(court, "DRAW"),
        is_double,
        match_state,
        duration: child_text(court, "DURATION"),
        winner,
        team1_name: team1.name,
        team1_country: team1.country,
        team1_seed: team1.seed,
        team1_player1_name: team1.p1_name,
        team1_player2_name: if is_double {
            team1.p2_name
        } else {
            String::new()
        },
        team2_name: team2.name,
        team2_country: team2.country,
        team2_seed: team2.seed,
        team2_player1_name: team2.p1_name,
        team2_player2_name: if is_double {
            team2.p2_name
        } else {
            String::new()
        },
        service,
        team1_serving: service == 1,
        team2_serving: service == 2,
        set1_t1: s1.0,
        set1_t2: s1.1,
        set2_t1: s2.0,
        set2_t2: s2.1,
        set3_t1: s3.0,
        set3_t2: s3.1,
        current_set_t1: current.0,
        current_set_t2: current.1,
        sets_won_t1,
        sets_won_t2,
    }
}

#[derive(Default)]
struct ParsedTeam {
    name: String,
    country: String,
    seed: String,
    p1_name: String,
    p2_name: String,
}

fn parse_team_node(team: Node<'_, '_>) -> ParsedTeam {
    let country = child_text(team, "COUNTRY");
    let seed = child_text(team, "SEED1");

    // Variant A: <PLAYER1><NAME>...</NAME></PLAYER1><PLAYER2><NAME>...</NAME></PLAYER2>
    let mut p1_name = child_ci(team, "PLAYER1")
        .map(|n| child_text(n, "NAME"))
        .unwrap_or_default();
    let mut p2_name = child_ci(team, "PLAYER2")
        .map(|n| child_text(n, "NAME"))
        .unwrap_or_default();

    // Variant B: <P1FNAME>/<P1LNAME>, <P2FNAME>/<P2LNAME>
    if p1_name.is_empty() {
        p1_name = join_non_empty(
            &[child_text(team, "P1FNAME"), child_text(team, "P1LNAME")],
            " ",
        );
    }
    if p2_name.is_empty() {
        p2_name = join_non_empty(
            &[child_text(team, "P2FNAME"), child_text(team, "P2LNAME")],
            " ",
        );
    }

    // Direct child <NAME> of <TEAM1>/<TEAM2> (never descends into <PLAYER1>/<PLAYER2>)
    let mut name = child_text(team, "NAME");
    if name.is_empty() {
        name = join_non_empty(&[p1_name.clone(), p2_name.clone()], " / ");
    }
    if p1_name.is_empty() && !name.is_empty() {
        p1_name.clone_from(&name);
    }

    ParsedTeam {
        name,
        country,
        seed,
        p1_name,
        p2_name,
    }
}

fn parse_sets(court: Node<'_, '_>) -> Vec<(u16, u16)> {
    let mut sets = Vec::new();
    for set_node in court
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("SET"))
    {
        let scores: Vec<Node<'_, '_>> = set_node
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("SCORE"))
            .collect();

        if let Some(&last_score) = scores.last() {
            let t1 = attr_ci(last_score, "T1")
                .or_else(|| attr_ci(last_score, "A"))
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            let t2 = attr_ci(last_score, "T2")
                .or_else(|| attr_ci(last_score, "B"))
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            sets.push((t1, t2));
        } else {
            let s1 = attr_ci(set_node, "S1")
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            let s2 = attr_ci(set_node, "S2")
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            sets.push((s1, s2));
        }
    }
    sets
}

fn find_first_tag<'a, 'input>(root: &Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    root.descendants()
        .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(tag))
}

fn child_ci<'a, 'input>(parent: Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    parent
        .children()
        .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case(tag))
}

fn child_text(parent: Node<'_, '_>, tag: &str) -> String {
    child_ci(parent, tag).map(text_content).unwrap_or_default()
}

fn attr_ci(node: Node<'_, '_>, name: &str) -> Option<String> {
    node.attributes()
        .find(|a| a.name().eq_ignore_ascii_case(name))
        .map(|a| a.value().trim().to_owned())
}

fn text_content(node: Node<'_, '_>) -> String {
    node.children()
        .filter(roxmltree::Node::is_text)
        .filter_map(|n| n.text())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn join_non_empty(parts: &[String], sep: &str) -> String {
    parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

fn escape_xml_text(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_singles_visual_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <VISUALXML VERSION="1">
          <REPLY Result="OK" Code="42" />
          <COURT ID="1" MATCHID="101" MATCHNR="5" SPORTID="1">
            <MATCHSTATE>1</MATCHSTATE>
            <TOURNAMENTNAME><![CDATA[Open Championship]]></TOURNAMENTNAME>
            <NAME><![CDATA[Court 1]]></NAME>
            <EVENT DOUBLE="0"><![CDATA[Men's Singles]]></EVENT>
            <DRAW><![CDATA[Main Draw]]></DRAW>
            <ROUND>Quarterfinal</ROUND>
            <SERVICE>1</SERVICE>
            <WINNER>0</WINNER>
            <DURATION>00:24</DURATION>
            <TEAM1>
              <COUNTRY>INA</COUNTRY>
              <NAME><![CDATA[Player A]]></NAME>
              <SEED1>1</SEED1>
            </TEAM1>
            <TEAM2>
              <COUNTRY>MAS</COUNTRY>
              <NAME><![CDATA[Player B]]></NAME>
              <SEED1>2</SEED1>
            </TEAM2>
            <SETS>
              <SET ID="1"><GAMES><GAME ID="1"><SCORES><SCORE T1="21" T2="18" /></SCORES></GAME></GAMES></SET>
              <SET ID="2"><GAMES><GAME ID="1"><SCORES><SCORE T1="14" T2="12" /></SCORES></GAME></GAMES></SET>
            </SETS>
          </COURT>
        </VISUALXML>"#;

        let parsed = parse_visual_xml(xml).expect("parse singles xml");
        assert_eq!(parsed.reply_result, "OK");
        assert_eq!(parsed.code, "42");
        assert_eq!(parsed.courts.len(), 1);

        let c = &parsed.courts[0];
        assert!(c.is_active());
        assert!(!c.is_double);
        assert_eq!(c.team1_player1_name, "Player A");
        assert_eq!(c.team1_player2_name, "");
        assert_eq!(c.set1_t1, 21);
        assert_eq!(c.set1_t2, 18);
        assert_eq!(c.set2_t1, 14);
        assert_eq!(c.set2_t2, 12);
        assert_eq!(c.current_set_t1, 14);
        assert_eq!(c.current_set_t2, 12);
        assert_eq!(c.sets_won_t1, 1);
        assert_eq!(c.sets_won_t2, 0);
        assert!(c.team1_serving);
        assert!(!c.team2_serving);
    }

    #[test]
    fn parses_doubles_variant_a_and_b() {
        let xml = r#"<VISUALXML VERSION="1">
          <COURT ID="2" MATCHID="202" MATCHNR="2">
            <MATCHSTATE>1</MATCHSTATE>
            <NAME>Court 2</NAME>
            <EVENT DOUBLE="1">Men's Doubles</EVENT>
            <TEAM1>
              <COUNTRY>INA</COUNTRY>
              <NAME>Fajar / Rian</NAME>
              <PLAYER1><NAME>Fajar</NAME></PLAYER1>
              <PLAYER2><NAME>Rian</NAME></PLAYER2>
            </TEAM1>
            <TEAM2>
              <COUNTRY>JPN</COUNTRY>
              <P1FNAME>Takuro</P1FNAME>
              <P1LNAME>Hoki</P1LNAME>
              <P2FNAME>Yugo</P2FNAME>
              <P2LNAME>Kobayashi</P2LNAME>
            </TEAM2>
            <SETS />
          </COURT>
        </VISUALXML>"#;

        let parsed = parse_visual_xml(xml).expect("parse doubles xml");
        let c = &parsed.courts[0];
        assert!(c.is_double);
        assert_eq!(c.team1_player1_name, "Fajar");
        assert_eq!(c.team1_player2_name, "Rian");
        assert_eq!(c.team2_name, "Takuro Hoki / Yugo Kobayashi");
        assert_eq!(c.team2_player1_name, "Takuro Hoki");
        assert_eq!(c.team2_player2_name, "Yugo Kobayashi");
    }
}
