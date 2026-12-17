//! Tab "Đơn" (P16, specs/plugin-teams.md GD1 & GD5): lists, filters and searches orders
//! with clickable rows opening order details using the chosen account.

use serde_json::{Map, Value, json};
use std::io::Read;
use teams_graph::loc::BoLoc;
use teams_graph::nguon::{Nguon, SoNguon};
use teams_graph::parse_graph::bo_dau;
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, thu_muc_du_lieu};

const MAX_HIEN: usize = 500;

/// Reads stdin sent by AHW for a tab (`{}`), a button (`{"inputs": ...}`) or a row (`{"row": ...}`).
pub(crate) fn doc_stdin() -> Result<Value, String> {
    let mut raw = String::new();
    std::io::stdin()
        .read_to_string(&mut raw)
        .map_err(|e| e.to_string())?;
    if raw.trim().is_empty() {
        Ok(json!({}))
    } else {
        serde_json::from_str(&raw).map_err(|e| format!("stdin không phải JSON: {e}"))
    }
}

pub(crate) fn lay_inputs(stdin: &Value) -> Map<String, Value> {
    stdin
        .get("inputs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

pub(crate) fn o_chu<'a>(inputs: &'a Map<String, Value>, ten: &str) -> &'a str {
    inputs
        .get(ten)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

fn tach_ds(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn chon_nguon_tab<'a>(
    so: &'a SoNguon,
    tu_input: &str,
    tu_lenh: Option<&str>,
) -> Result<&'a Nguon, String> {
    let ten = if !tu_input.is_empty() {
        Some(tu_input)
    } else {
        tu_lenh.filter(|s| !s.trim().is_empty())
    };
    match ten {
        Some(t) => so.tim(t),
        None => so.nguon.first().ok_or_else(|| {
            "Chưa có nguồn nào. Hãy thêm nguồn ở tab Thiết lập (Cài đặt › Plugin › Teams).".into()
        }),
    }
}

pub(crate) fn chon_tai_khoan_tab<'a>(
    so: &'a SoTaiKhoan,
    tu_input: &str,
    tu_lenh: Option<&str>,
) -> Result<&'a TaiKhoan, String> {
    let nhan = if !tu_input.is_empty() {
        Some(tu_input)
    } else if let Some(s) = tu_lenh.filter(|s| !s.trim().is_empty()) {
        Some(s)
    } else {
        so.mac_dinh_workflow.as_deref()
    };
    match nhan {
        Some(n) => so.tim(n),
        None => so
            .tai_khoan
            .first()
            .ok_or_else(|| "Chưa đăng nhập tài khoản nào. Hãy thêm trong tab Tài khoản (Cài đặt › Plugin › Teams).".into()),
    }
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let (arg_nguon, arg_tk) = match args {
        [] => (None, None),
        [n] => (Some(*n), None),
        [n, tk] => (Some(*n), Some(*tk)),
        _ => return Err("usage: teams-plugin tab don [nguon [tai_khoan]]".into()),
    };

    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    if so_nguon.nguon.is_empty() {
        return Ok(json!({
            "view": "text",
            "text": "Chưa có nguồn nào. Hãy mở tab Thiết lập (Cài đặt › Plugin › Teams) để thêm nguồn."
        }));
    }
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    if so_tk.tai_khoan.is_empty() {
        return Ok(json!({
            "view": "text",
            "text": "Chưa có tài khoản nào đăng nhập. Hãy mở tab Tài khoản (Cài đặt › Plugin › Teams) để đăng nhập."
        }));
    }

    let nguon = chon_nguon_tab(&so_nguon, o_chu(&inputs, "nguon"), arg_nguon)?;
    let tk = chon_tai_khoan_tab(&so_tk, o_chu(&inputs, "tai_khoan"), arg_tk)?;

    let (gc, rt) = crate::tab_xem::mo_client(tk)?;
    let canh_bao =
        match crate::tab_xem::ve_don(&gc, &rt, nguon, tk, (&so_nguon, &so_tk), &thu_muc, &inputs) {
            Ok(man) => return Ok(man),
            Err(e) => e,
        };

    let f_tt = o_chu(&inputs, "trang_thai");
    let f_nl = o_chu(&inputs, "nguoi_lam");
    let f_nc = o_chu(&inputs, "nguoi_check");
    let f_dk = o_chu(&inputs, "do_kho");
    let f_tim = o_chu(&inputs, "tim");
    let loc = BoLoc {
        trang_thai: tach_ds(f_tt),
        nguoi_lam: tach_ds(f_nl),
        nguoi_check: tach_ds(f_nc),
        do_kho: tach_ds(f_dk),
    };
    nguon.kiem_bo_loc(&loc)?;

    let ds = rt.block_on(gc.tai_danh_sach(nguon)).map_err(|e| e.msg())?;

    let tim_norm = bo_dau(f_tim);
    let khop: Vec<_> = ds
        .don
        .iter()
        .filter(|d| loc.khop(d))
        .filter(|d| tim_norm.is_empty() || bo_dau(&d.title).contains(&tim_norm))
        .collect();
    let tong = khop.len();
    let rows: Vec<Value> = khop
        .iter()
        .take(MAX_HIEN)
        .map(|d| {
            let han = d
                .han
                .map(|h| h.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            json!({
                "id": d.id,
                "cells": [d.title, d.trang_thai, han, d.trien_khai, d.check, d.do_kho],
            })
        })
        .collect();

    let tom_tat = format!("Không đọc được chế độ xem ({canh_bao}). Đang hiện bảng đơn thường.\n")
        + &if tong > MAX_HIEN {
            format!(
                "Có {tong} đơn khớp bộ lọc, đang hiện {MAX_HIEN} đơn đầu. Hãy lọc hoặc tìm theo mã đơn để thu gọn."
            )
        } else {
            format!(
                "Nguồn: {} · Tài khoản: {} · Có {tong} đơn khớp (bấm một dòng để xem chi tiết).",
                nguon.ten, tk.nhan
            )
        };
    let ds_nguon: Vec<String> = so_nguon.nguon.iter().map(|n| n.ten.clone()).collect();
    let ds_tk: Vec<String> = so_tk.tai_khoan.iter().map(|t| t.nhan.clone()).collect();

    Ok(json!({
        "view": "sections",
        "sections": [
            {
                "title": "Bộ lọc & Tài khoản",
                "view": "text",
                "text": tom_tat,
                "actions": [
                    {
                        "label": "Lọc",
                        "command": ["teams-plugin.exe", "tab", "don"],
                        "timeout_s": 60,
                        "inputs": [
                            { "name": "nguon", "label": "Nguồn", "kind": "choice", "choices": ds_nguon, "default": nguon.ten },
                            { "name": "tai_khoan", "label": "Tài khoản", "kind": "choice", "choices": ds_tk, "default": tk.nhan },
                            { "name": "trang_thai", "label": "Trạng thái", "kind": "text", "default": f_tt },
                            { "name": "nguoi_lam", "label": "Người làm", "kind": "text", "default": f_nl },
                            { "name": "nguoi_check", "label": "Người check", "kind": "text", "default": f_nc },
                            { "name": "do_kho", "label": "Độ khó", "kind": "text", "default": f_dk },
                            { "name": "tim", "label": "Tìm mã đơn", "kind": "text", "default": f_tim }
                        ]
                    },
                    {
                        "label": "Làm mới",
                        "command": ["teams-plugin.exe", "tab", "don", nguon.ten, tk.nhan],
                        "timeout_s": 60
                    }
                ]
            },
            {
                "title": "Danh sách đơn",
                "view": "table",
                "columns": ["Mã đơn", "Trạng thái", "Hạn", "Người làm", "Người check", "Độ khó"],
                "rows": rows,
                "row_action": {
                    "command": ["teams-plugin.exe", "tab", "chi-tiet", nguon.ten, tk.nhan],
                    "timeout_s": 60
                }
            }
        ]
    }))
}
