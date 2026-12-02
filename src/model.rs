use serde::{Deserialize, Serialize};

/// Flat court representation tailored for vMix Data Sources (no nested objects or arrays).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct VmixCourtRow {
    pub court_id: String,
    pub court_name: String,
    pub match_id: String,
    pub match_nr: String,
    pub tournament_name: String,
    pub event: String,
    pub round: String,
    pub draw: String,
    pub is_double: bool,
    pub match_state: u16,
    pub duration: String,
    pub winner: u16,
    pub team1_name: String,
    pub team1_country: String,
    pub team1_seed: String,
    pub team1_player1_name: String,
    pub team1_player2_name: String,
    pub team2_name: String,
    pub team2_country: String,
    pub team2_seed: String,
    pub team2_player1_name: String,
    pub team2_player2_name: String,
    pub service: u16,
    pub team1_serving: bool,
    pub team2_serving: bool,
    pub set1_t1: u16,
    pub set1_t2: u16,
    pub set2_t1: u16,
    pub set2_t2: u16,
    pub set3_t1: u16,
    pub set3_t2: u16,
    pub current_set_t1: u16,
    pub current_set_t2: u16,
    pub sets_won_t1: u16,
    pub sets_won_t2: u16,
}

impl VmixCourtRow {
    /// Returns `true` when the court currently has an active match with at least one named team.
    pub fn is_active(&self) -> bool {
        if self.match_id == "0" || self.match_id.is_empty() || self.match_state == 0 {
            return false;
        }
        !self.team1_name.is_empty() || !self.team2_name.is_empty()
    }
}

/// Filters courts according to the `court` query parameter:
/// - `"all"` (or empty): returns **all** courts (including idle courts).
/// - Specific court ID: returns `[court]` only if that court exists and `is_active()` is true.
pub fn filter_courts(courts: &[VmixCourtRow], court_filter: &str) -> Vec<VmixCourtRow> {
    let trimmed = court_filter.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return courts.to_vec();
    }

    courts
        .iter()
        .find(|c| c.court_id == trimmed && c.is_active())
        .cloned()
        .into_iter()
        .collect()
}

/// Snapshot of current scoreboard state & connection health.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthStatus {
    pub status: String,
    pub scoreboard_connected: bool,
    pub consecutive_failures: u32,
    pub current_poll_interval_ms: u64,
    pub court_count: usize,
    pub active_court_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_court(id: &str, active: bool) -> VmixCourtRow {
        VmixCourtRow {
            court_id: id.to_owned(),
            court_name: format!("Court {id}"),
            match_id: if active {
                "101".to_owned()
            } else {
                "0".to_owned()
            },
            match_state: u16::from(active),
            team1_name: if active {
                "Player A".to_owned()
            } else {
                String::new()
            },
            team2_name: if active {
                "Player B".to_owned()
            } else {
                String::new()
            },
            ..Default::default()
        }
    }

    #[test]
    fn filter_all_keeps_idle_courts() {
        let courts = vec![sample_court("1", true), sample_court("2", false)];
        let result = filter_courts(&courts, "all");
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn filter_specific_court_hides_idle_or_missing() {
        let courts = vec![sample_court("1", true), sample_court("2", false)];
        assert_eq!(filter_courts(&courts, "1").len(), 1);
        assert!(filter_courts(&courts, "2").is_empty());
        assert!(filter_courts(&courts, "99").is_empty());
    }

    #[test]
    fn serialized_court_row_is_flat_json_object() {
        let row = sample_court("1", true);
        let value = serde_json::to_value(&row).expect("serialize row");
        let obj = value.as_object().expect("must be json object");
        for (k, v) in obj {
            assert!(
                !v.is_object() && !v.is_array(),
                "field {k} must be flat primitive, found {v}"
            );
        }
    }
}
