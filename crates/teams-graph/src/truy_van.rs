//! The query of the Orders tab (G14 v2, `docs/hop-dong-tab-don.md`): the group, sort and filter
//! a view keeps, read and checked against the columns of the list.

use crate::bieu_mau::Cot;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const TOI_DA_NHOM: usize = 2;
/// Values ticked in one column, which become one chain of `Or`.
pub const TOI_DA_GIA_TRI: usize = 50;
/// Values ticked in all the columns together.
pub const TOI_DA_GIA_TRI_TONG: usize = 100;
pub const TOI_DA_TEN_XEM: usize = 80;
/// The tick of "me" in a person column.
pub const TOI_CHINH_MINH: &str = "@Me";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuongDoi {
    QuaHan,
    HomNay,
    BayNgay,
}

impl TuongDoi {
    fn tu(s: &str) -> Option<Self> {
        match s {
            "qua_han" => Some(Self::QuaHan),
            "hom_nay" => Some(Self::HomNay),
            "7_ngay" => Some(Self::BayNgay),
            _ => None,
        }
    }

    fn ten(self) -> &'static str {
        match self {
            Self::QuaHan => "qua_han",
            Self::HomNay => "hom_nay",
            Self::BayNgay => "7_ngay",
        }
    }
}

/// What one column of `loc` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocCot {
    /// Any of these values; `""` is an empty cell, `"@Me"` the signed-in person.
    GiaTri(Vec<String>),
    TuongDoi(TuongDoi),
}

/// The triple a view saves: group, sort and filter. Columns are internal names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoBa {
    pub nhom: Vec<String>,
    /// Column and `true` for Z to A.
    pub sap_xep: Option<(String, bool)>,
    pub loc: BTreeMap<String, LocCot>,
}

fn tim<'a>(cots: &'a [Cot], ten: &str, ngu: &str) -> Result<&'a Cot, String> {
    cots.iter()
        .find(|c| c.ten == ten)
        .ok_or_else(|| format!("{ngu}: không có cột `{ten}` trong danh sách"))
}

fn ngay_ok(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

impl BoBa {
    /// Takes the keys `nhom`, `sap_xep` and `loc` of `v` that are present; absent keys stay.
    pub fn ghi_de(&mut self, v: &Value, cots: &[Cot]) -> Result<(), String> {
        if let Some(n) = v.get("nhom") {
            let ds = n.as_array().ok_or("`nhom` phải là danh sách")?;
            if ds.len() > TOI_DA_NHOM {
                return Err(format!("Nhóm tối đa {TOI_DA_NHOM} cấp"));
            }
            let mut nhom: Vec<String> = Vec::new();
            for g in ds {
                let c = g["cot"].as_str().ok_or("`nhom` cần dạng [{\"cot\": …}]")?;
                tim(cots, c, "Nhóm")?;
                if nhom.iter().any(|x| x == c) {
                    return Err(format!("Nhóm: cột `{c}` bị chọn hai lần"));
                }
                nhom.push(c.to_string());
            }
            self.nhom = nhom;
        }
        if let Some(s) = v.get("sap_xep") {
            self.sap_xep = match s {
                Value::Null => None,
                o => {
                    let c = o["cot"]
                        .as_str()
                        .ok_or("`sap_xep` cần dạng {\"cot\": …, \"giam\": …}")?;
                    let cot = tim(cots, c, "Sắp xếp")?;
                    if cot.kieu == "multiline" || cot.nhieu {
                        return Err(format!(
                            "Sắp xếp: không sắp xếp được theo cột `{c}` (cột nhiều dòng hoặc nhiều giá trị)"
                        ));
                    }
                    Some((c.to_string(), o["giam"].as_bool().unwrap_or(false)))
                }
            };
        }
        if let Some(l) = v.get("loc") {
            let o = l
                .as_object()
                .ok_or("`loc` phải là đối tượng {cột: giá trị}")?;
            let mut loc = BTreeMap::new();
            for (c, g) in o {
                let cot = tim(cots, c, "Lọc")?;
                let ngu = format!("Lọc cột `{c}`");
                if cot.kieu == "multiline" {
                    return Err(format!("{ngu}: không lọc được cột nhiều dòng"));
                }
                let ngay = matches!(cot.kieu.as_str(), "date" | "datetime");
                let moi = if let Some(ds) = g.as_array() {
                    if ds.len() > TOI_DA_GIA_TRI {
                        return Err(format!("{ngu}: tối đa {TOI_DA_GIA_TRI} giá trị"));
                    }
                    let vs = ds
                        .iter()
                        .map(|x| {
                            x.as_str()
                                .map(str::to_string)
                                .ok_or(format!("{ngu}: giá trị phải là chữ"))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if let Some(x) = vs.iter().find(|x| ngay && !x.is_empty() && !ngay_ok(x)) {
                        return Err(format!("{ngu}: `{x}` không phải ngày dạng 2026-12-31"));
                    }
                    if vs.iter().any(|x| x == TOI_CHINH_MINH) && cot.kieu != "person" {
                        return Err(format!("{ngu}: `{TOI_CHINH_MINH}` chỉ dùng cho cột người"));
                    }
                    if vs.is_empty() {
                        continue;
                    }
                    LocCot::GiaTri(vs)
                } else if let Some(t) = g["tuong_doi"].as_str() {
                    let t = TuongDoi::tu(t)
                        .ok_or(format!("{ngu}: `tuong_doi` không có giá trị `{t}`"))?;
                    if !ngay {
                        return Err(format!("{ngu}: `tuong_doi` chỉ dùng cho cột ngày"));
                    }
                    LocCot::TuongDoi(t)
                } else {
                    return Err(format!(
                        "{ngu}: cần danh sách giá trị hoặc {{\"tuong_doi\": …}}"
                    ));
                };
                loc.insert(c.clone(), moi);
            }
            let tong: usize = loc
                .values()
                .map(|l| {
                    if let LocCot::GiaTri(v) = l {
                        v.len()
                    } else {
                        0
                    }
                })
                .sum();
            if tong > TOI_DA_GIA_TRI_TONG {
                return Err(format!(
                    "Lọc: tối đa {TOI_DA_GIA_TRI_TONG} giá trị tất cả các cột cộng lại"
                ));
            }
            self.loc = loc;
        }
        Ok(())
    }

    /// The triple in the JSON shape of the contract.
    pub fn json(&self) -> Value {
        let mut loc = Map::new();
        for (c, l) in &self.loc {
            loc.insert(
                c.clone(),
                match l {
                    LocCot::GiaTri(v) => json!(v),
                    LocCot::TuongDoi(t) => json!({"tuong_doi": t.ten()}),
                },
            );
        }
        json!({
            "nhom": self.nhom.iter().map(|c| json!({"cot": c})).collect::<Vec<_>>(),
            "sap_xep": self.sap_xep.as_ref().map(|(c, g)| json!({"cot": c, "giam": g})),
            "loc": loc,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cot(ten: &str, kieu: &str, nhieu: bool) -> Cot {
        Cot {
            ten: ten.into(),
            nhan: ten.into(),
            kieu: kieu.into(),
            bat_buoc: false,
            chi_doc: false,
            rich_text: false,
            lua_chon: vec![],
            mau_nguoi: None,
            nhieu,
            gia_tri: vec![],
        }
    }

    fn cots() -> Vec<Cot> {
        vec![
            cot("TT", "choice", false),
            cot("LOAI", "multichoice", true),
            cot("HAN", "date", false),
            cot("NL", "person", true),
            cot("Title", "text", false),
            cot("CY", "multiline", false),
        ]
    }

    fn ba(v: Value) -> BoBa {
        let mut b = BoBa::default();
        b.ghi_de(&v, &cots()).unwrap();
        b
    }

    #[test]
    fn bad_queries_name_the_problem() {
        let mut b = BoBa::default();
        let c = cots();
        let loi = |v: Value, b: &mut BoBa| b.ghi_de(&v, &c).unwrap_err();
        assert!(
            loi(
                json!({"nhom": [{"cot":"TT"},{"cot":"HAN"},{"cot":"NL"}]}),
                &mut b
            )
            .contains("tối đa 2")
        );
        assert!(loi(json!({"nhom": [{"cot":"XX"}]}), &mut b).contains("không có cột `XX`"));
        assert!(
            loi(json!({"loc": {"TT": {"tuong_doi": "qua_han"}}}), &mut b)
                .contains("chỉ dùng cho cột ngày")
        );
        assert!(loi(json!({"loc": {"HAN": ["31/12/2026"]}}), &mut b).contains("không phải ngày"));
        assert!(loi(json!({"loc": {"TT": ["@Me"]}}), &mut b).contains("chỉ dùng cho cột người"));
        assert!(loi(json!({"loc": {"CY": ["a"]}}), &mut b).contains("cột nhiều dòng"));
        assert!(loi(json!({"sap_xep": {"cot": "CY"}}), &mut b).contains("cột `CY`"));
        assert!(loi(json!({"sap_xep": {"cot": "NL"}}), &mut b).contains("cột `NL`"));
        let nhieu: Vec<String> = (0..50).map(|i| i.to_string()).collect();
        let e = loi(
            json!({"loc": {"TT": nhieu, "Title": nhieu, "LOAI": ["x"]}}),
            &mut b,
        );
        assert!(e.contains("tối đa 100"), "{e}");
    }

    #[test]
    fn json_round_trips_and_absent_keys_stay() {
        let v = json!({"nhom": [{"cot": "TT"}], "sap_xep": {"cot": "HAN", "giam": false}, "loc": {"TT": ["A"], "HAN": {"tuong_doi": "hom_nay"}}});
        let mut b = ba(v.clone());
        assert_eq!(b.json(), v);
        b.ghi_de(&json!({"sap_xep": null}), &cots()).unwrap();
        assert_eq!(b.sap_xep, None);
        assert_eq!(b.nhom, ["TT"]);
    }
}
