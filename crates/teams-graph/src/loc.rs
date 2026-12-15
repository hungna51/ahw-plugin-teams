//! Order filter by column role (spec DV1).

use crate::models::DonTeams;
use crate::parse_graph::bo_dau;
use serde::{Deserialize, Serialize};

/// Accepted values per role. An empty list does not filter on that role.
// shortcut: no filter on the deadline role, a date has no value list; add a range when a block needs one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoLoc {
    pub trang_thai: Vec<String>,
    pub nguoi_lam: Vec<String>,
    pub nguoi_check: Vec<String>,
    pub do_kho: Vec<String>,
}

impl BoLoc {
    pub fn trong(&self) -> bool {
        self.trang_thai.is_empty()
            && self.nguoi_lam.is_empty()
            && self.nguoi_check.is_empty()
            && self.do_kho.is_empty()
    }

    /// True when every role that has values matches. A cell with several
    /// values ("A, B") matches when any of them is accepted.
    pub fn khop(&self, don: &DonTeams) -> bool {
        let mot = |nhan: &[String], o: &str| {
            nhan.is_empty()
                || o.split(',')
                    .any(|x| nhan.iter().any(|n| bo_dau(n) == bo_dau(x)))
        };
        mot(&self.trang_thai, &don.trang_thai)
            && mot(&self.nguoi_lam, &don.trien_khai)
            && mot(&self.nguoi_check, &don.check)
            && mot(&self.do_kho, &don.do_kho)
    }
}
