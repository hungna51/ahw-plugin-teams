//! The Orders tab by a view (spec tab-don-che-do-xem), and the tab that makes, edits, deletes and
//! clones the views of the app (`tab che-do-xem`).

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;
use teams_graph::bieu_mau::{MoTaBieuMau, bieu_mau_tai};
use teams_graph::bieu_thuc::{BoiCanh, bay_gio_may, lay_bieu_thuc, mau_dong};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::che_do_xem::o_chu as o_chu_sp;
use teams_graph::che_do_xem::{
    CheDoXem, Cot, Dong, Form, NguonXem, SoCheDoXem, TOI_DA_DON, doc_truy_van, dung_bang, gia_tri,
};
use teams_graph::graph_client::GraphClient;
use teams_graph::nguon::{Nguon, SoNguon};
use teams_graph::parse_graph::bo_dau;
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, kho_token, thu_muc_du_lieu};

type Rt = tokio::runtime::Runtime;

pub(crate) fn mo_client(tk: &TaiKhoan) -> Result<(GraphClient, Rt), String> {
    let gc = GraphClient::new(CauHinh::tu_moi_truong()?, kho_token(), tk.clone())
        .map_err(|e| e.msg())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    Ok((gc, rt))
}

/// A view to choose from: SharePoint's, or one of the app.
struct Xem {
    ten: String,
    mac_dinh: bool,
    nguon: Loai,
}

enum Loai {
    Sp {
        id: String,
        cot: Vec<String>,
        truy_van: String,
        dinh_dang: String,
    },
    App(CheDoXem),
}

/// Draws the Orders tab by a view. An `Err` makes the caller draw the old table (CX2).
pub(crate) fn ve_don(
    gc: &GraphClient,
    rt: &Rt,
    nguon: &Nguon,
    tk: &TaiKhoan,
    (so_nguon, so_tk): (&SoNguon, &SoTaiKhoan),
    thu_muc: &Path,
    inputs: &Map<String, Value>,
) -> Result<Value, String> {
    let sp = rt.block_on(gc.doc_che_do_sp(nguon)).map_err(|e| e.msg())?;
    let cots = rt.block_on(gc.doc_cot_sp(nguon)).map_err(|e| e.msg())?;
    let mut ghi_chu: Vec<String> = Vec::new();
    let so_app = SoCheDoXem::doc(thu_muc).unwrap_or_else(|e| {
        ghi_chu.push(e);
        SoCheDoXem::default()
    });
    let mut ds: Vec<Xem> = sp
        .into_iter()
        .map(|v| Xem {
            ten: v.ten,
            mac_dinh: v.mac_dinh,
            nguon: Loai::Sp {
                id: v.id,
                cot: v.cot,
                truy_van: v.truy_van,
                dinh_dang: v.dinh_dang,
            },
        })
        .collect();
    ds.extend(so_app.cua(&nguon.list_id).iter().map(|v| Xem {
        ten: v.ten.clone(),
        mac_dinh: false,
        nguon: Loai::App(v.clone()),
    }));
    if ds.is_empty() {
        return Err("Danh sách không có chế độ xem dạng bảng nào".into());
    }
    let chon = o_chu(inputs, "che_do_xem");
    let mut xem = ds.iter().find(|x| x.ten == chon);
    if xem.is_none() {
        if !chon.is_empty() {
            ghi_chu.push(format!(
                "Không còn chế độ xem `{chon}`, đang dùng chế độ xem mặc định."
            ));
        }
        xem = ds.iter().find(|x| x.mac_dinh).or(ds.first());
    }
    let xem = xem.expect("ds is not empty");

    let (cot_xem, nhom, nguon_xem) = match &xem.nguon {
        Loai::Sp {
            id, cot, truy_van, ..
        } => (
            cot.clone(),
            doc_truy_van(truy_van).0,
            NguonXem::Sp(id.clone()),
        ),
        Loai::App(v) => {
            let (v, mat) = v.bo_cot_mat(&cots);
            for c in mat {
                ghi_chu.push(format!("Cột `{c}` không còn trong danh sách, đã bỏ."));
            }
            (
                v.cot.clone(),
                v.nhom.clone(),
                NguonXem::Xml(v.viewxml(&cots)),
            )
        }
    };
    let tim = bo_dau(o_chu(inputs, "tim")).to_lowercase();
    // A search must see every row; without one, 501 rows are enough to know there are more.
    let toi_da = if tim.is_empty() {
        TOI_DA_DON
    } else {
        usize::MAX
    };
    let (mut dong, con_nua) = rt
        .block_on(gc.doc_dong_xem(nguon, &nguon_xem, toi_da))
        .map_err(|e| e.msg())?;
    if con_nua && dong.len() <= TOI_DA_DON {
        ghi_chu.push(format!(
            "Mới đọc {} dòng đầu của chế độ xem, còn nữa: số đếm nhóm và kết quả tìm chưa đủ.",
            dong.len()
        ));
    }
    if !tim.is_empty() {
        // The order code is `Title`, or `LinkTitle` in some views; else the view's first column.
        let ma = |r: &Value| {
            let k = ["Title", "LinkTitle"]
                .into_iter()
                .find(|k| !r[*k].is_null())
                .or(cot_xem.first().map(String::as_str))
                .unwrap_or("Title");
            bo_dau(&teams_graph::che_do_xem::o_chu(&r[k])).to_lowercase()
        };
        dong.retain(|r| ma(r).contains(&tim));
    }
    let cat = dong.len() > TOI_DA_DON;
    if cat {
        ghi_chu.push(format!(
            "Chỉ hiện {TOI_DA_DON} đơn đầu; số đếm nhóm chỉ đếm các đơn đã đọc nên có thể thấp hơn Teams. Hãy lọc hoặc tìm để thu gọn."
        ));
    }
    let (cot_tieu, mut bang) = dung_bang(&cot_xem, &nhom, &cots, &dong);
    // Orders and group rows together stop at the limit of the table (G14 item 15).
    if bang.len() > TOI_DA_DON && !cat {
        ghi_chu.push(format!("Chỉ hiện {TOI_DA_DON} dòng đầu, kể cả dòng nhóm."));
    }
    bang.truncate(TOI_DA_DON);
    let so_don = bang
        .iter()
        .filter(|d| matches!(d, Dong::Don { .. }))
        .count();
    // The row colour comes from the row class of the chosen view; a view made in the app
    // borrows the default view's (G14 step 2, item 3).
    let dinh_dang = match &xem.nguon {
        Loai::Sp { dinh_dang, .. } => dinh_dang.as_str(),
        Loai::App(_) => ds
            .iter()
            .find_map(|x| match &x.nguon {
                Loai::Sp { dinh_dang, .. } if x.mac_dinh => Some(dinh_dang.as_str()),
                _ => None,
            })
            .unwrap_or(""),
    };
    let bieu_thuc = lay_bieu_thuc(dinh_dang);
    let mo_ta = rt
        .block_on(bieu_mau_tai(gc, nguon, thu_muc, SystemTime::now()))
        .ok();
    let goc: HashMap<String, &Value> = dong.iter().map(|r| (o_chu_sp(&r["ID"]), r)).collect();
    let bay_gio = bay_gio_may();
    let loai_cot = |ten: &str| {
        cots.iter()
            .find(|c| c.ten == ten)
            .map_or("", |c| c.loai.as_str())
    };
    let rows: Vec<Value> = bang
        .iter()
        .map(|d| match d {
            Dong::Nhom {
                label,
                count,
                level,
            } => json!({ "group": { "label": label, "count": count, "level": level } }),
            Dong::Don { id, o } => {
                let r = goc.get(id).copied();
                let cells: Vec<Value> = cot_xem
                    .iter()
                    .zip(o)
                    .map(|(c, chu)| match r {
                        Some(r) => o_giau(loai_cot(c), gia_tri(r, c), chu, mo_ta.as_ref(), c),
                        None => json!(chu),
                    })
                    .collect();
                let mut x = json!({ "id": id, "cells": cells });
                let mau = bieu_thuc.as_ref().zip(r).and_then(|(bt, r)| {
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
                });
                if let Some(m) = mau {
                    x["color"] = json!(m);
                }
                x
            }
        })
        .collect();

    let mut text = format!(
        "Nguồn: {} · Tài khoản: {} · Chế độ xem: {} · {so_don} đơn",
        nguon.ten, tk.nhan, xem.ten
    );
    for g in &ghi_chu {
        text += &format!("\n{g}");
    }
    let ds_nguon: Vec<&str> = so_nguon.nguon.iter().map(|n| n.ten.as_str()).collect();
    let ds_tk: Vec<&str> = so_tk.tai_khoan.iter().map(|t| t.nhan.as_str()).collect();
    let ds_xem: Vec<&str> = ds.iter().map(|x| x.ten.as_str()).collect();
    Ok(json!({
        "view": "sections",
        "sections": [
            {
                "title": "Chế độ xem & Tài khoản",
                "view": "text",
                "text": text,
                "actions": [
                    {
                        "label": "Lọc",
                        "command": ["teams-plugin.exe", "tab", "don"],
                        "timeout_s": 60,
                        "inputs": [
                            { "name": "nguon", "label": "Nguồn", "kind": "choice", "choices": ds_nguon, "default": nguon.ten },
                            { "name": "tai_khoan", "label": "Tài khoản", "kind": "choice", "choices": ds_tk, "default": tk.nhan },
                            { "name": "che_do_xem", "label": "Chế độ xem", "kind": "choice", "choices": ds_xem, "default": xem.ten },
                            { "name": "tim", "label": "Tìm mã đơn", "kind": "text", "default": o_chu(inputs, "tim") }
                        ]
                    },
                    {
                        "label": "Chế độ xem của tôi",
                        "command": ["teams-plugin.exe", "tab", "che-do-xem", nguon.ten, tk.nhan],
                        "timeout_s": 60
                    }
                ]
            },
            {
                "title": "Danh sách đơn",
                "view": "table",
                "columns": cot_tieu,
                "rows": rows,
                "row_action": {
                    "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon.ten, tk.nhan],
                    "timeout_s": 60
                }
            }
        ]
    }))
}

fn doi_ten_trung(ten: &str, ds: &[String], bo_qua: Option<&str>) -> Result<(), String> {
    let k = bo_dau(ten.trim()).to_lowercase();
    let trung = ds
        .iter()
        .filter(|t| Some(t.as_str()) != bo_qua)
        .any(|t| bo_dau(t.trim()).to_lowercase() == k);
    if trung {
        return Err(format!(
            "Tên `{}` trùng với một chế độ xem khác của danh sách",
            ten.trim()
        ));
    }
    Ok(())
}

fn tab_quan_ly(
    nguon: &Nguon,
    tk: &TaiKhoan,
    cots: &[Cot],
    app: &[CheDoXem],
    sp: &[String],
    tin: &str,
) -> Value {
    let cmd = |thao_tac: &str| {
        json!([
            "teams-plugin.exe",
            "tab",
            "che-do-xem",
            nguon.ten,
            tk.nhan,
            thao_tac
        ])
    };
    let ten_app: Vec<&str> = app.iter().map(|v| v.ten.as_str()).collect();
    let tat_ca: Vec<&str> = sp
        .iter()
        .map(String::as_str)
        .chain(ten_app.iter().copied())
        .collect();
    let form = |kem_ten_cu: bool| {
        let mut f = vec![];
        if kem_ten_cu {
            f.push(json!({ "name": "ten_cu", "label": "Chế độ xem cần sửa", "kind": "choice", "choices": ten_app, "required": true }));
        }
        f.extend([
            json!({ "name": "ten", "label": "Tên", "kind": "text", "required": true }),
            json!({ "name": "cot", "label": "Cột hiện (mỗi dòng một cột, theo thứ tự)", "kind": "multiline", "required": true }),
            json!({ "name": "sap_xep", "label": "Sắp xếp (mỗi dòng: cột hoặc cột giảm)", "kind": "multiline" }),
            json!({ "name": "loc", "label": "Bộ lọc (mỗi dòng: cột | phép | giá trị; phép: =, ≠, chứa, trống, khác trống, từ..đến, của tôi)", "kind": "multiline" }),
            json!({ "name": "nhom1", "label": "Nhóm theo cột (cấp 1)", "kind": "text" }),
            json!({ "name": "nhom2", "label": "Nhóm theo cột (cấp 2)", "kind": "text" }),
        ]);
        f
    };
    let ds_cot: Vec<&str> = cots.iter().map(|c| c.tieu_de.as_str()).collect();
    json!({
        "view": "sections",
        "sections": [{
            "title": "Chế độ xem của ứng dụng",
            "view": "text",
            "text": format!(
                "{tin}\nChế độ xem tạo ở đây chỉ lưu trên máy này, Teams không thấy. Chế độ xem có sẵn của SharePoint chỉ đọc; muốn chỉnh thì nhân bản.\nChế độ xem của ứng dụng: {}\nCột của danh sách: {}",
                if ten_app.is_empty() { "chưa có".to_string() } else { ten_app.join(", ") },
                ds_cot.join(", ")
            ),
            "actions": [
                { "label": "Tạo chế độ xem", "command": cmd("tao"), "timeout_s": 60, "inputs": form(false) },
                { "label": "Sửa chế độ xem", "command": cmd("sua"), "timeout_s": 60, "inputs": form(true) },
                { "label": "Xóa chế độ xem", "command": cmd("xoa"), "timeout_s": 60,
                  "inputs": [
                    { "name": "ten_cu", "label": "Chế độ xem cần xóa", "kind": "choice", "choices": ten_app, "required": true },
                    { "name": "xac_nhan", "label": "Xác nhận (xóa rồi không khôi phục được)", "kind": "choice", "choices": ["Đồng ý xóa"], "required": true }
                  ] },
                { "label": "Nhân bản chế độ xem", "command": cmd("nhan-ban"), "timeout_s": 60,
                  "inputs": [
                    { "name": "ten_cu", "label": "Chế độ xem gốc", "kind": "choice", "choices": tat_ca, "required": true },
                    { "name": "ten", "label": "Tên bản mới", "kind": "text", "required": true }
                  ] }
            ]
        }]
    })
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let (arg_nguon, arg_tk, arg_thao_tac) = match args {
        [] => (None, None, None),
        [n] => (Some(*n), None, None),
        [n, tk] => (Some(*n), Some(*tk), None),
        [n, tk, t] => (Some(*n), Some(*tk), Some(*t)),
        _ => {
            return Err("usage: teams-plugin tab che-do-xem [nguon [tai_khoan [thao_tac]]]".into());
        }
    };
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), arg_nguon)?;
    let tk = chon_tai_khoan_tab(&so_tk, o_chu(&inputs, "tai_khoan"), arg_tk)?;
    let thao_tac = Some(o_chu(&inputs, "thao_tac"))
        .filter(|s| !s.is_empty())
        .or(arg_thao_tac)
        .unwrap_or("");
    let (gc, rt) = mo_client(tk)?;
    let sp = rt.block_on(gc.doc_che_do_sp(nguon)).map_err(|e| e.msg())?;
    let cots = rt.block_on(gc.doc_cot_sp(nguon)).map_err(|e| e.msg())?;
    let mut so = SoCheDoXem::doc(&thu_muc)?;
    let ten_sp: Vec<String> = sp.iter().map(|v| v.ten.clone()).collect();
    let ten_cu = o_chu(&inputs, "ten_cu");
    let ten = o_chu(&inputs, "ten");
    let form = Form {
        ten,
        cot: o_chu(&inputs, "cot"),
        sap_xep: o_chu(&inputs, "sap_xep"),
        loc: o_chu(&inputs, "loc"),
        nhom1: o_chu(&inputs, "nhom1"),
        nhom2: o_chu(&inputs, "nhom2"),
    };
    let ten_khac = |so: &SoCheDoXem, bo_qua: Option<&str>| -> Vec<String> {
        let mut t = ten_sp.clone();
        t.extend(
            so.cua(&nguon.list_id)
                .iter()
                .filter(|v| Some(v.ten.as_str()) != bo_qua)
                .map(|v| v.ten.clone()),
        );
        t
    };
    let chi_doc = |ten: &str| {
        format!("Chế độ xem `{ten}` của SharePoint chỉ đọc: không sửa, không xóa. Hãy nhân bản.")
    };
    let tin = match thao_tac {
        "" => String::new(),
        "tao" => {
            let v = form.kiem(&cots)?;
            doi_ten_trung(&v.ten, &ten_khac(&so, None), None)?;
            so.cua_mut(&nguon.list_id).push(v);
            so.ghi(&thu_muc)?;
            format!("Đã tạo chế độ xem `{}`.", form.ten.trim())
        }
        "sua" | "xoa" | "nhan-ban"
            if ten_sp.iter().any(|t| t == ten_cu) && thao_tac != "nhan-ban" =>
        {
            return Err(chi_doc(ten_cu));
        }
        "sua" => {
            let v = form.kiem(&cots)?;
            doi_ten_trung(&v.ten, &ten_khac(&so, Some(ten_cu)), None)?;
            let ds = so.cua_mut(&nguon.list_id);
            let o = ds
                .iter_mut()
                .find(|x| x.ten == ten_cu)
                .ok_or_else(|| format!("Không có chế độ xem `{ten_cu}` của ứng dụng"))?;
            *o = v;
            so.ghi(&thu_muc)?;
            format!("Đã sửa chế độ xem `{ten_cu}`.")
        }
        "xoa" => {
            let xn = o_chu(&inputs, "xac_nhan");
            if !xn.is_empty() && xn != "Đồng ý xóa" {
                return Err("Chưa xóa: cần chọn \"Đồng ý xóa\" để xác nhận".into());
            }
            let ds = so.cua_mut(&nguon.list_id);
            let truoc = ds.len();
            ds.retain(|x| x.ten != ten_cu);
            if ds.len() == truoc {
                return Err(format!("Không có chế độ xem `{ten_cu}` của ứng dụng"));
            }
            so.ghi(&thu_muc)?;
            format!("Đã xóa chế độ xem `{ten_cu}`.")
        }
        "nhan-ban" => {
            doi_ten_trung(ten, &ten_khac(&so, None), None)?;
            if ten.trim().is_empty() || ten.trim().chars().count() > 80 {
                return Err("Tên bản mới phải dài 1 đến 80 ký tự".into());
            }
            let goc = if let Some(v) = sp.iter().find(|v| v.ten == ten_cu) {
                let (nhom, sap) = doc_truy_van(&v.truy_van);
                CheDoXem {
                    ten: ten.trim().to_string(),
                    cot: v.cot.clone(),
                    sap_xep: sap,
                    loc: vec![],
                    nhom,
                }
            } else if let Some(v) = so.cua(&nguon.list_id).iter().find(|x| x.ten == ten_cu) {
                CheDoXem {
                    ten: ten.trim().to_string(),
                    ..v.clone()
                }
            } else {
                return Err(format!("Không có chế độ xem `{ten_cu}`"));
            };
            let tu_sp = sp.iter().any(|v| v.ten == ten_cu);
            so.cua_mut(&nguon.list_id).push(goc);
            so.ghi(&thu_muc)?;
            if tu_sp {
                format!(
                    "Đã nhân bản thành `{}` (bộ lọc của chế độ xem gốc chưa sao chép, hãy thêm lại nếu cần).",
                    ten.trim()
                )
            } else {
                format!("Đã nhân bản thành `{}`.", ten.trim())
            }
        }
        t => return Err(format!("Thao tác `{t}` không có")),
    };
    Ok(tab_quan_ly(
        nguon,
        tk,
        &cots,
        so.cua(&nguon.list_id),
        &ten_sp,
        &tin,
    ))
}

/// The value of `[$Column]`, `[$Column.title]` or `[$Column.email]` in a row (G14 item 19).
fn cot_cua_dong(r: &Value, ten: &str) -> Option<Value> {
    let (cot, phan) = match ten.split_once('.') {
        Some((c, p)) => (c, Some(p)),
        None => (ten, None),
    };
    if r.get(cot).is_none() && !cot.starts_with("LinkTitle") {
        return None;
    }
    let v = gia_tri(r, cot);
    let Some(phan) = phan else {
        return Some(v.clone());
    };
    let khoa = match phan {
        "title" => ["title", "Title"],
        "email" => ["email", "Email"],
        _ => return None,
    };
    let lay = |x: &Value| khoa.iter().find_map(|k| x[*k].as_str()).map(str::to_owned);
    let ds: Vec<String> = match v {
        Value::Array(a) => a.iter().filter_map(lay).collect(),
        Value::Object(_) => lay(v).into_iter().collect(),
        _ => return None,
    };
    Some(match ds.len() {
        1 => Value::String(ds[0].clone()),
        _ => json!(ds),
    })
}

/// The values of a choice or person cell, one by one.
fn tach_gia_tri(v: &Value, nhieu: bool) -> Vec<String> {
    match v {
        Value::Array(a) => a.iter().map(o_chu_sp).filter(|s| !s.is_empty()).collect(),
        Value::String(s) if nhieu => s
            .split(';')
            .map(|x| x.trim().to_owned())
            .filter(|x| !x.is_empty())
            .collect(),
        other => Some(o_chu_sp(other))
            .filter(|s| !s.is_empty())
            .into_iter()
            .collect(),
    }
}

/// A cell as the AHW table takes it: pills for choices, people for person columns, else text.
fn o_giau(loai: &str, v: &Value, text: &str, mo_ta: Option<&MoTaBieuMau>, ten: &str) -> Value {
    let cot = mo_ta.and_then(|m| m.cot(ten));
    match loai {
        "Choice" | "MultiChoice" => {
            let ds = tach_gia_tri(v, loai == "MultiChoice");
            if ds.is_empty() {
                return json!(text);
            }
            let pills: Vec<Value> = ds
                .iter()
                .map(
                    |g| match cot.and_then(|c| c.lua_chon.iter().find(|l| &l.gia_tri == g)) {
                        Some(l) => json!({ "label": g, "color": l.mau }),
                        None => json!({ "label": g }),
                    },
                )
                .collect();
            json!({ "pills": pills })
        }
        "User" | "UserMulti" => {
            let ds = tach_gia_tri(v, false);
            if ds.is_empty() {
                return json!(text);
            }
            let mau = cot.and_then(|c| c.mau_nguoi.clone());
            let people: Vec<Value> = ds
                .iter()
                .map(|n| match &mau {
                    Some(m) => json!({ "name": n, "color": m }),
                    None => json!({ "name": n }),
                })
                .collect();
            json!({ "people": people })
        }
        _ => json!(text),
    }
}
