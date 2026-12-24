//! The Orders tab as data (G14 v2, `docs/hop-dong-tab-don.md`): AHW sends a query under
//! `truy_van`, the plugin answers with the column definitions, the rows (and group rows) of one
//! page, and a cursor. Group, sort and filter run in SharePoint. Also `tab che-do-xem-luu`,
//! which saves, renames and deletes the views of the user.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::{cot_cua_dong, mo_client, o_giau};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;
use teams_graph::bieu_mau::{Cot, bieu_mau_tai};
use teams_graph::bieu_thuc::{BoiCanh, bay_gio_may, lay_bieu_thuc, mau_dong};
use teams_graph::che_do_luu::{ALL, SoLuu};
use teams_graph::che_do_xem::{gia_tri, o_chu as o_chu_sp};
use teams_graph::graph_client::GraphClient;
use teams_graph::nguon::{Nguon, SoNguon, Vai};
use teams_graph::quy_tac_mau::{
    cot_can_doc, doc_tu_json as doc_quy_tac_json, ds_json as mau_ds_json, quy_tac_mau,
};
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, thu_muc_du_lieu};
use teams_graph::truy_van::{
    BoBa, CtxXml, LO_MAC_DINH, LO_TOI_DA, Muc, TRANG_THAI_XONG, Trang, ViTri, dau_van_tay,
    doc_gia_tri_cot, gia_tri_lua_chon, kiem_con_tro, nhieu_gt, viewxml, viewxml_gia_tri_cot,
    viewxml_nhom, xep_muc, xep_trang_nhieu,
};
use teams_graph::truy_van_tim::them_vao_xml;

type Rt = tokio::runtime::Runtime;

/// The FieldKind name AHW draws a column with.
fn kieu_ra(c: &Cot) -> &'static str {
    match c.kieu.as_str() {
        "text" => "text",
        "multiline" => "multiline",
        "number" | "integer" | "counter" => "number",
        "date" => "date",
        "datetime" => "datetime",
        "choice" | "boolean" if !c.nhieu => "choice",
        "choice" | "multichoice" => "multichoice",
        "person" => "person",
        "link" => "link",
        "attachments" => "files",
        _ => "text",
    }
}

pub(crate) fn dinh_nghia(c: &Cot) -> Value {
    let kieu = kieu_ra(c);
    let mut v = json!({
        "ten": c.ten, "ten_hien": c.nhan, "kieu": kieu,
        "nhieu": c.nhieu || kieu == "multichoice",
    });
    if matches!(kieu, "choice" | "multichoice") {
        let gt: Vec<String> = if c.kieu == "boolean" {
            vec!["Có".into(), "Không".into()]
        } else {
            let mut g = c.gia_tri.clone();
            g.extend(
                c.lua_chon
                    .iter()
                    .map(|l| l.gia_tri.clone())
                    .filter(|x| !c.gia_tri.contains(x)),
            );
            g
        };
        v["lua_chon"] = gt
            .iter()
            .map(|g| json!({"gia_tri": g, "mau": c.mau_lua_chon(g)}))
            .collect();
    }
    if let Some(m) = &c.mau_nguoi {
        v["mau_nguoi"] = json!(m);
    }
    v
}

/// `ALL`, then the saved views, each with its triple, `mac_dinh` flag and colour rules.
fn ds_che_do(n: &Nguon, so: &SoLuu, cots: Option<&[Cot]>) -> Vec<Value> {
    let md_raw = so.mac_dinh_cua(&n.list_id);
    let md = if md_raw == ALL || so.cua(&n.list_id).iter().any(|v| v.ten == md_raw) {
        md_raw
    } else {
        ALL
    };
    let mut ds = vec![json!({
        "ten": ALL,
        "co_san": true,
        "mac_dinh": md == ALL,
        "ba": BoBa::default().json(),
        "mau": mau_ds_json(so.mau_cua(&n.list_id, ALL), cots),
    })];
    ds.extend(so.cua(&n.list_id).iter().map(|v| {
        json!({
            "ten": v.ten,
            "co_san": false,
            "mac_dinh": md == v.ten,
            "ba": {"nhom": v.nhom, "sap_xep": v.sap_xep, "loc": v.loc},
            "mau": mau_ds_json(&v.mau, cots),
        })
    }));
    ds
}

/// The cursor: where SharePoint goes on, the groups the page ended in, and the fingerprint of
/// the query it belongs to.
fn ma_hoa_con_tro(vt: &ViTri, dau: &str) -> String {
    let (gi, href, nhom, bo) = vt;
    json!({"i": gi, "h": href, "g": nhom, "s": bo, "x": dau}).to_string()
}

/// Group index (multi-value grouping, else 0), `NextHref`, labels, fingerprint.
type ConTro = (ViTri, String);

fn giai_con_tro(s: &str) -> Result<ConTro, String> {
    let loi = || "`con_tro` không hợp lệ".to_string();
    let v: Value = serde_json::from_str(s).map_err(|_| loi())?;
    let h = v["h"].as_str().ok_or_else(loi)?;
    kiem_con_tro(h)?;
    let g = v["g"]
        .as_array()
        .ok_or_else(loi)?
        .iter()
        .map(|x| x.as_str().map(str::to_string).ok_or_else(loi))
        .collect::<Result<_, _>>()?;
    let x = v["x"].as_str().ok_or_else(loi)?;
    let i = v["i"].as_u64().unwrap_or(0) as usize;
    let s = v["s"].as_u64().unwrap_or(0) as usize;
    Ok(((i, h.to_string(), g, s), x.to_string()))
}

/// The statuses that mean done: the plugin setting `trang_thai_xong` (names split at `,` or
/// `;`), else the default two.
pub(crate) fn trang_thai_xong() -> Vec<String> {
    match std::env::var("AHW_SETTING_TRANG_THAI_XONG") {
        Ok(v) if !v.trim().is_empty() => v
            .split([',', ';'])
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        _ => TRANG_THAI_XONG.iter().map(|x| x.to_string()).collect(),
    }
}

/// The columns of the table: those of the default SharePoint view, else the role columns.
fn cot_hien(sp: &[teams_graph::che_do_xem::CheDoSp], n: &Nguon, cots: &[Cot]) -> Vec<String> {
    let mut ds: Vec<String> = sp
        .iter()
        .find(|v| v.mac_dinh)
        .or(sp.first())
        .map(|v| {
            v.cot
                .iter()
                .filter(|c| c.starts_with("LinkTitle") || cots.iter().any(|x| &x.ten == *c))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    if ds.is_empty() {
        ds.push("Title".into());
        ds.extend(n.vai.values().cloned());
    }
    ds
}

pub(crate) struct Vao {
    che_do: String,
    pub(crate) ba: BoBa,
    lo: usize,
    con_tro: Option<ConTro>,
    pub(crate) ghi_chu: Vec<String>,
}

pub(crate) fn doc_vao(tv: &Value, n: &Nguon, cots: &[Cot], so: &SoLuu) -> Result<Vao, String> {
    let mut ghi_chu = Vec::new();
    let mac_dinh = so.mac_dinh_cua(&n.list_id);
    let ten = tv["che_do_xem"].as_str().unwrap_or(mac_dinh);
    let resolve_default = |ghi_chu: &mut Vec<String>| -> (String, BoBa) {
        if mac_dinh == ALL {
            return (ALL.to_string(), BoBa::default());
        }
        if let Some(v) = so.cua(&n.list_id).iter().find(|v| v.ten == mac_dinh) {
            match v.ba(cots) {
                Ok(b) => (mac_dinh.to_string(), b),
                Err(e) => {
                    ghi_chu.push(format!(
                        "Chế độ xem `{mac_dinh}` không dùng được ({e}), đang hiện ALL."
                    ));
                    (ALL.to_string(), BoBa::default())
                }
            }
        } else {
            ghi_chu.push(format!(
                "Không còn chế độ xem mặc định `{mac_dinh}`, đang hiện ALL."
            ));
            (ALL.to_string(), BoBa::default())
        }
    };
    let (mut che_do, mut ba) = if ten == ALL {
        (ALL.to_string(), BoBa::default())
    } else if let Some(v) = so.cua(&n.list_id).iter().find(|v| v.ten == ten) {
        match v.ba(cots) {
            Ok(b) => (ten.to_string(), b),
            Err(e) => {
                ghi_chu.push(format!(
                    "Chế độ xem `{ten}` không dùng được ({e}), đang hiện ALL."
                ));
                (ALL.to_string(), BoBa::default())
            }
        }
    } else if ten == mac_dinh {
        resolve_default(&mut ghi_chu)
    } else {
        let (fb_name, fb_ba) = resolve_default(&mut ghi_chu);
        ghi_chu.push(format!(
            "Không còn chế độ xem `{ten}`, đang hiện {fb_name}."
        ));
        (fb_name, fb_ba)
    };
    ba.ghi_de(tv, cots)?;
    // A saved view may group by a column that cannot be grouped now.
    if let Err(e) = ba.kiem_nhom(cots) {
        ghi_chu.push(format!(
            "Chế độ xem `{che_do}` không dùng được ({e}), đang hiện ALL."
        ));
        (che_do, ba) = (ALL.to_string(), BoBa::default());
    }
    ba.ghi_de(tv, cots)?;
    let lo = match tv.get("lo").filter(|v| !v.is_null()) {
        None => LO_MAC_DINH,
        Some(v) => v
            .as_u64()
            .filter(|l| (1..=LO_TOI_DA as u64).contains(l))
            .ok_or(format!("`lo` phải từ 1 đến {LO_TOI_DA}"))? as usize,
    };
    let con_tro = match tv.get("con_tro").filter(|v| !v.is_null()) {
        None => None,
        Some(v) => Some(giai_con_tro(v.as_str().ok_or("`con_tro` không hợp lệ")?)?),
    };
    Ok(Vao {
        che_do,
        ba,
        lo,
        con_tro,
        ghi_chu,
    })
}

pub(crate) fn tra_loi(
    gc: &GraphClient,
    rt: &Rt,
    nguon: &Nguon,
    tk: &TaiKhoan,
    so_nguon: &SoNguon,
    thu_muc: &Path,
    stdin: &Value,
) -> Result<Value, String> {
    let mo_ta = rt
        .block_on(bieu_mau_tai(gc, nguon, thu_muc, SystemTime::now()))
        .map_err(|e| e.msg())?;
    let cots = &mo_ta.cot;
    let mut loi_tep = None;
    let so = SoLuu::doc(thu_muc).unwrap_or_else(|e| {
        loi_tep = Some(e);
        SoLuu::default()
    });
    if let Some(cot) = stdin["truy_van"]["gia_tri_cot"].as_str() {
        let xml = viewxml_gia_tri_cot(cot, cots)?;
        let t = rt
            .block_on(gc.doc_trang_xem(nguon, &xml, ""))
            .map_err(|e| e.msg())?;
        let gt = doc_gia_tri_cot(&t.dong, cot);
        return Ok(json!({
            "view": "gia_tri_cot",
            "nguon": nguon.ten,
            "cot": cot,
            "gia_tri": gt.iter().map(|(g, n)| json!({"gia_tri": g, "so_don": n})).collect::<Vec<_>>(),
            "du": t.tiep.is_none() && gt.len() < teams_graph::truy_van::TOI_DA_GIA_TRI_COT,
        }));
    }
    let mut vao = doc_vao(&stdin["truy_van"], nguon, cots, &so)?;
    vao.ghi_chu.extend(loi_tep);
    vao.ba.tag = crate::tab_tag::chon_tag(&stdin["truy_van"], nguon, &tk.nhan, cots, thu_muc)?;
    let sp = rt.block_on(gc.doc_che_do_sp(nguon)).unwrap_or_default();
    let hien = cot_hien(&sp, nguon, cots);
    let qt = so.mau_cua(&nguon.list_id, &vao.che_do);
    // Include hidden columns needed by active colour rules without adding them to the displayed table.
    let mut doc_cot = hien.clone();
    for c in cot_can_doc(qt, cots) {
        if !doc_cot.contains(&c) {
            doc_cot.push(c);
        }
    }
    let xong = trang_thai_xong();
    let ctx = CtxXml {
        trang_thai: nguon.cot(Vai::TrangThai),
        xong: &xong,
    };
    let tim = crate::tab_tim::chuan_bi(
        &stdin["truy_van"],
        gc,
        rt,
        nguon,
        tk,
        thu_muc,
        vao.con_tro.is_none(),
    )?;
    // Search order: with ids and no sort or group, rows come in the rank of the ids (G15 điều 8).
    let hang = tim
        .ids
        .as_deref()
        .filter(|_| vao.ba.sap_xep.is_none() && vao.ba.nhom.is_empty());
    let them = |x: Result<String, String>| x.map(|x| them_vao_xml(&x, &tim.them));
    let lo_sql = hang.map_or(vao.lo, |i| i.len().max(1));
    let xml = them(viewxml(&vao.ba, &doc_cot, cots, &ctx, lo_sql))?;
    let dau = dau_van_tay(&xml);
    let (vt, x) = vao.con_tro.clone().unwrap_or_default();
    let (_, href, truoc, _) = &vt;
    if vao.con_tro.is_some() && x != dau {
        return Err("`con_tro` không hợp lệ".into());
    }
    let lay = |xml: &str, h: &str| -> Result<Trang, String> {
        if tim.rong {
            return Ok(Trang {
                dong: vec![],
                tiep: None,
                tong: Some(0),
            });
        }
        rt.block_on(gc.doc_trang_xem(nguon, xml, h))
            .map_err(|e| e.msg())
    };
    let co_nhom = !vao.ba.nhom.is_empty();
    let cot_nhieu = vao
        .ba
        .nhom
        .first()
        .and_then(|c| cots.iter().find(|x| &x.ten == c))
        .filter(|c| nhieu_gt(c));
    let goc: Vec<Value>;
    let muc: Vec<Muc>;
    let tiep: Option<ViTri>;
    let tong: Option<usize>;
    if let Some(c) = cot_nhieu {
        // One query per value; the total is the orders that match, each counted once.
        let mut gt = gia_tri_lua_chon(c);
        gt.push(String::new());
        (goc, muc, tiep) =
            xep_trang_nhieu(&gt, &vao.ba.nhom[1..], vao.lo, vt.clone(), |g, h, lo| {
                lay(
                    &them(viewxml_nhom(&vao.ba, &doc_cot, cots, &ctx, lo, &gt[g]))?,
                    h,
                )
            })?;
        let khong = BoBa {
            nhom: vec![],
            ..vao.ba.clone()
        };
        // AHW keeps the total of the first page.
        tong = if vao.con_tro.is_some() {
            None
        } else {
            lay(&them(viewxml(&khong, &doc_cot, cots, &ctx, 1))?, "")?.tong
        };
    } else {
        let mut trang = lay(&xml, if hang.is_some() { "" } else { href })?;
        let mut tiep_hang = None;
        if let Some(ids) = hang {
            // The cursor of a ranked page is its offset: `?rank=N`.
            let de = match (vao.con_tro.is_some(), href.strip_prefix("?rank=")) {
                (false, _) => 0,
                (true, n) => n
                    .and_then(|n| n.parse().ok())
                    .ok_or("`con_tro` không hợp lệ")?,
            };
            let (d, t, n) = crate::tab_tim::xep_hang(trang.dong, ids, de, vao.lo);
            trang.dong = d;
            trang.tong = (de == 0).then_some(n);
            tiep_hang = t.map(|o| format!("?rank={o}"));
            trang.tiep = None;
        }
        let cuoi: Vec<String>;
        if co_nhom {
            (muc, cuoi) = xep_muc(&trang.dong, &vao.ba.nhom, truoc);
        } else {
            muc = (0..trang.dong.len())
                .map(|chi_so| Muc::Don {
                    chi_so,
                    nhom: vec![],
                })
                .collect();
            cuoi = vec![];
        }
        // Without a next page the page holds every order left, so it can count them itself.
        tong = trang.tong.or_else(|| {
            (trang.tiep.is_none() && vao.con_tro.is_none()).then(|| {
                let mut ids: Vec<&str> =
                    trang.dong.iter().filter_map(|r| r["ID"].as_str()).collect();
                ids.sort_unstable();
                ids.dedup();
                ids.len()
            })
        });
        tiep = tiep_hang.or(trang.tiep).map(|h| (0, h, cuoi, 0));
        goc = trang.dong;
    }

    let dinh_dang = sp
        .iter()
        .find(|v| v.mac_dinh)
        .or(sp.first())
        .map_or("", |v| v.dinh_dang.as_str());
    let bieu_thuc = lay_bieu_thuc(dinh_dang);
    let bay_gio = bay_gio_may();
    let loai_cot: HashMap<&str, &Cot> = cots.iter().map(|c| (c.ten.as_str(), c)).collect();
    let dong: Vec<Value> = muc
        .iter()
        .map(|m| match m {
            Muc::Nhom {
                label,
                count,
                level,
            } => {
                json!({"group": {"label": label, "count": count, "level": level}})
            }
            Muc::Don { chi_so, nhom } => {
                let r = &goc[*chi_so];
                let cells: Vec<Value> = hien
                    .iter()
                    .map(|c| {
                        let chu = o_chu_sp(gia_tri(r, c));
                        let loai = loai_cot.get(c.as_str()).map_or("", |x| ten_loai_sp(x));
                        o_giau(loai, gia_tri(r, c), &chu, Some(&mo_ta), c)
                    })
                    .collect();
                let mut x = json!({"id": o_chu_sp(&r["ID"]), "cells": cells});
                if co_nhom {
                    x["nhom"] = json!(nhom);
                }
                let mau = if !qt.is_empty() {
                    quy_tac_mau(qt, r, cots, bay_gio.date()).map(str::to_owned)
                } else {
                    bieu_thuc.as_ref().and_then(|bt| {
                        let tra = |n: &str| cot_cua_dong(r, n);
                        let toi = Some(tk.email.as_str()).filter(|e| !e.is_empty());
                        mau_dong(
                            bt,
                            &BoiCanh {
                                bay_gio,
                                toi,
                                cot: &tra,
                            },
                        )
                    })
                };
                if let Some(m) = mau {
                    x["color"] = json!(m);
                }
                x
            }
        })
        .collect();

    let titles: Vec<String> = hien
        .iter()
        .map(|c| {
            // The title column of a view is `LinkTitle…`, shown with the name of `Title`.
            let ten = if c.starts_with("LinkTitle") {
                "Title"
            } else {
                c
            };
            cots.iter()
                .find(|x| x.ten == *c || x.ten == ten)
                .map_or(c.clone(), |x| x.nhan.clone())
        })
        .collect();
    let mut ra = json!({
        "view": "bang_don",
        "tai_khoan_id": tk.id,
        "nguon_ds": so_nguon.nguon.iter().map(|n| json!({"ten": n.ten, "ten_hien": n.ten})).collect::<Vec<_>>(),
        "nguon": nguon.ten,
        "che_do_xem": vao.che_do,
        "ap_dung": vao.ba.json(),
        "ds_che_do_xem": ds_che_do(nguon, &so, Some(cots)),
        "columns": titles,
        "cot_hien": hien,
        "dong": dong,
        "has_more": tiep.is_some(),
        "con_tro": tiep.as_ref().map(|t| ma_hoa_con_tro(t, &dau)),
        "tong": tong,
        "ghi_chu": vao.ghi_chu,
    });
    if let Some(mut info) = tim.info {
        if tim.tam {
            info["tong"] = json!(tong);
        }
        ra["tim"] = info;
    }
    if co_nhom {
        ra["nhom"] = vao
            .ba
            .nhom
            .iter()
            .enumerate()
            .map(|(i, c)| json!({"cot": c, "cap": i + 1}))
            .collect();
    }
    if vao.con_tro.is_none() {
        ra["cot"] = cots.iter().map(dinh_nghia).collect();
    }
    Ok(ra)
}

/// The SharePoint type name `o_giau` switches on, from the kind the plugin keeps.
fn ten_loai_sp(c: &Cot) -> &'static str {
    match c.kieu.as_str() {
        "choice" => "Choice",
        "multichoice" => "MultiChoice",
        "person" => "User",
        _ => "",
    }
}

/// `teams-plugin tab che-do-xem-luu [nguon]`: `thao_tac` is `ds`, `luu`, `ghi_de`, `doi_ten`, `xoa`, `mac_dinh`, `bo_mac_dinh` or `mau_ghi`.
pub fn luu(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), args.first().copied())?;
    let mut so = SoLuu::doc(&thu_muc)?;
    let ten = stdin["ten"].as_str().unwrap_or("");
    let mut cots_cache = None;
    let thong_bao = match stdin["thao_tac"].as_str().unwrap_or("ds") {
        "ds" => String::new(),
        "luu" => {
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
            let (gc, rt) = mo_client(tk)?;
            let mo_ta = rt
                .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                .map_err(|e| e.msg())?;
            let mau = doc_quy_tac_json(&stdin["mau"])?;
            // The triple is run through the same parser as a query, so a bad one is not saved.
            so.them_kem_mau(&nguon.list_id, ten, &stdin["truy_van"], &mau, &mo_ta.cot)?;
            so.ghi(&thu_muc)?;
            cots_cache = Some(mo_ta.cot);
            format!("Đã lưu chế độ xem `{}`.", ten.trim())
        }
        "ghi_de" => {
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
            let (gc, rt) = mo_client(tk)?;
            let mo_ta = rt
                .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                .map_err(|e| e.msg())?;
            so.ghi_de(&nguon.list_id, ten, &stdin["truy_van"], &mo_ta.cot)?;
            so.ghi(&thu_muc)?;
            cots_cache = Some(mo_ta.cot);
            format!("Đã lưu bộ lọc cho `{}`.", ten.trim())
        }
        "mau_ghi" => {
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
            let (gc, rt) = mo_client(tk)?;
            let mo_ta = rt
                .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                .map_err(|e| e.msg())?;
            let mau = doc_quy_tac_json(&stdin["mau"])?;
            so.ghi_mau(&nguon.list_id, ten, &mau, &mo_ta.cot)?;
            so.ghi(&thu_muc)?;
            cots_cache = Some(mo_ta.cot);
            format!("Đã lưu quy tắc màu cho `{}`.", ten.trim())
        }
        "doi_ten" => {
            let moi = stdin["ten_moi"].as_str().unwrap_or("");
            so.doi_ten(&nguon.list_id, ten, moi)?;
            so.ghi(&thu_muc)?;
            format!("Đã đổi tên thành `{}`.", moi.trim())
        }
        "xoa" => {
            so.xoa(&nguon.list_id, ten)?;
            so.ghi(&thu_muc)?;
            format!("Đã xóa chế độ xem `{ten}`.")
        }
        "mac_dinh" => {
            so.set_mac_dinh(&nguon.list_id, ten)?;
            so.ghi(&thu_muc)?;
            format!("Đã đặt `{}` làm mặc định.", ten.trim())
        }
        "bo_mac_dinh" => {
            so.bo_mac_dinh(&nguon.list_id);
            so.ghi(&thu_muc)?;
            "Đã bỏ mặc định, quay về ALL.".to_string()
        }
        t => {
            return Err(format!(
                "Thao tác `{t}` không có (ds, luu, ghi_de, doi_ten, xoa, mac_dinh, bo_mac_dinh, mau_ghi)"
            ));
        }
    };
    Ok(json!({
        "view": "che_do_xem_ds",
        "nguon": nguon.ten,
        "ds_che_do_xem": ds_che_do(nguon, &so, cots_cache.as_deref()),
        "thong_bao": thong_bao,
    }))
}
