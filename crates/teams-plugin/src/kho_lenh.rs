//! `teams-plugin kho <lệnh> [nguon [tai_khoan]]` (G15 điều 11): stdin JSON, JSON on stdout.
//! This slice has `trang-thai`, `xoa` and `dong-bo`; search and suggestions come in a later slice.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin};
use serde_json::{Value, json};
use std::time::Duration;
use teams_graph::cau_hinh::CauHinh;
use teams_graph::graph_client::GraphClient;
use teams_graph::kho::{self, Kho};
use teams_graph::kho_dong_bo::{self, TOI_DA_GIAY};
use teams_graph::nguon::SoNguon;
use teams_graph::tai_khoan::{SoTaiKhoan, kho_token, thu_muc_du_lieu};

const LENH: &str = "trang-thai, xoa, dong-bo";

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let (lenh, con_lai) = match args {
        [lenh, con_lai @ ..] => (*lenh, con_lai),
        [] => return Err(format!("Thiếu lệnh. Lệnh có: {LENH}")),
    };
    if !["trang-thai", "xoa", "dong-bo"].contains(&lenh) {
        return Err(format!(
            "Lệnh `kho {lenh}` không có hoặc chưa làm. Lệnh có: {LENH}"
        ));
    }
    let (arg_nguon, arg_tk) = match con_lai {
        [] => (None, None),
        [n] => (Some(*n), None),
        [n, tk] => (Some(*n), Some(*tk)),
        _ => return Err("Cú pháp: teams-plugin kho <lệnh> [nguon [tai_khoan]]".into()),
    };
    let vao = doc_stdin()?;
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let nguon = chon_nguon_tab(&so_nguon, "", arg_nguon)?;
    let tk = chon_tai_khoan_tab(&so_tk, "", arg_tk)?;
    if lenh == "dong-bo" {
        let giay = vao["toi_da_giay"]
            .as_u64()
            .or_else(|| vao["inputs"]["toi_da_giay"].as_u64())
            .unwrap_or(TOI_DA_GIAY);
        let gc = GraphClient::new(CauHinh::tu_moi_truong()?, kho_token(), tk.clone())
            .map_err(|e| e.msg())?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let kq = rt.block_on(kho_dong_bo::dong_bo(
            &gc,
            &thu_muc,
            nguon,
            &tk.nhan,
            Duration::from_secs(giay),
        ))?;
        return Ok(json!({
            "so_don": kq.so_don,
            "cap_nhat": kq.cap_nhat,
            "con_nua": kq.con_nua,
            "dang_lap": kq.dang_lap,
            "cu": kq.cu,
            "dang_chay_khac": kq.dang_chay_khac,
        }));
    }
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
