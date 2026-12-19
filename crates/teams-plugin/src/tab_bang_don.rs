//! The Orders tab as data (G14 v2, `docs/hop-dong-tab-don.md`): AHW sends a query under
//! `truy_van`, the plugin answers with the column definitions and the views. Also
//! `tab che-do-xem-luu`, which saves, renames and deletes the views of the user.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use crate::tab_xem::mo_client;
use serde_json::{Value, json};
use std::path::Path;
use std::time::SystemTime;
use teams_graph::bieu_mau::{Cot, bieu_mau_tai};
use teams_graph::che_do_luu::{ALL, SoLuu, TIEN_DO, tien_do};
use teams_graph::graph_client::GraphClient;
use teams_graph::nguon::{Nguon, SoNguon};
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};
use teams_graph::truy_van::BoBa;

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

fn dinh_nghia(c: &Cot) -> Value {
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

/// The built-in views, then the saved ones, each with its triple.
fn ds_che_do(n: &Nguon, so: &SoLuu) -> Vec<Value> {
    let tien = tien_do(n)
        .map(|b| b.json())
        .unwrap_or_else(|_| BoBa::default().json());
    let mut ds = vec![
        json!({"ten": ALL, "co_san": true, "ba": BoBa::default().json()}),
        json!({"ten": TIEN_DO, "co_san": true, "ba": tien}),
    ];
    ds.extend(so.cua(&n.list_id).iter().map(|v| {
        json!({"ten": v.ten, "co_san": false,
            "ba": {"nhom": v.nhom, "sap_xep": v.sap_xep, "loc": v.loc}})
    }));
    ds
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

struct Vao {
    che_do: String,
    ba: BoBa,
    ghi_chu: Vec<String>,
}

fn doc_vao(tv: &Value, n: &Nguon, cots: &[Cot], so: &SoLuu) -> Result<Vao, String> {
    let mut ghi_chu = Vec::new();
    let ten = tv["che_do_xem"].as_str().unwrap_or(ALL);
    let (che_do, mut ba) = if ten == ALL {
        (ALL.to_string(), BoBa::default())
    } else if ten == TIEN_DO {
        (TIEN_DO.to_string(), tien_do(n)?)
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
    } else {
        ghi_chu.push(format!("Không còn chế độ xem `{ten}`, đang hiện ALL."));
        (ALL.to_string(), BoBa::default())
    };
    ba.ghi_de(tv, cots)?;
    Ok(Vao {
        che_do,
        ba,
        ghi_chu,
    })
}

/// The definitions of the columns and the views, which come before any row (the rows are the
/// query path of the next change: `docs/hop-dong-tab-don.md`, "Ra").
pub(crate) fn tra_loi(
    gc: &GraphClient,
    rt: &Rt,
    nguon: &Nguon,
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
    let mut vao = doc_vao(&stdin["truy_van"], nguon, cots, &so)?;
    vao.ghi_chu.extend(loi_tep);
    let sp = rt.block_on(gc.doc_che_do_sp(nguon)).unwrap_or_default();
    let hien = cot_hien(&sp, nguon, cots);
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
    Ok(json!({
        "view": "bang_don",
        "nguon": nguon.ten,
        "che_do_xem": vao.che_do,
        "ap_dung": vao.ba.json(),
        "ds_che_do_xem": ds_che_do(nguon, &so),
        "columns": titles,
        "cot_hien": hien,
        "cot": cots.iter().map(dinh_nghia).collect::<Vec<_>>(),
        "dong": [],
        "has_more": false,
        "con_tro": null,
        "tong": null,
        "ghi_chu": vao.ghi_chu,
    }))
}

/// `teams-plugin tab che-do-xem-luu [nguon]`: `thao_tac` is `ds`, `luu`, `doi_ten` or `xoa`.
pub fn luu(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), args.first().copied())?;
    let mut so = SoLuu::doc(&thu_muc)?;
    let ten = stdin["ten"].as_str().unwrap_or("");
    let thong_bao = match stdin["thao_tac"].as_str().unwrap_or("ds") {
        "ds" => String::new(),
        "luu" => {
            let so_tk = SoTaiKhoan::doc(&thu_muc)?;
            let tk = chon_tai_khoan_tab(&so_tk, "", None)?;
            let (gc, rt) = mo_client(tk)?;
            let mo_ta = rt
                .block_on(bieu_mau_tai(&gc, nguon, &thu_muc, SystemTime::now()))
                .map_err(|e| e.msg())?;
            // The triple is run through the same parser as a query, so a bad one is not saved.
            so.them(&nguon.list_id, ten, &stdin["truy_van"], &mo_ta.cot)?;
            so.ghi(&thu_muc)?;
            format!("Đã lưu chế độ xem `{}`.", ten.trim())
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
        t => return Err(format!("Thao tác `{t}` không có (ds, luu, doi_ten, xoa)")),
    };
    Ok(json!({
        "view": "che_do_xem_ds",
        "nguon": nguon.ten,
        "ds_che_do_xem": ds_che_do(nguon, &so),
        "thong_bao": thong_bao,
    }))
}
