//! Search of the Orders tab (G15 điều 4.3, 5, 8): `truy_van.tim` runs `kho tim` and hands the ids
//! to the `ID In` query; while the store is missing or being built the search is a temporary
//! `Contains` on SharePoint. Also starts the background sync (first build, tab open, old store).

use crate::kho_nen::{doc_loi, dong_bo_nen};
use serde_json::{Value, json};
use std::path::Path;
use teams_graph::graph_client::GraphClient;
use teams_graph::kho::{self, Kho, TIM_TOI_DA};
use teams_graph::nguon::{Nguon, Vai};
use teams_graph::tai_khoan::TaiKhoan;
use teams_graph::truy_van_tim::{IDS_TOI_DA, dk_ids, dk_tam};

/// What the query adds for a search or an `ids` list.
#[derive(Default)]
pub struct Tim {
    /// Extra `Where` conditions, ANDed with the view.
    pub them: Vec<String>,
    /// Ids to show, in rank order (from `ids` or from the store). `None`: not an id query.
    pub ids: Option<Vec<i64>>,
    /// Nothing can match: answer with no rows and do not ask SharePoint.
    pub rong: bool,
    /// The `tim` object of the answer, when a search was asked.
    pub info: Option<Value>,
    /// The search is the temporary one (the answer takes `tong` from SharePoint).
    pub tam: bool,
}

fn doc_ids(v: Option<&Value>) -> Result<Option<Vec<i64>>, String> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let ds = v.as_array().ok_or("`ids` phải là một danh sách")?;
    let mut ra: Vec<i64> = Vec::new();
    for x in ds {
        let id = x
            .as_i64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))
            .filter(|i| *i > 0)
            .ok_or("`ids` chỉ nhận số `id` của đơn")?;
        if !ra.contains(&id) {
            ra.push(id);
        }
    }
    if ra.len() > IDS_TOI_DA {
        return Err(format!(
            "`ids` tối đa {IDS_TOI_DA} đơn (SharePoint chỉ nhận chừng đó trong `ID In`)"
        ));
    }
    Ok((!ra.is_empty()).then_some(ra))
}

fn doc_tim(v: Option<&Value>) -> Result<Option<(String, Vec<String>)>, String> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let chuoi = v["chuoi"].as_str().unwrap_or("").trim().to_string();
    let nguoi = match v.get("nguoi").filter(|n| !n.is_null()) {
        None => vec![],
        Some(n) => n
            .as_array()
            .ok_or("`tim.nguoi` phải là một danh sách tên")?
            .iter()
            .map(|t| {
                t.as_str()
                    .map(str::to_string)
                    .ok_or("`tim.nguoi` chỉ nhận tên")
            })
            .collect::<Result<_, _>>()?,
    };
    Ok((!chuoi.is_empty() || !nguoi.is_empty()).then_some((chuoi, nguoi)))
}

/// Whether `Contains` on the note column works on this list (G15 N7): asked once, then kept in
/// `kho-tim-tam.json` (keyed by a hash of the list id).
fn chu_y_tim_duoc(
    gc: &GraphClient,
    rt: &tokio::runtime::Runtime,
    nguon: &Nguon,
    thu_muc: &Path,
    cot: &str,
) -> bool {
    let tep = thu_muc.join("kho-tim-tam.json");
    let khoa = kho::khoa(&nguon.list_id, "");
    let mut so: serde_json::Map<String, Value> = std::fs::read_to_string(&tep)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if let Some(b) = so.get(&khoa).and_then(Value::as_bool) {
        return b;
    }
    let Some(dk) = dk_tam("a", Some(cot)) else {
        return false;
    };
    let xml = format!("<View><Query><Where>{dk}</Where></Query><RowLimit>1</RowLimit></View>");
    let ket = match rt.block_on(gc.doc_trang_xem(nguon, &xml, "")) {
        Ok(_) => true,
        // SharePoint refused the filter: remember it. Anything else (offline, sign-in) may pass.
        Err(e) if e.msg().starts_with("Graph 400") => false,
        Err(_) => return false,
    };
    so.insert(khoa, json!(ket));
    let _ = std::fs::write(tep, Value::Object(so).to_string());
    ket
}

#[allow(clippy::too_many_arguments)]
pub fn chuan_bi(
    tv: &Value,
    gc: &GraphClient,
    rt: &tokio::runtime::Runtime,
    nguon: &Nguon,
    tk: &TaiKhoan,
    thu_muc: &Path,
    trang_dau: bool,
) -> Result<Tim, String> {
    let ids = doc_ids(tv.get("ids"))?;
    let tim = doc_tim(tv.get("tim"))?;
    if ids.is_some() && tv.get("tim").is_some_and(|t| !t.is_null()) {
        return Err("`ids` và `tim` không đi cùng nhau".into());
    }
    // The store as it is now; a store that cannot be opened counts as not built.
    let mut kho = if kho::co_tep(thu_muc) {
        Kho::mo(thu_muc, &nguon.list_id, &nguon.ten, &tk.nhan, &nguon.vai).ok()
    } else {
        None
    };
    let tt = kho.as_mut().and_then(|k| k.trang_thai().ok());
    let dang_lap = tt.as_ref().is_none_or(|t| t.dang_lap);
    let cap_nhat = tt.as_ref().and_then(|t| t.cap_nhat.clone());
    let cu = kho::cu(cap_nhat.as_deref());
    if trang_dau {
        if dang_lap {
            dong_bo_nen(nguon, tk, true, false);
        } else if cu || tv["mo_tab"].as_bool() == Some(true) {
            dong_bo_nen(nguon, tk, false, false);
        }
    }
    if let Some(ids) = ids {
        return Ok(Tim {
            them: vec![dk_ids(&ids)],
            ids: Some(ids),
            ..Tim::default()
        });
    }
    let Some((chuoi, nguoi)) = tim else {
        return Ok(Tim::default());
    };
    if !dang_lap && let Some(k) = kho.as_mut() {
        let r = k.tim(&chuoi, &nguoi, TIM_TOI_DA)?;
        let mut info = json!({
            "tong": r.tong, "bi_cat": r.bi_cat, "tam": false, "dang_lap": false,
            "cu": cu, "ids": r.ids,
        });
        if let Some(l) = doc_loi(thu_muc, k.khoa()) {
            info["loi_dong_bo"] = l;
        }
        return Ok(Tim {
            them: if r.ids.is_empty() {
                vec![]
            } else {
                vec![dk_ids(&r.ids)]
            },
            rong: r.ids.is_empty(),
            ids: Some(r.ids),
            info: Some(info),
            tam: false,
        });
    }
    // Store missing or being built: look in the code and the note on SharePoint. People cannot be
    // searched by name until the store is done, so a search by name alone finds nothing.
    let cot_chu_y = nguon
        .vai
        .get(&Vai::ChuY)
        .filter(|c| chu_y_tim_duoc(gc, rt, nguon, thu_muc, c));
    let dk = dk_tam(&chuoi, cot_chu_y.map(String::as_str));
    let mut info = json!({
        "tong": null, "bi_cat": false, "tam": true, "dang_lap": true, "cu": true,
    });
    if let Some(l) = doc_loi(thu_muc, &kho::khoa(&nguon.list_id, &tk.nhan)) {
        info["loi_dong_bo"] = l;
    }
    Ok(Tim {
        rong: dk.is_none(),
        them: dk.into_iter().collect(),
        info: Some(info),
        tam: true,
        ..Tim::default()
    })
}

/// Rows in the rank of `ids` (the order of the search), the page `[de, de + lo)`, the offset of
/// the next page, and the count of all rows.
pub fn xep_hang(
    dong: Vec<Value>,
    ids: &[i64],
    de: usize,
    lo: usize,
) -> (Vec<Value>, Option<usize>, usize) {
    let hang = |r: &Value| {
        r["ID"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .and_then(|i| ids.iter().position(|x| *x == i))
            .unwrap_or(usize::MAX)
    };
    let mut dong = dong;
    dong.sort_by_key(hang);
    let tong = dong.len();
    let trang: Vec<Value> = dong.into_iter().skip(de).take(lo).collect();
    let tiep = (de + lo < tong).then_some(de + lo);
    (trang, tiep, tong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_checked() {
        assert_eq!(
            doc_ids(Some(&json!([3, "1", 3]))).unwrap(),
            Some(vec![3, 1])
        );
        assert_eq!(doc_ids(Some(&json!([]))).unwrap(), None);
        assert!(doc_ids(Some(&json!(["x"]))).is_err());
        let nhieu: Vec<i64> = (1..=501).collect();
        assert!(doc_ids(Some(&json!(nhieu))).is_err());
    }

    #[test]
    fn rank_order_pages() {
        let r = |i: &str| json!({"ID": i});
        let (p, tiep, tong) = xep_hang(vec![r("1"), r("2"), r("3")], &[3, 1, 2], 0, 2);
        assert_eq!((p, tiep, tong), (vec![r("3"), r("1")], Some(2), 3));
    }
}
