//! Views the user saves from the Orders tab (G14 v2 item 8, 9): a name and the triple
//! {nhom, sap_xep, loc}, kept on this machine per list in `che-do-xem.json`. Only `ALL`
//! is built in and never stored.

use crate::bieu_mau::Cot;
use crate::parse_graph::bo_dau;
use crate::quy_tac_mau::{QuyTacMau, kiem_danh_sach};
use crate::truy_van::{BoBa, TOI_DA_TEN_XEM};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub const ALL: &str = "ALL";
const TEP: &str = "che-do-xem.json";

/// A saved view; the three parts keep the JSON shape of the contract.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DaLuu {
    pub ten: String,
    #[serde(default)]
    pub nhom: Value,
    #[serde(default)]
    pub sap_xep: Value,
    #[serde(default)]
    pub loc: Value,
    #[serde(default)]
    pub mau: Vec<QuyTacMau>,
}

impl DaLuu {
    pub fn ba(&self, cots: &[Cot]) -> Result<BoBa, String> {
        let mut o = serde_json::Map::new();
        // A missing part is an empty one, not a `null` the parser would refuse.
        for (k, v) in [
            ("nhom", &self.nhom),
            ("sap_xep", &self.sap_xep),
            ("loc", &self.loc),
        ] {
            if !v.is_null() {
                o.insert(k.into(), v.clone());
            }
        }
        let mut b = BoBa::default();
        b.ghi_de(&Value::Object(o), cots)?;
        Ok(b)
    }
}

/// Writes a temporary file of its own, flushes it and renames it, so a failed write (or two
/// processes at once) leaves the old file whole.
pub fn ghi_nguyen_tu(thu_muc: &Path, tep: &str, noi_dung: &str) -> Result<(), String> {
    use std::io::Write;
    let loi = |e: std::io::Error| format!("{tep}: {e}");
    std::fs::create_dir_all(thu_muc).map_err(loi)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tam = thu_muc.join(format!("{tep}.{}.{nanos}.tmp", std::process::id()));
    let viet = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tam)?;
        f.write_all(noi_dung.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tam, thu_muc.join(tep))
    };
    viet().map_err(|e| {
        let _ = std::fs::remove_file(&tam);
        loi(e)
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoLuu {
    /// List id to its saved views.
    pub danh_sach: BTreeMap<String, Vec<DaLuu>>,
    /// List id to the name of its default view; missing means `ALL`.
    pub mac_dinh: BTreeMap<String, String>,
    /// List id to row colour rules of the built-in `ALL` view.
    pub mau_all: BTreeMap<String, Vec<QuyTacMau>>,
}

impl SoLuu {
    pub fn doc(thu_muc: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(thu_muc.join(TEP)) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{TEP}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{TEP}: {e}")),
        }
    }

    /// Atomic write, see [`ghi_nguyen_tu`].
    pub fn ghi(&self, thu_muc: &Path) -> Result<(), String> {
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        ghi_nguyen_tu(thu_muc, TEP, &s)
    }

    pub fn cua(&self, list_id: &str) -> &[DaLuu] {
        self.danh_sach.get(list_id).map_or(&[], Vec::as_slice)
    }

    /// The default view name for `list_id` (`ALL` when unset).
    pub fn mac_dinh_cua(&self, list_id: &str) -> &str {
        self.mac_dinh.get(list_id).map_or(ALL, String::as_str)
    }

    /// Sets the default view for `list_id`. Setting `ALL` removes the key.
    pub fn set_mac_dinh(&mut self, list_id: &str, ten: &str) -> Result<(), String> {
        let ten = ten.trim();
        if ten == ALL {
            self.mac_dinh.remove(list_id);
            return Ok(());
        }
        if !self.cua(list_id).iter().any(|v| v.ten == ten) {
            return Err(format!("Không có chế độ xem `{ten}` đã lưu"));
        }
        self.mac_dinh.insert(list_id.to_string(), ten.to_string());
        Ok(())
    }

    /// Clears the default view for `list_id` (falls back to `ALL`).
    pub fn bo_mac_dinh(&mut self, list_id: &str) {
        self.mac_dinh.remove(list_id);
    }

    /// Row colour rules for a view (`ALL` or a saved view).
    pub fn mau_cua(&self, list_id: &str, ten: &str) -> &[QuyTacMau] {
        if ten == ALL {
            self.mau_all.get(list_id).map_or(&[], Vec::as_slice)
        } else {
            self.cua(list_id)
                .iter()
                .find(|v| v.ten == ten)
                .map_or(&[], |v| v.mau.as_slice())
        }
    }

    /// Replaces the entire list of row colour rules for `ten` after validating them.
    pub fn ghi_mau(
        &mut self,
        list_id: &str,
        ten: &str,
        ds: &[QuyTacMau],
        cots: &[Cot],
    ) -> Result<(), String> {
        let ten = ten.trim();
        let mau = kiem_danh_sach(ds, cots)?;
        if ten == ALL {
            if mau.is_empty() {
                self.mau_all.remove(list_id);
            } else {
                self.mau_all.insert(list_id.to_string(), mau);
            }
            return Ok(());
        }
        let cu = self
            .cua_mut(list_id)
            .iter_mut()
            .find(|v| v.ten == ten)
            .ok_or_else(|| chi_doc_hay_khong_co(ten))?;
        cu.mau = mau;
        Ok(())
    }

    fn cua_mut(&mut self, list_id: &str) -> &mut Vec<DaLuu> {
        self.danh_sach.entry(list_id.to_string()).or_default()
    }

    /// The name is free: not built in, not another saved view (accents and case ignored).
    fn ten_hop_le(&self, list_id: &str, ten: &str, bo_qua: Option<&str>) -> Result<String, String> {
        let ten = ten.trim();
        if ten.is_empty() {
            return Err("Chế độ xem phải có tên".into());
        }
        if ten.chars().count() > TOI_DA_TEN_XEM {
            return Err(format!("Tên dài quá {TOI_DA_TEN_XEM} ký tự"));
        }
        let k = |s: &str| bo_dau(s.trim()).to_lowercase();
        let trung = k(ALL) == k(ten)
            || self
                .cua(list_id)
                .iter()
                .filter(|v| Some(v.ten.as_str()) != bo_qua)
                .any(|v| k(&v.ten) == k(ten));
        if trung {
            return Err(format!("Tên `{ten}` trùng với một chế độ xem khác"));
        }
        Ok(ten.to_string())
    }

    /// Saves the triple under a new name; it is checked against the list's columns first.
    pub fn them(
        &mut self,
        list_id: &str,
        ten: &str,
        ba: &Value,
        cots: &[Cot],
    ) -> Result<(), String> {
        self.them_kem_mau(list_id, ten, ba, &[], cots)
    }

    /// Saves the triple and optional row colour rules under a new name (spec 4.5a).
    pub fn them_kem_mau(
        &mut self,
        list_id: &str,
        ten: &str,
        ba: &Value,
        mau: &[QuyTacMau],
        cots: &[Cot],
    ) -> Result<(), String> {
        let ten = self.ten_hop_le(list_id, ten, None)?;
        let mau = if mau.is_empty() {
            Vec::new()
        } else {
            kiem_danh_sach(mau, cots)?
        };
        let v = DaLuu {
            ten,
            nhom: ba["nhom"].clone(),
            sap_xep: ba["sap_xep"].clone(),
            loc: ba["loc"].clone(),
            mau,
        };
        v.ba(cots)?;
        self.cua_mut(list_id).push(v);
        Ok(())
    }

    /// Overwrites the triple of an existing saved view; keeps its name, default status and colour rules.
    pub fn ghi_de(
        &mut self,
        list_id: &str,
        ten: &str,
        ba: &Value,
        cots: &[Cot],
    ) -> Result<(), String> {
        let ten = ten.trim();
        if ten.eq_ignore_ascii_case(ALL) {
            return Err(format!("Chế độ xem `{ALL}` có sẵn, không ghi đè được"));
        }
        let moi = DaLuu {
            ten: ten.to_string(),
            nhom: ba["nhom"].clone(),
            sap_xep: ba["sap_xep"].clone(),
            loc: ba["loc"].clone(),
            mau: Vec::new(),
        };
        moi.ba(cots)?;
        let cu = self
            .cua_mut(list_id)
            .iter_mut()
            .find(|v| v.ten == ten)
            .ok_or_else(|| chi_doc_hay_khong_co(ten))?;
        cu.nhom = moi.nhom;
        cu.sap_xep = moi.sap_xep;
        cu.loc = moi.loc;
        Ok(())
    }

    pub fn doi_ten(&mut self, list_id: &str, cu: &str, moi: &str) -> Result<(), String> {
        let moi = self.ten_hop_le(list_id, moi, Some(cu))?;
        self.cua_mut(list_id)
            .iter_mut()
            .find(|v| v.ten == cu)
            .ok_or_else(|| chi_doc_hay_khong_co(cu))?
            .ten = moi.clone();
        if self.mac_dinh.get(list_id).map(String::as_str) == Some(cu) {
            self.mac_dinh.insert(list_id.to_string(), moi);
        }
        Ok(())
    }

    pub fn xoa(&mut self, list_id: &str, ten: &str) -> Result<(), String> {
        let ds = self.cua_mut(list_id);
        let truoc = ds.len();
        ds.retain(|v| v.ten != ten);
        if ds.len() == truoc {
            return Err(chi_doc_hay_khong_co(ten));
        }
        if self.mac_dinh.get(list_id).map(String::as_str) == Some(ten) {
            self.mac_dinh.remove(list_id);
        }
        Ok(())
    }
}

fn chi_doc_hay_khong_co(ten: &str) -> String {
    if ten == ALL {
        format!("Chế độ xem `{ten}` có sẵn, không đổi tên và không xóa được")
    } else {
        format!("Không có chế độ xem `{ten}` đã lưu")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cots() -> Vec<Cot> {
        let c = |ten: &str| Cot {
            ten: ten.into(),
            nhan: ten.into(),
            kieu: "text".into(),
            bat_buoc: false,
            chi_doc: false,
            rich_text: false,
            lua_chon: vec![],
            mau_nguoi: None,
            nhieu: false,
            gia_tri: vec![],
        };
        vec![c("TT"), c("HAN")]
    }

    #[test]
    fn save_rename_delete_and_the_built_in_names_are_taken() {
        let mut so = SoLuu::default();
        let ba = json!({"nhom": [{"cot": "TT"}], "sap_xep": null, "loc": {"TT": ["A"]}});
        so.them("l1", "Của tôi", &ba, &cots()).unwrap();
        assert!(so.them("l1", "cua toi", &ba, &cots()).is_err());
        assert!(
            so.them("l1", "all", &ba, &cots())
                .unwrap_err()
                .contains("trùng")
        );
        assert!(
            so.them("l1", "x", &json!({"nhom": [{"cot": "ZZ"}]}), &cots())
                .is_err()
        );
        // `Tiến độ` is no longer a reserved built-in name (spec 1.2).
        so.them("l1", "Tiến độ", &ba, &cots()).unwrap();
        so.xoa("l1", "Tiến độ").unwrap();
        so.doi_ten("l1", "Của tôi", "Việc của tôi").unwrap();
        assert_eq!(so.cua("l1")[0].ba(&cots()).unwrap().nhom, ["TT"]);
        assert!(so.doi_ten("l1", "ALL", "x").unwrap_err().contains("có sẵn"));
        assert!(so.xoa("l1", "ALL").unwrap_err().contains("có sẵn"));
        so.xoa("l1", "Việc của tôi").unwrap();
        assert!(so.cua("l1").is_empty());
    }

    #[test]
    fn default_view_and_overwrite_follow_rename_delete_and_old_files() {
        let ba = json!({"nhom": [{"cot": "TT"}], "sap_xep": null, "loc": {"TT": ["A"]}});
        let ba2 = json!({"nhom": [{"cot": "HAN"}], "sap_xep": null, "loc": {}});

        // Old file without `mac_dinh` reads cleanly and defaults to ALL.
        let old = r#"{"danh_sach":{"l1":[{"ten":"Cũ","nhom":[],"sap_xep":null,"loc":{}}]}}"#;
        let mut so: SoLuu = serde_json::from_str(old).unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), ALL);

        so.them("l1", "Việc gấp", &ba, &cots()).unwrap();
        so.set_mac_dinh("l1", "Việc gấp").unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), "Việc gấp");
        // Setting default for unknown view fails and keeps current default.
        assert!(so.set_mac_dinh("l1", "Không có").is_err());
        assert_eq!(so.mac_dinh_cua("l1"), "Việc gấp");

        // Overwrite replaces triple, keeps name and default flag.
        so.ghi_de("l1", "Việc gấp", &ba2, &cots()).unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), "Việc gấp");
        assert_eq!(
            so.cua("l1")
                .iter()
                .find(|v| v.ten == "Việc gấp")
                .unwrap()
                .ba(&cots())
                .unwrap()
                .nhom,
            ["HAN"]
        );
        assert!(so.ghi_de("l1", "ALL", &ba2, &cots()).is_err());
        assert!(so.ghi_de("l1", "Không có", &ba2, &cots()).is_err());
        assert!(
            so.ghi_de("l1", "Việc gấp", &json!({"nhom": [{"cot": "ZZ"}]}), &cots())
                .is_err()
        );

        // Renaming a non-default view leaves default alone; renaming default follows it.
        so.doi_ten("l1", "Cũ", "Khác").unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), "Việc gấp");
        so.doi_ten("l1", "Việc gấp", "Gấp").unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), "Gấp");

        // Deleting a non-default view leaves default alone; deleting default resets to ALL.
        so.xoa("l1", "Khác").unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), "Gấp");
        so.xoa("l1", "Gấp").unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), ALL);

        // Setting default to ALL or clearing default both remove the key.
        so.them("l1", "Mới", &ba, &cots()).unwrap();
        so.set_mac_dinh("l1", "Mới").unwrap();
        so.set_mac_dinh("l1", "ALL").unwrap();
        assert_eq!(so.mac_dinh_cua("l1"), ALL);
        assert!(!so.mac_dinh.contains_key("l1"));
        so.set_mac_dinh("l1", "Mới").unwrap();
        so.bo_mac_dinh("l1");
        assert_eq!(so.mac_dinh_cua("l1"), ALL);
        assert!(!so.mac_dinh.contains_key("l1"));
    }
}
