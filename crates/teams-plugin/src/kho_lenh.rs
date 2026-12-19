//! `teams-plugin kho <lệnh> [nguon [tai_khoan]]` (G15 điều 11): stdin JSON, JSON on stdout.
//! This slice has `trang-thai` and `xoa`; sync, search and suggestions come in later slices.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin};
use serde_json::{Value, json};
use teams_graph::kho::{self, Kho};
use teams_graph::nguon::SoNguon;
use teams_graph::tai_khoan::{SoTaiKhoan, thu_muc_du_lieu};

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let (lenh, con_lai) = match args {
        [lenh, con_lai @ ..] => (*lenh, con_lai),
        [] => return Err("Thiếu lệnh. Lệnh có: trang-thai, xoa".into()),
    };
    if !["trang-thai", "xoa"].contains(&lenh) {
        return Err(format!(
            "Lệnh `kho {lenh}` không có hoặc chưa làm. Lệnh có: trang-thai, xoa"
        ));
    }
    let (arg_nguon, arg_tk) = match con_lai {
        [] => (None, None),
        [n] => (Some(*n), None),
        [n, tk] => (Some(*n), Some(*tk)),
        _ => return Err("Cú pháp: teams-plugin kho <lệnh> [nguon [tai_khoan]]".into()),
    };
    doc_stdin()?;
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, "", arg_nguon)?;
    let tk = chon_tai_khoan_tab(&so_tk, "", arg_tk)?;
    if !kho::co_tep(&thu_muc) {
        return Ok(match lenh {
            "xoa" => json!({ "da_xoa": 0 }),
            _ => json!({ "so_don": 0, "cap_nhat": null, "dang_lap": false, "kich_thuoc": 0 }),
        });
    }
    let mut kho = Kho::mo(&thu_muc, &nguon.list_id, &nguon.ten, &tk.nhan, &nguon.vai)?;
    if lenh == "xoa" {
        return Ok(json!({ "da_xoa": kho.xoa()? }));
    }
    let tt = kho.trang_thai()?;
    Ok(json!({
        "so_don": tt.so_don,
        "cap_nhat": tt.cap_nhat,
        "dang_lap": tt.dang_lap,
        "kich_thuoc": tt.kich_thuoc,
    }))
}
