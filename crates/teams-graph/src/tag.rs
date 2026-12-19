//! Quick-filter tags of the Orders tab (G14 v2 điều 10, 11): a default set per source, built from
//! the status column of the list, and the tags a user makes, kept on this machine per list and
//! per account in `tag.json`. A tag filters ONE column; several tags of one column are OR-ed.

use crate::bieu_mau::Cot;
use crate::che_do_luu::ghi_nguyen_tu;
use crate::nguon::{Nguon, Vai};
use crate::parse_graph::bo_dau;
use crate::truy_van::{BoBa, LocCot, TuongDoi, gia_tri_lua_chon};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

pub const TAT_CA: &str = "Tất cả";
pub const QUA_HAN: &str = "Quá hạn";
const TEP: &str = "tag.json";
pub const TOI_DA_TEN: usize = 40;
/// A set made from the statuses keeps this many tags of their own; the rest join `Khác`.
pub const TOI_DA_TAG_TRANG_THAI: usize = 8;
/// The default set of an order list: tags separated by `;`, each `Name` or `Name = value, value`.
/// `*` stands for the empty status and every status no other tag claims.
pub const BO_MAC_DINH: &str =
    "Câu hỏi - Xác nhận; Đang check; Đang triển khai; Chưa triển khai / Khác = Chưa triển khai, *";
const KHAC: &str = "Khác";

/// The 16 colours a tag may take.
pub const MAU: [&str; 16] = [
    "#E74C3C", "#E67E22", "#F1C40F", "#2ECC71", "#1ABC9C", "#3498DB", "#2980B9", "#9B59B6",
    "#E91E63", "#795548", "#607D8B", "#8BC34A", "#00BCD4", "#FF9800", "#673AB7", "#9E9E9E",
];
const MAU_TAT_CA: &str = "#9E9E9E";

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub ten: String,
    /// Internal name of the column; empty for `Tất cả`.
    pub cot: String,
    /// `None` for `Tất cả`.
    pub loc: Option<LocCot>,
    pub mau: String,
    /// The name the default had before a rename; `None` for a tag the user made.
    pub goc: Option<String>,
}

impl Tag {
    pub fn mac_dinh(&self) -> bool {
        self.goc.is_some()
    }

    /// The contract shape: `{ten, cot, mau, mac_dinh, gia_tri | tuong_doi}`.
    pub fn json(&self) -> Value {
        let mut v = json!({"ten": self.ten, "cot": self.cot, "mau": self.mau,
            "mac_dinh": self.mac_dinh() || self.ten == TAT_CA});
        match &self.loc {
            Some(LocCot::GiaTri(g)) => v["gia_tri"] = json!(g),
            Some(LocCot::TuongDoi(t)) => v["tuong_doi"] = json!(t.ten()),
            None => {}
        }
        v
    }
}

fn tat_ca() -> Tag {
    Tag {
        ten: TAT_CA.into(),
        cot: String::new(),
        loc: None,
        mau: MAU_TAT_CA.into(),
        goc: Some(TAT_CA.into()),
    }
}

fn k(s: &str) -> String {
    bo_dau(s.trim()).to_lowercase()
}

/// Reads the setting that lists a default set (see [`BO_MAC_DINH`]).
pub fn doc_bo(s: &str) -> Vec<(String, Vec<String>)> {
    s.split(';')
        .filter_map(|t| {
            let (ten, gt) = t.split_once('=').unwrap_or((t, ""));
            let ten = ten.trim();
            let gt: Vec<String> = gt
                .split(',')
                .map(|g| g.trim().to_string())
                .filter(|g| !g.is_empty())
                .collect();
            (!ten.is_empty()).then(|| {
                (
                    ten.to_string(),
                    if gt.is_empty() {
                        vec![ten.to_string()]
                    } else {
                        gt
                    },
                )
            })
        })
        .collect()
}

/// The default tags of a source (without the user's changes): `Tất cả`, `Quá hạn` when the
/// source has the roles of the deadline and the status, then either the set of the setting
/// (`bo`) or, when `theo_trang_thai`, one tag per status choice with the surplus in `Khác`.
pub fn mac_dinh(
    n: &Nguon,
    cots: &[Cot],
    theo_trang_thai: bool,
    bo: &[(String, Vec<String>)],
) -> Vec<Tag> {
    let mut ds = vec![tat_ca()];
    let tim = |vai: Vai| {
        n.cot(vai)
            .ok()
            .and_then(|t| cots.iter().find(|c| c.ten == t))
    };
    let (han, tt) = (tim(Vai::Han), tim(Vai::TrangThai));
    let moi = |ten: &str, cot: &str, loc: LocCot, ds: &mut Vec<Tag>| {
        let mau = MAU[(ds.len() - 1) % MAU.len()].to_string();
        ds.push(Tag {
            ten: ten.into(),
            cot: cot.into(),
            loc: Some(loc),
            mau,
            goc: Some(ten.into()),
        });
    };
    if let (Some(h), Some(_)) = (han, tt) {
        moi(QUA_HAN, &h.ten, LocCot::TuongDoi(TuongDoi::QuaHan), &mut ds);
    }
    let Some(tt) = tt else { return ds };
    let chon = gia_tri_lua_chon(tt);
    // A name from the setting, taken as the choice it spells (accents and case ignored).
    let that = |g: &str| {
        chon.iter()
            .find(|c| k(c) == k(g))
            .cloned()
            .unwrap_or_else(|| g.to_string())
    };
    let goi: Vec<(String, Vec<String>)> = if theo_trang_thai {
        let (dau, cuoi) = chon.split_at(chon.len().min(TOI_DA_TAG_TRANG_THAI));
        let mut v: Vec<_> = dau.iter().map(|c| (c.clone(), vec![c.clone()])).collect();
        v.push((
            KHAC.into(),
            cuoi.iter().cloned().chain([String::new()]).collect(),
        ));
        v
    } else {
        bo.to_vec()
    };
    let nhan: Vec<String> = goi
        .iter()
        .flat_map(|(_, g)| g.iter().filter(|x| *x != "*").map(|x| that(x)))
        .collect();
    for (ten, gt) in goi {
        let mut v: Vec<String> = Vec::new();
        for g in gt {
            if g == "*" {
                v.extend(chon.iter().filter(|c| !nhan.contains(c)).cloned());
                v.push(String::new());
            } else {
                v.push(that(&g));
            }
        }
        let mut thay = std::collections::HashSet::new();
        v.retain(|x| thay.insert(x.clone()));
        moi(&ten, &tt.ten, LocCot::GiaTri(v), &mut ds);
    }
    ds
}

/// What the user changed of a default tag.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doi {
    pub ten: Option<String>,
    pub mau: Option<String>,
}

/// A tag the user made from the Filters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TuTao {
    pub ten: String,
    pub cot: String,
    #[serde(default)]
    pub gia_tri: Vec<String>,
    #[serde(default)]
    pub tuong_doi: Option<String>,
    pub mau: String,
}

/// One user's changes for one list: tags made, defaults hidden or changed, the order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rieng {
    pub tu_tao: Vec<TuTao>,
    /// Original names of the defaults hidden.
    pub an: Vec<String>,
    /// Original name of a default to what the user made of it.
    pub doi: BTreeMap<String, Doi>,
    /// Names, in the order the user wants (`Tất cả` is always first and not listed).
    pub thu_tu: Vec<String>,
}

impl Rieng {
    fn tag_tu_tao(t: &TuTao) -> Tag {
        let loc = match t.tuong_doi.as_deref() {
            Some("qua_han") => LocCot::TuongDoi(TuongDoi::QuaHan),
            Some("hom_nay") => LocCot::TuongDoi(TuongDoi::HomNay),
            Some("7_ngay") => LocCot::TuongDoi(TuongDoi::BayNgay),
            _ => LocCot::GiaTri(t.gia_tri.clone()),
        };
        Tag {
            ten: t.ten.clone(),
            cot: t.cot.clone(),
            loc: Some(loc),
            mau: t.mau.clone(),
            goc: None,
        }
    }

    /// The default with the user's name and colour.
    fn doi_mac_dinh(&self, t: &Tag) -> Tag {
        let d = t.goc.as_ref().and_then(|g| self.doi.get(g));
        Tag {
            ten: d
                .and_then(|d| d.ten.clone())
                .unwrap_or_else(|| t.ten.clone()),
            mau: d
                .and_then(|d| d.mau.clone())
                .unwrap_or_else(|| t.mau.clone()),
            ..t.clone()
        }
    }

    /// Every name taken, hidden defaults included.
    fn ten_co(&self, mac: &[Tag]) -> Vec<String> {
        mac.iter()
            .map(|t| self.doi_mac_dinh(t).ten)
            .chain(self.tu_tao.iter().map(|t| t.ten.clone()))
            .collect()
    }

    /// The tags to show, in order: `Tất cả`, then defaults not hidden and the user's own, in
    /// the user's order (those not in it follow, in their natural order). A tag of a column the
    /// list no longer has is left out.
    pub fn hien(&self, mac: &[Tag], cots: &[Cot]) -> Vec<Tag> {
        let (dau, con) = mac
            .split_first()
            .map_or((tat_ca(), &[][..]), |(d, c)| (d.clone(), c));
        let mut ds: Vec<Tag> = con
            .iter()
            .filter(|t| !t.goc.as_ref().is_some_and(|g| self.an.contains(g)))
            .map(|t| self.doi_mac_dinh(t))
            .chain(
                self.tu_tao
                    .iter()
                    .filter(|t| cots.iter().any(|c| c.ten == t.cot))
                    .map(Self::tag_tu_tao),
            )
            .collect();
        ds.sort_by_key(|t| {
            self.thu_tu
                .iter()
                .position(|x| *x == t.ten)
                .unwrap_or(usize::MAX)
        });
        // The sort is stable: tags the user did not place keep their natural order.
        ds.insert(0, dau);
        ds
    }

    fn ten_hop_le(&self, mac: &[Tag], ten: &str, bo_qua: Option<&str>) -> Result<String, String> {
        let ten = ten.trim();
        if ten.is_empty() {
            return Err("Tag phải có tên".into());
        }
        if ten.chars().count() > TOI_DA_TEN {
            return Err(format!("Tên tag dài quá {TOI_DA_TEN} ký tự"));
        }
        let trung = k(ten) == k(TAT_CA)
            || self
                .ten_co(mac)
                .iter()
                .any(|x| k(x) == k(ten) && bo_qua.is_none_or(|b| k(b) != k(x)));
        if trung {
            return Err(format!("Đã có tag tên `{ten}`"));
        }
        Ok(ten.to_string())
    }

    /// Makes a tag from the ticked values of ONE column: `loc` is the `loc` of a query.
    pub fn tao(
        &mut self,
        mac: &[Tag],
        cots: &[Cot],
        ten: &str,
        mau: &str,
        loc: &Value,
    ) -> Result<(), String> {
        let ten = self.ten_hop_le(mac, ten, None)?;
        kiem_mau(mau)?;
        let mut ba = BoBa::default();
        ba.ghi_de(&json!({ "loc": loc }), cots)?;
        let mut it = ba.loc.into_iter();
        let (cot, l) = match (it.next(), it.next()) {
            (None, _) => return Err("Filters đang trống, chọn giá trị trước khi tạo tag".into()),
            (Some(_), Some(_)) => {
                return Err("Tag chỉ lọc một cột: Filters đang chọn nhiều cột".into());
            }
            (Some(x), None) => x,
        };
        let t = match l {
            LocCot::GiaTri(g) if !g.is_empty() => TuTao {
                ten,
                cot,
                gia_tri: g,
                tuong_doi: None,
                mau: mau.into(),
            },
            LocCot::TuongDoi(t) => TuTao {
                ten,
                cot,
                gia_tri: vec![],
                tuong_doi: Some(t.ten().into()),
                mau: mau.into(),
            },
            LocCot::GiaTri(_) => {
                return Err("Filters đang trống, chọn giá trị trước khi tạo tag".into());
            }
        };
        self.tu_tao.push(t);
        Ok(())
    }

    /// Renames and/or recolours a tag; not `Tất cả`.
    pub fn sua(
        &mut self,
        mac: &[Tag],
        hien: &[Tag],
        ten: &str,
        ten_moi: Option<&str>,
        mau: Option<&str>,
    ) -> Result<(), String> {
        let t = tim_tag(hien, ten)?;
        if t.ten == TAT_CA {
            return Err("Không sửa được tag `Tất cả`".into());
        }
        let moi = ten_moi
            .map(|m| self.ten_hop_le(mac, m, Some(&t.ten)))
            .transpose()?;
        if let Some(m) = mau {
            kiem_mau(m)?;
        }
        if moi.is_none() && mau.is_none() {
            return Err("Không có gì để đổi: cần `ten_moi` hoặc `mau`".into());
        }
        let cu = t.ten.clone();
        match t.goc.clone() {
            Some(g) => {
                let d = self.doi.entry(g).or_default();
                if let Some(m) = &moi {
                    d.ten = Some(m.clone());
                }
                if let Some(m) = mau {
                    d.mau = Some(m.to_string());
                }
            }
            None => {
                let x = self
                    .tu_tao
                    .iter_mut()
                    .find(|x| x.ten == cu)
                    .ok_or("Không có tag")?;
                if let Some(m) = &moi {
                    x.ten = m.clone();
                }
                if let Some(m) = mau {
                    x.mau = m.to_string();
                }
            }
        }
        if let Some(m) = moi {
            for x in self.thu_tu.iter_mut().filter(|x| **x == cu) {
                *x = m.clone();
            }
        }
        Ok(())
    }

    /// Hides a default tag, or deletes one the user made.
    pub fn an_xoa(&mut self, hien: &[Tag], ten: &str) -> Result<(), String> {
        let t = tim_tag(hien, ten)?;
        if t.ten == TAT_CA {
            return Err("Không ẩn được tag `Tất cả`".into());
        }
        match &t.goc {
            Some(g) => self.an.push(g.clone()),
            None => self.tu_tao.retain(|x| x.ten != t.ten),
        }
        self.thu_tu.retain(|x| *x != t.ten);
        Ok(())
    }

    /// Brings the defaults back: names, colours, hidden ones. The tags the user made stay.
    pub fn khoi_phuc(&mut self) {
        self.an.clear();
        self.doi.clear();
    }

    /// The order the user wants; `Tất cả` stays first, names not found are refused.
    pub fn dat_thu_tu(&mut self, hien: &[Tag], ds: &[String]) -> Result<(), String> {
        let mut moi: Vec<String> = Vec::new();
        for d in ds {
            let t = tim_tag(hien, d)?;
            if t.ten != TAT_CA && !moi.contains(&t.ten) {
                moi.push(t.ten.clone());
            }
        }
        self.thu_tu = moi;
        Ok(())
    }
}

fn kiem_mau(m: &str) -> Result<(), String> {
    if MAU.iter().any(|x| x.eq_ignore_ascii_case(m)) {
        Ok(())
    } else {
        Err(format!("Màu `{m}` không nằm trong 16 màu của tag"))
    }
}

pub fn tim_tag<'a>(hien: &'a [Tag], ten: &str) -> Result<&'a Tag, String> {
    hien.iter()
        .find(|t| k(&t.ten) == k(ten))
        .ok_or_else(|| format!("Không có tag `{ten}`"))
}

/// The filter the chosen tags make: their column and their filters (OR-ed). `Tất cả` and an
/// empty list make none. Tags of different columns are refused (the tab replaces the older tag).
pub fn chon(hien: &[Tag], ten: &[String]) -> Result<Option<(String, Vec<LocCot>)>, String> {
    let mut cot: Option<&str> = None;
    let mut ds: Vec<LocCot> = Vec::new();
    for t in ten {
        let t = tim_tag(hien, t)?;
        let Some(l) = &t.loc else { continue };
        if cot.is_some_and(|c| c != t.cot) {
            return Err(
                "Các tag đang chọn phải cùng một cột; chọn tag khác cột thì thay tag cũ".into(),
            );
        }
        cot = Some(&t.cot);
        if !ds.contains(l) {
            ds.push(l.clone());
        }
    }
    Ok(cot.map(|c| (c.to_string(), ds)))
}

/// The tags of every list and account of this machine.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoTag {
    /// List id, then account label.
    pub danh_sach: BTreeMap<String, BTreeMap<String, Rieng>>,
}

impl SoTag {
    pub fn doc(thu_muc: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(thu_muc.join(TEP)) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{TEP}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{TEP}: {e}")),
        }
    }

    pub fn ghi(&self, thu_muc: &Path) -> Result<(), String> {
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        ghi_nguyen_tu(thu_muc, TEP, &s)
    }

    pub fn cua(&self, list_id: &str, tai_khoan: &str) -> Rieng {
        self.danh_sach
            .get(list_id)
            .and_then(|m| m.get(tai_khoan))
            .cloned()
            .unwrap_or_default()
    }

    pub fn dat(&mut self, list_id: &str, tai_khoan: &str, r: Rieng) {
        self.danh_sach
            .entry(list_id.to_string())
            .or_default()
            .insert(tai_khoan.to_string(), r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bieu_mau::LuaChon;
    use std::collections::HashMap;

    fn cot(ten: &str, kieu: &str, gt: &[&str]) -> Cot {
        Cot {
            ten: ten.into(),
            nhan: ten.into(),
            kieu: kieu.into(),
            bat_buoc: false,
            chi_doc: false,
            rich_text: false,
            lua_chon: gt
                .iter()
                .map(|g| LuaChon {
                    gia_tri: g.to_string(),
                    mau: "#000000".into(),
                })
                .collect(),
            mau_nguoi: None,
            nhieu: kieu == "multichoice",
            gia_tri: gt.iter().map(|g| g.to_string()).collect(),
        }
    }

    fn cots() -> Vec<Cot> {
        vec![
            cot(
                "TT",
                "multichoice",
                &[
                    "Câu hỏi - xác nhận",
                    "Đang check",
                    "Đang triển khai",
                    "Chưa triển khai",
                    "Đã hoàn thành",
                    "Đã nhập giá",
                ],
            ),
            cot("HAN", "date", &[]),
            cot("DK", "choice", &["1", "2"]),
        ]
    }

    fn nguon(vai: &[(&str, &str)]) -> Nguon {
        let m: HashMap<String, String> = vai
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        serde_json::from_value(
            json!({"ten": "N", "nhom_id": "g", "kenh_id": "k", "site_id": "s",
            "list_id": "l", "list_url": "u", "vai": m}),
        )
        .unwrap()
    }

    fn bo() -> Vec<(String, Vec<String>)> {
        doc_bo(BO_MAC_DINH)
    }

    fn don_hang() -> Vec<Tag> {
        mac_dinh(
            &nguon(&[("trang_thai", "TT"), ("han", "HAN")]),
            &cots(),
            false,
            &bo(),
        )
    }

    fn ten(ds: &[Tag]) -> Vec<&str> {
        ds.iter().map(|t| t.ten.as_str()).collect()
    }

    #[test]
    fn the_order_set_has_the_six_tags_and_other_holds_what_no_tag_claims() {
        let ds = don_hang();
        assert_eq!(
            ten(&ds),
            [
                "Tất cả",
                "Quá hạn",
                "Câu hỏi - Xác nhận",
                "Đang check",
                "Đang triển khai",
                "Chưa triển khai / Khác"
            ]
        );
        assert_eq!(ds[1].cot, "HAN");
        assert_eq!(ds[1].loc, Some(LocCot::TuongDoi(TuongDoi::QuaHan)));
        // A name of the setting is taken as the choice it spells.
        assert_eq!(
            ds[2].loc,
            Some(LocCot::GiaTri(vec!["Câu hỏi - xác nhận".into()]))
        );
        // Chưa triển khai, both done statuses, and the empty status.
        assert_eq!(
            ds[5].loc,
            Some(LocCot::GiaTri(vec![
                "Chưa triển khai".into(),
                "Đã hoàn thành".into(),
                "Đã nhập giá".into(),
                String::new()
            ]))
        );
        assert!(
            ds.iter()
                .all(|t| t.cot.is_empty() || ["TT", "HAN"].contains(&t.cot.as_str()))
        );
    }

    #[test]
    fn a_status_set_has_a_tag_per_status_and_the_surplus_joins_other() {
        let n = nguon(&[("trang_thai", "TT")]);
        let ds = mac_dinh(&n, &cots(), true, &[]);
        // No deadline role: no Quá hạn. Six statuses, all within the cap, then Khác with the empty status.
        assert_eq!(
            ten(&ds),
            [
                "Tất cả",
                "Câu hỏi - xác nhận",
                "Đang check",
                "Đang triển khai",
                "Chưa triển khai",
                "Đã hoàn thành",
                "Đã nhập giá",
                "Khác"
            ]
        );
        assert_eq!(ds[7].loc, Some(LocCot::GiaTri(vec![String::new()])));
        let nhieu: Vec<Cot> = vec![cot(
            "TT",
            "choice",
            &["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"],
        )];
        let ds = mac_dinh(&n, &nhieu, true, &[]);
        assert_eq!(ds.len(), 1 + TOI_DA_TAG_TRANG_THAI + 1);
        assert_eq!(
            ds.last().unwrap().loc,
            Some(LocCot::GiaTri(vec!["i".into(), "j".into(), String::new()]))
        );
        // Without a status column there is only Tất cả.
        assert_eq!(ten(&mac_dinh(&nguon(&[]), &cots(), true, &[])), ["Tất cả"]);
    }

    #[test]
    fn a_made_tag_takes_one_column_a_unique_name_and_one_of_16_colours() {
        let mac = don_hang();
        let mut r = Rieng::default();
        r.tao(&mac, &cots(), "Việc gấp", MAU[3], &json!({"DK": ["1"]}))
            .unwrap();
        let hien = r.hien(&mac, &cots());
        assert_eq!(hien.last().unwrap().ten, "Việc gấp");
        assert_eq!(hien.last().unwrap().cot, "DK");
        for (loc, tu) in [
            (json!({}), "trống"),
            (json!({"DK": ["1"], "TT": ["Đang check"]}), "nhiều cột"),
            (json!({"DK": []}), "trống"),
            (json!({"ZZ": ["1"]}), "ZZ"),
        ] {
            let e = r.tao(&mac, &cots(), "Tên mới", MAU[0], &loc).unwrap_err();
            assert!(e.contains(tu), "{loc}: {e}");
        }
        for (ten, mau, tu) in [
            ("", MAU[0], "tên"),
            ("tat ca", MAU[0], "Đã có"),
            ("VIEC GAP", MAU[0], "Đã có"),
            ("đang CHECK", MAU[0], "Đã có"),
            ("Khác nữa", "#123456", "16 màu"),
        ] {
            let e = r
                .tao(&mac, &cots(), ten, mau, &json!({"DK": ["2"]}))
                .unwrap_err();
            assert!(e.contains(tu), "{ten}: {e}");
        }
        assert_eq!(r.tu_tao.len(), 1, "a refused tag changes nothing");
        // A relative date item is a tag too.
        r.tao(
            &mac,
            &cots(),
            "Tuần này",
            MAU[5],
            &json!({"HAN": {"tuong_doi": "7_ngay"}}),
        )
        .unwrap();
        assert_eq!(
            r.hien(&mac, &cots()).last().unwrap().loc,
            Some(LocCot::TuongDoi(TuongDoi::BayNgay))
        );
    }

    #[test]
    fn rename_recolour_hide_delete_restore_and_order() {
        let mac = don_hang();
        let mut r = Rieng::default();
        r.tao(&mac, &cots(), "Mine", MAU[1], &json!({"DK": ["1"]}))
            .unwrap();
        let h = r.hien(&mac, &cots());
        r.sua(&mac, &h, "Đang check", Some("Kiểm"), Some(MAU[7]))
            .unwrap();
        r.sua(&mac, &r.hien(&mac, &cots()), "mine", Some("Của tôi"), None)
            .unwrap();
        let h = r.hien(&mac, &cots());
        assert!(
            ten(&h).contains(&"Kiểm")
                && ten(&h).contains(&"Của tôi")
                && !ten(&h).contains(&"Đang check")
        );
        assert_eq!(h.iter().find(|t| t.ten == "Kiểm").unwrap().mau, MAU[7]);
        // The new name is taken; the old one of a renamed default is free.
        assert!(r.sua(&mac, &h, "Của tôi", Some("kiem"), None).is_err());
        assert!(r.sua(&mac, &h, "Tất cả", Some("X"), None).is_err());
        assert!(r.sua(&mac, &h, "Kiểm", None, None).is_err());
        // Hide a default, delete a made tag, never Tất cả.
        r.an_xoa(&h, "Quá hạn").unwrap();
        r.an_xoa(&r.hien(&mac, &cots()), "Của tôi").unwrap();
        assert!(r.an_xoa(&r.hien(&mac, &cots()), "Tất cả").is_err());
        let h = r.hien(&mac, &cots());
        assert_eq!(
            ten(&h),
            [
                "Tất cả",
                "Câu hỏi - Xác nhận",
                "Kiểm",
                "Đang triển khai",
                "Chưa triển khai / Khác"
            ]
        );
        // The name of a hidden default stays taken, so the restore cannot clash.
        assert!(
            r.tao(&mac, &cots(), "Quá hạn", MAU[0], &json!({"DK": ["2"]}))
                .is_err()
        );
        r.dat_thu_tu(
            &h,
            &["Đang triển khai".into(), "Tất cả".into(), "Kiểm".into()],
        )
        .unwrap();
        assert_eq!(
            ten(&r.hien(&mac, &cots())),
            [
                "Tất cả",
                "Đang triển khai",
                "Kiểm",
                "Câu hỏi - Xác nhận",
                "Chưa triển khai / Khác"
            ]
        );
        assert!(r.dat_thu_tu(&h, &["Không có".into()]).is_err());
        r.khoi_phuc();
        assert_eq!(
            ten(&r.hien(&mac, &cots())),
            [
                "Tất cả",
                "Đang triển khai",
                "Quá hạn",
                "Câu hỏi - Xác nhận",
                "Đang check",
                "Chưa triển khai / Khác"
            ]
        );
    }

    #[test]
    fn a_tag_of_a_column_the_list_lost_is_not_shown_and_the_choice_of_tags_is_one_column() {
        let mac = don_hang();
        let mut r = Rieng::default();
        r.tao(&mac, &cots(), "Mine", MAU[1], &json!({"DK": ["1"]}))
            .unwrap();
        let con: Vec<Cot> = cots().into_iter().filter(|c| c.ten != "DK").collect();
        assert!(!ten(&r.hien(&mac, &con)).contains(&"Mine"));
        let h = r.hien(&mac, &cots());
        let t = |v: &[&str]| chon(&h, &v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(t(&[]).unwrap(), None);
        assert_eq!(t(&["Tất cả"]).unwrap(), None);
        let (cot, ds) = t(&["Đang check", "tất cả", "Đang triển khai"])
            .unwrap()
            .unwrap();
        assert_eq!((cot.as_str(), ds.len()), ("TT", 2));
        assert!(
            t(&["Đang check", "Quá hạn"])
                .unwrap_err()
                .contains("cùng một cột")
        );
        assert!(t(&["Không có"]).unwrap_err().contains("Không có tag"));
    }

    #[test]
    fn the_file_is_kept_per_list_and_account_and_the_setting_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let mut so = SoTag::default();
        let mut r = Rieng::default();
        r.an.push("Quá hạn".into());
        so.dat("l1", "AI", r.clone());
        so.ghi(dir.path()).unwrap();
        let doc = SoTag::doc(dir.path()).unwrap();
        assert_eq!(doc.cua("l1", "AI"), r);
        assert_eq!(doc.cua("l1", "Nguoi"), Rieng::default());
        assert_eq!(doc.cua("l2", "AI"), Rieng::default());
        std::fs::write(dir.path().join(TEP), "{hỏng").unwrap();
        assert!(SoTag::doc(dir.path()).is_err());
        assert_eq!(
            doc_bo("A; B = x, y ;; ;C=")
                .iter()
                .map(|(a, g)| (a.as_str(), g.len()))
                .collect::<Vec<_>>(),
            [("A", 1), ("B", 2), ("C", 1)]
        );
    }
}
