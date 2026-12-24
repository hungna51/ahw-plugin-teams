//! `teams-plugin tab tag [nguon]`: the quick-filter tags of the Orders tab (G14 v2 điều 10, 11,
//! `docs/hop-dong-tab-don.md`). `thao_tac` is `ds`, `dem`, `tao`, `sua`, `an`, `khoi-phuc` or
//! `thu-tu`. Also `chon_tag`, which turns `truy_van.tag` into the extra filter of a query.

use crate::tab_bang_don::{doc_vao, trang_thai_xong};
use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::mo_client;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::SystemTime;
use teams_graph::bieu_mau::{Cot, bieu_mau_tai};
use teams_graph::che_do_luu::SoLuu;
use teams_graph::nguon::{Nguon, SoNguon, Vai};
use teams_graph::song_song::chay_song_song;
use teams_graph::tag::{self, BO_MAC_DINH, MAU, Rieng, SoTag, Tag, doc_bo};
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};
use teams_graph::truy_van::{BoBa, CtxXml, LocCot, viewxml};

/// The sources whose default tags come one per status, unless the setting says otherwise.
const NGUON_THEO_TRANG_THAI: &str = "Báo giá";

fn cai_dat(khoa: &str) -> Option<String> {
    std::env::var(format!("AHW_SETTING_{khoa}"))
        .ok()
        .filter(|v| !v.trim().is_empty())
}

/// The default tags of the source (settings `tag_mac_dinh`, `nguon_tag_theo_trang_thai`).
fn mac_dinh(n: &Nguon, cots: &[Cot]) -> Vec<Tag> {
    let theo = cai_dat("NGUON_TAG_THEO_TRANG_THAI").unwrap_or_else(|| NGUON_THEO_TRANG_THAI.into());
    let k = |s: &str| teams_graph::parse_graph::bo_dau(s.trim()).to_lowercase();
    let theo_tt = theo.split([',', ';']).any(|x| k(x) == k(&n.ten));
    let bo = doc_bo(&cai_dat("TAG_MAC_DINH").unwrap_or_else(|| BO_MAC_DINH.into()));
    tag::mac_dinh(n, cots, theo_tt, &bo)
}

/// The tags of one source and account as the user sees them; a corrupt file reads as empty and
/// is named in the second value (the file is not touched).
fn nap(
    n: &Nguon,
    nhan: &str,
    cots: &[Cot],
    thu_muc: &Path,
) -> (Vec<Tag>, Vec<Tag>, Rieng, Option<String>) {
    let (so, loi) = match SoTag::doc(thu_muc) {
        Ok(s) => (s, None),
        Err(e) => (SoTag::default(), Some(e)),
    };
    let mac = mac_dinh(n, cots);
    let r = so.cua(&n.list_id, nhan);
    let hien = r.hien(&mac, cots);
    (mac, hien, r, loi)
}

/// `truy_van.tag`: names of tags to the column and filters they make (AND-ed with the view).
pub(crate) fn chon_tag(
    tv: &Value,
    n: &Nguon,
    nhan: &str,
    cots: &[Cot],
    thu_muc: &Path,
) -> Result<Option<(String, Vec<LocCot>)>, String> {
    let Some(ds) = tv.get("tag").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let ten = ds
        .as_array()
        .ok_or("`tag` phải là danh sách tên tag")?
        .iter()
        .map(|x| {
            x.as_str()
                .map(str::to_string)
                .ok_or("`tag` phải là danh sách tên tag")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if ten.is_empty() {
        return Ok(None);
    }
    let (_, hien, _, loi_tep) = nap(n, nhan, cots, thu_muc);
    tag::chon(&hien, &ten).map_err(|e| match loi_tep {
        Some(l) => format!("{e} (không đọc được tag đã lưu: {l})"),
        None => e,
    })
}

/// One order-count query per tag, over the current view only (no search, no Filters): the
/// count SharePoint gives for the view and the tag. `Tất cả` counts the view itself.
fn dem(
    gc: &teams_graph::graph_client::GraphClient,
    rt: &tokio::runtime::Runtime,
    n: &Nguon,
    cots: &[Cot],
    hien: &[Tag],
    che_do: &str,
    so: &SoLuu,
) -> Result<(Map<String, Value>, Vec<String>), String> {
    let vao = doc_vao(&json!({ "che_do_xem": che_do }), n, cots, so)?;
    let mut ghi_chu = vao.ghi_chu;
    let mut ba = BoBa {
        nhom: vec![],
        sap_xep: None,
        ..vao.ba
    };
    let xong = trang_thai_xong();
    let ctx = CtxXml {
        trang_thai: n.cot(Vai::TrangThai),
        xong: &xong,
    };
    let mut xs: Vec<Result<String, String>> = Vec::new();
    for t in hien {
        ba.tag = t.loc.clone().map(|l| (t.cot.clone(), vec![l]));
        xs.push(viewxml(&ba, &["ID".to_string()], cots, &ctx, 1));
    }
    // Up to 8 counts at once; each tag is its own aggregate query (see the contract).
    let fs: Vec<_> = xs
        .iter()
        .map(|x| async move {
            match x {
                Ok(xml) => gc.doc_trang_xem(n, xml, "").await.map_err(|e| e.msg()),
                Err(e) => Err(e.clone()),
            }
        })
        .collect();
    let kq = rt.block_on(chay_song_song(fs, 8));
    let mut ra = Map::new();
    // One cause for all of them is said once.
    let mut loi: Vec<(&String, String)> = Vec::new();
    for (t, k) in hien.iter().zip(kq) {
        let v = match k {
            Ok(tr) => match tr.tong {
                Some(c) => json!(c),
                // No rows means no order matches; rows without a count is not a zero.
                None if tr.dong.is_empty() => json!(0),
                None => {
                    ghi_chu.push(format!("Tag `{}`: SharePoint không báo số đếm", t.ten));
                    Value::Null
                }
            },
            Err(e) => {
                loi.push((&t.ten, e));
                Value::Null
            }
        };
        ra.insert(t.ten.clone(), v);
    }
    if let [mot, con @ ..] = &loi[..]
        && !con.is_empty()
        && con.iter().all(|(_, e)| e == &mot.1)
    {
        ghi_chu.push(format!("Không đếm được các tag: {}", mot.1));
    } else {
        ghi_chu.extend(loi.iter().map(|(t, e)| format!("Tag `{t}`: {e}")));
    }
    Ok((ra, ghi_chu))
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), args.first().copied())?;
    // Like the tab itself: the default account of the workflow.
    let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
    let (gc, rt) = mo_client(tk)?;
    let mo_ta = rt
        .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
        .map_err(|e| e.msg())?;
    let cots = &mo_ta.cot;
    let (mac, mut hien, mut r, loi_tep) = nap(nguon, &tk.nhan, cots, &thu_muc);
    let mut ghi_chu: Vec<String> = loi_tep.iter().cloned().collect();
    let chu = |k: &str| stdin[k].as_str().map(str::to_string);
    let thao_tac = stdin["thao_tac"].as_str().unwrap_or("ds").replace('_', "-");
    let mut thong_bao = String::new();
    let mut so_dem = None;
    // Changes read the file strictly: a corrupt file is not written over.
    let ghi = |r: Rieng| -> Result<(), String> {
        let mut so = SoTag::doc(&thu_muc)?;
        so.dat(&nguon.list_id, &tk.nhan, r);
        so.ghi(&thu_muc)
    };
    match thao_tac.as_str() {
        "ds" => {}
        "dem" => {
            let che = chu("che_do_xem").unwrap_or_else(|| "ALL".into());
            let so = SoLuu::doc(&thu_muc).unwrap_or_default();
            let (d, gc_dem) = dem(&gc, &rt, nguon, cots, &hien, &che, &so)?;
            ghi_chu.extend(gc_dem);
            so_dem = Some(d);
        }
        "tao" => {
            let ten = chu("ten").unwrap_or_default();
            r.tao(
                &mac,
                cots,
                &ten,
                &chu("mau").unwrap_or_default(),
                &stdin["loc"],
            )?;
            ghi(r.clone())?;
            thong_bao = format!("Đã tạo tag `{}`.", ten.trim());
        }
        "sua" => {
            let ten = chu("ten").unwrap_or_default();
            r.sua(
                &mac,
                &hien,
                &ten,
                chu("ten_moi").as_deref(),
                chu("mau").as_deref(),
            )?;
            ghi(r.clone())?;
            thong_bao = format!("Đã sửa tag `{}`.", chu("ten_moi").unwrap_or(ten));
        }
        "an" => {
            let ten = chu("ten").unwrap_or_default();
            let la_mac_dinh = tag::tim_tag(&hien, &ten).is_ok_and(Tag::mac_dinh);
            r.an_xoa(&hien, &ten)?;
            ghi(r.clone())?;
            thong_bao = format!("Đã {} tag `{ten}`.", if la_mac_dinh { "ẩn" } else { "xóa" });
        }
        "khoi-phuc" => {
            r.khoi_phuc();
            ghi(r.clone())?;
            thong_bao = "Đã khôi phục các tag mặc định.".into();
        }
        "thu-tu" => {
            let ds: Vec<String> = stdin["ten"]
                .as_array()
                .ok_or("`ten` phải là danh sách tên tag theo thứ tự mới")?
                .iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect();
            r.dat_thu_tu(&hien, &ds)?;
            ghi(r.clone())?;
            thong_bao = "Đã đổi thứ tự tag.".into();
        }
        t => {
            return Err(format!(
                "Thao tác `{t}` không có (ds, dem, tao, sua, an, khoi-phuc, thu-tu)"
            ));
        }
    }
    if thao_tac != "ds" && thao_tac != "dem" {
        hien = r.hien(&mac, cots);
    }
    let an: Vec<String> = mac
        .iter()
        .skip(1)
        .filter(|t| !hien.iter().any(|h| h.goc == t.goc))
        .map(|t| t.ten.clone())
        .collect();
    let mut ra = json!({
        "view": "tag_ds",
        "nguon": nguon.ten,
        "tag": hien.iter().map(Tag::json).collect::<Vec<_>>(),
        "an": an,
        "bang_mau": MAU,
        "thong_bao": thong_bao,
        "ghi_chu": ghi_chu,
    });
    if let Some(d) = so_dem {
        ra["dem"] = Value::Object(d);
    }
    Ok(ra)
}
