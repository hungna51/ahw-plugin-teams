use crate::models::{CotList, DonTeams};
use crate::parse_graph::{bo_dau, doc_ngay};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

pub const CHUA_CO_MA: &str = "upn:";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GiaTriSua {
    Trong,
    Chu(String),
    So(Option<f64>),
    Bool(bool),
    Ngay(Option<DateTime<Local>>),
    NhieuChu(Vec<String>),
    Nguoi(Vec<String>),
}

fn nguoi_tho(tho: Option<&Value>) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let Some(v) = tho else {
        return out;
    };
    let items: Vec<&Value> = if let Some(arr) = v.as_array() {
        arr.iter().collect()
    } else {
        vec![v]
    };
    for x in items {
        if let Some(obj) = x.as_object() {
            if let Some(id) = obj.get("LookupId").and_then(|z| {
                z.as_str()
                    .map(String::from)
                    .or_else(|| z.as_i64().map(|n| n.to_string()))
            }) {
                let ten = obj
                    .get("LookupValue")
                    .and_then(|z| z.as_str())
                    .map(String::from);
                out.push((id, ten));
            }
        } else if let Some(s) = x.as_str().filter(|s| !s.is_empty()) {
            out.push((s.to_string(), None));
        } else if let Some(n) = x.as_i64() {
            out.push((n.to_string(), None));
        }
    }
    out
}

pub fn danh_ba(don: &[DonTeams], cots: &[CotList]) -> Vec<(String, String)> {
    let cot_nguoi: Vec<&str> = cots
        .iter()
        .filter(|c| c.loai == "personOrGroup")
        .map(|c| c.ten.as_str())
        .collect();
    let mut kq: HashMap<String, String> = HashMap::new();
    for d in don {
        for ten in &cot_nguoi {
            if let Some(tho) = d.tho.get(*ten) {
                for (id, ten_ng) in nguoi_tho(Some(tho)) {
                    if let Some(t) = ten_ng.filter(|s| !s.is_empty()) {
                        kq.insert(id, t);
                    }
                }
            }
        }
    }
    let mut ds: Vec<(String, String)> = kq.into_iter().collect();
    ds.sort_by(|a, b| a.1.cmp(&b.1));
    ds
}

pub fn doc_nguoi_cong_ty(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter(|u| u.get("accountEnabled").and_then(|x| x.as_bool()) != Some(false))
        .filter_map(|u| {
            let ten = u
                .get("displayName")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let mail = u
                .get("userPrincipalName")
                .or_else(|| u.get("mail"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if ten.is_empty() || mail.is_empty() {
                None
            } else {
                Some((ten, mail))
            }
        })
        .collect()
}

pub fn doc_nguoi_site(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    v.get("value")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter_map(|u| {
            let id = u
                .get("Id")
                .and_then(|x| {
                    x.as_i64()
                        .map(|n| n.to_string())
                        .or_else(|| x.as_str().map(String::from))
                })
                .unwrap_or_default();
            let mail = u
                .get("Email")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if id.is_empty() || mail.is_empty() {
                None
            } else {
                Some((id, mail))
            }
        })
        .collect()
}

pub fn gop_danh_ba(
    tu_don: &[(String, String)],
    cong_ty: &[(String, String)],
    site: &[(String, String)],
) -> Vec<(String, String)> {
    let mut ma_theo_email: HashMap<String, String> = HashMap::new();
    for (id, email) in site {
        ma_theo_email.insert(email.to_lowercase(), id.clone());
    }
    let mut kq: HashMap<String, String> = HashMap::new();
    for (id, ten) in tu_don {
        kq.insert(id.clone(), ten.clone());
    }
    for (ten, email) in cong_ty {
        let key = ma_theo_email
            .get(&email.to_lowercase())
            .cloned()
            .unwrap_or_else(|| format!("{CHUA_CO_MA}{email}"));
        kq.insert(key, ten.clone());
    }
    let mut ds: Vec<(String, String)> = kq.into_iter().collect();
    ds.sort_by(|a, b| a.1.cmp(&b.1));
    ds
}

pub fn co_nguoi(d: &DonTeams, cots: &[CotList], id: &str) -> bool {
    cots.iter()
        .filter(|c| c.loai == "personOrGroup")
        .any(|c| nguoi_tho(d.tho.get(&c.ten)).iter().any(|(x, _)| x == id))
}

pub fn gia_tri_form(c: &CotList, tho: Option<&Value>) -> GiaTriSua {
    match c.loai.as_str() {
        "personOrGroup" => GiaTriSua::Nguoi(nguoi_tho(tho).into_iter().map(|x| x.0).collect()),
        "dateTime" => GiaTriSua::Ngay(tho.and_then(|v| v.as_str()).and_then(doc_ngay)),
        "number" => {
            let so = tho.and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            });
            GiaTriSua::So(so)
        }
        "boolean" => GiaTriSua::Bool(tho.and_then(|v| v.as_bool()) == Some(true)),
        "choice" if c.chon_nhieu => {
            let ds = tho
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().filter(|s| !s.is_empty()).map(String::from))
                .collect();
            GiaTriSua::NhieuChu(ds)
        }
        _ => GiaTriSua::Chu(tho.and_then(|v| v.as_str()).unwrap_or("").to_string()),
    }
}

pub fn giong_nhau(a: &GiaTriSua, b: &GiaTriSua) -> bool {
    match (a, b) {
        (GiaTriSua::NhieuChu(x), GiaTriSua::NhieuChu(y))
        | (GiaTriSua::Nguoi(x), GiaTriSua::Nguoi(y)) => {
            let mut x1 = x.clone();
            let mut y1 = y.clone();
            x1.sort();
            y1.sort();
            x1 == y1
        }
        (GiaTriSua::Ngay(x), GiaTriSua::Ngay(y)) => {
            x.map(|d| d.format("%Y%m%d%H%M").to_string())
                == y.map(|d| d.format("%Y%m%d%H%M").to_string())
        }
        (GiaTriSua::Chu(x), GiaTriSua::Chu(y)) => x.trim() == y.trim(),
        (GiaTriSua::Chu(x), GiaTriSua::Trong) | (GiaTriSua::Trong, GiaTriSua::Chu(x)) => {
            x.trim().is_empty()
        }
        _ => a == b,
    }
}

pub fn doc_so(s: &str) -> Result<Option<f64>, String> {
    let s = s.trim().replace(',', ".");
    if s.is_empty() {
        return Ok(None);
    }
    s.parse::<f64>()
        .map(Some)
        .map_err(|_| format!("Không phải số hợp lệ: {s}"))
}

pub fn doc_gio(s: &str) -> Result<NaiveTime, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(NaiveTime::from_hms_opt(0, 0, 0).unwrap());
    }
    NaiveTime::parse_from_str(s, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(s, "%-H:%M"))
        .map_err(|_| "Giờ phải dạng HH:mm (vd 08:30)".to_string())
}

pub fn kiem_tra(c: &CotList, v: &GiaTriSua) -> Option<String> {
    if c.loai == "personOrGroup" {
        let ids = match v {
            GiaTriSua::Nguoi(x) => x.as_slice(),
            GiaTriSua::Trong => &[],
            _ => return Some(format!("{}: kiểu người không hợp lệ", c.tieu_de)),
        };
        if !c.chon_nhieu && ids.len() > 1 {
            return Some(format!("{}: chỉ chọn được 1 người", c.tieu_de));
        }
        if ids
            .iter()
            .any(|x| x.parse::<i64>().is_err() && !x.starts_with(CHUA_CO_MA))
        {
            return Some(format!("{}: mã người không hợp lệ", c.tieu_de));
        }
        return None;
    }
    if c.loai != "choice" || c.lua_chon.is_empty() {
        return None;
    }
    let chon: HashSet<&str> = c.lua_chon.iter().map(String::as_str).collect();
    match v {
        GiaTriSua::Trong => None,
        GiaTriSua::Chu(s) if s.is_empty() => None,
        GiaTriSua::Chu(s) => {
            if chon.contains(s.as_str()) {
                None
            } else {
                Some(format!(
                    "{}: \"{}\" không có trong danh sách lựa chọn",
                    c.tieu_de, s
                ))
            }
        }
        GiaTriSua::NhieuChu(ds) => ds.iter().find(|x| !chon.contains(x.as_str())).map(|la| {
            format!(
                "{}: \"{}\" không có trong danh sách lựa chọn",
                c.tieu_de, la
            )
        }),
        _ => None,
    }
}

pub fn body_sua_don(thay_doi: &[(&CotList, &GiaTriSua)]) -> String {
    let mut o = Map::new();
    for (c, v) in thay_doi {
        if c.loai == "personOrGroup" {
            let ids: Vec<String> = match v {
                GiaTriSua::Nguoi(x) => x.clone(),
                _ => Vec::new(),
            };
            let key = format!("{}LookupId", c.ten);
            if c.chon_nhieu {
                o.insert(
                    format!("{key}@odata.type"),
                    Value::String("Collection(Edm.String)".into()),
                );
                o.insert(
                    key,
                    Value::Array(ids.into_iter().map(Value::String).collect()),
                );
            } else {
                o.insert(
                    key,
                    ids.into_iter()
                        .next()
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                );
            }
            continue;
        }
        match v {
            GiaTriSua::Trong => {
                if c.chon_nhieu {
                    o.insert(
                        format!("{}@odata.type", c.ten),
                        Value::String("Collection(Edm.String)".into()),
                    );
                    o.insert(c.ten.clone(), Value::Array(Vec::new()));
                } else {
                    o.insert(c.ten.clone(), Value::Null);
                }
            }
            GiaTriSua::Chu(s) => {
                if s.trim().is_empty() && c.loai != "text" {
                    if c.chon_nhieu {
                        o.insert(
                            format!("{}@odata.type", c.ten),
                            Value::String("Collection(Edm.String)".into()),
                        );
                        o.insert(c.ten.clone(), Value::Array(Vec::new()));
                    } else {
                        o.insert(c.ten.clone(), Value::Null);
                    }
                } else {
                    let val = if c.loai == "text" {
                        s.trim_end().to_string()
                    } else {
                        s.clone()
                    };
                    o.insert(c.ten.clone(), Value::String(val));
                }
            }
            GiaTriSua::NhieuChu(ds) => {
                o.insert(
                    format!("{}@odata.type", c.ten),
                    Value::String("Collection(Edm.String)".into()),
                );
                o.insert(
                    c.ten.clone(),
                    Value::Array(ds.iter().cloned().map(Value::String).collect()),
                );
            }
            GiaTriSua::Ngay(None) => {
                o.insert(c.ten.clone(), Value::Null);
            }
            GiaTriSua::Ngay(Some(t)) => {
                let target = if c.co_gio {
                    *t
                } else {
                    let d0 = t.date_naive().and_hms_opt(0, 0, 0).unwrap();
                    Local.from_local_datetime(&d0).single().unwrap_or(*t)
                };
                let utc_str = target
                    .with_timezone(&Utc)
                    .format("%Y-%m-%dT%H:%M:%SZ")
                    .to_string();
                o.insert(c.ten.clone(), Value::String(utc_str));
            }
            GiaTriSua::So(None) => {
                o.insert(c.ten.clone(), Value::Null);
            }
            GiaTriSua::So(Some(n)) => {
                if let Some(num) = serde_json::Number::from_f64(*n) {
                    o.insert(c.ten.clone(), Value::Number(num));
                }
            }
            GiaTriSua::Bool(b) => {
                o.insert(c.ten.clone(), Value::Bool(*b));
            }
            GiaTriSua::Nguoi(_) => {}
        }
    }
    Value::Object(o).to_string()
}

pub fn phan_tich_lenh_set<'a>(
    cots: &'a [CotList],
    danh_ba_du: &[(String, String)],
    bieu_thuc: &str,
) -> Result<(&'a CotList, GiaTriSua), String> {
    let Some((cot_raw, val_raw)) = bieu_thuc.split_once('=') else {
        return Err(format!("Thiếu dấu '=' trong biểu thức sửa: {bieu_thuc}"));
    };
    let cot_tim = bo_dau(cot_raw);
    let cot = cots
        .iter()
        .find(|c| c.ten.eq_ignore_ascii_case(cot_raw.trim()) || bo_dau(&c.tieu_de) == cot_tim)
        .ok_or_else(|| format!("Không tìm thấy cột: {}", cot_raw.trim()))?;
    if !cot.sua_duoc() {
        return Err(format!(
            "Cột '{}' không cho sửa trực tiếp ({})",
            cot.tieu_de, cot.loai
        ));
    }
    let val_trim = val_raw.trim();
    let gia_tri = match cot.loai.as_str() {
        "personOrGroup" => {
            if val_trim.is_empty() {
                GiaTriSua::Nguoi(Vec::new())
            } else {
                let mut ids = Vec::new();
                for part in val_trim.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    if part.parse::<i64>().is_ok() || part.starts_with(CHUA_CO_MA) {
                        ids.push(part.to_string());
                    } else {
                        let p_norm = bo_dau(part);
                        let matched: Vec<_> = danh_ba_du
                            .iter()
                            .filter(|(_, ten)| {
                                bo_dau(ten) == p_norm || bo_dau(ten).contains(&p_norm)
                            })
                            .collect();
                        if matched.is_empty() {
                            return Err(format!("Không tìm thấy nhân viên '{part}' trong danh bạ"));
                        }
                        if matched.len() > 1 {
                            if let Some(exact) =
                                matched.iter().find(|(_, ten)| bo_dau(ten) == p_norm)
                            {
                                ids.push(exact.0.clone());
                            } else {
                                return Err(format!(
                                    "Tên '{part}' khớp nhiều người — hãy ghi đầy đủ hơn"
                                ));
                            }
                        } else {
                            ids.push(matched[0].0.clone());
                        }
                    }
                }
                GiaTriSua::Nguoi(ids)
            }
        }
        "boolean" => {
            let low = bo_dau(val_trim);
            let b = matches!(low.as_str(), "true" | "1" | "co" | "yes" | "on");
            GiaTriSua::Bool(b)
        }
        "number" => GiaTriSua::So(doc_so(val_trim)?),
        "dateTime" => {
            if val_trim.is_empty() {
                GiaTriSua::Ngay(None)
            } else if let Ok(d) = NaiveDate::parse_from_str(val_trim, "%d/%m/%Y")
                .or_else(|_| NaiveDate::parse_from_str(val_trim, "%Y-%m-%d"))
            {
                let dt = Local
                    .from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap())
                    .single();
                GiaTriSua::Ngay(dt)
            } else if let Some(dt) = NaiveDateTime::parse_from_str(val_trim, "%d/%m/%Y %H:%M")
                .or_else(|_| NaiveDateTime::parse_from_str(val_trim, "%Y-%m-%dT%H:%M"))
                .ok()
                .and_then(|n| Local.from_local_datetime(&n).single())
            {
                GiaTriSua::Ngay(Some(dt))
            } else if let Some(dt) = doc_ngay(val_trim) {
                GiaTriSua::Ngay(Some(dt))
            } else {
                return Err(format!(
                    "Ngày không hợp lệ (dùng dd/MM/yyyy hoặc yyyy-MM-dd): {val_trim}"
                ));
            }
        }
        "choice" if cot.chon_nhieu => {
            let ds = val_trim
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect();
            GiaTriSua::NhieuChu(ds)
        }
        _ => GiaTriSua::Chu(val_raw.to_string()),
    };
    if let Some(err) = kiem_tra(cot, &gia_tri) {
        return Err(err);
    }
    Ok((cot, gia_tri))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tao_body_sua_don_lookup_va_choice() {
        let c_ng = CotList {
            ten: "TK".into(),
            tieu_de: "Người triển khai".into(),
            loai: "personOrGroup".into(),
            chon_nhieu: false,
            ..Default::default()
        };
        let c_tt = CotList {
            ten: "TT".into(),
            tieu_de: "Trạng thái".into(),
            loai: "choice".into(),
            lua_chon: vec!["Đang triển khai".into(), "Đang check".into()],
            ..Default::default()
        };
        let v1 = GiaTriSua::Nguoi(vec!["15".into()]);
        let v2 = GiaTriSua::Chu("Đang check".into());
        let json = body_sua_don(&[(&c_ng, &v1), (&c_tt, &v2)]);
        let parsed: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["TKLookupId"], "15");
        assert_eq!(parsed["TT"], "Đang check");
    }
}
