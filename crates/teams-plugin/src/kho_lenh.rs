//! `teams-plugin kho <lệnh> [nguon [tai_khoan]]` (G15 điều 11): stdin JSON, JSON on stdout.
//! This slice has `trang-thai`, `xoa`, `dong-bo`, `tim`, `goi-y` and `nguoi`.

use crate::tab_don::{chon_nguon_tab, chon_tai_khoan_tab, doc_stdin, lay_inputs, o_chu};
use serde_json::{Value, json};
use std::time::Duration;
use teams_graph::cau_hinh::CauHinh;
use teams_graph::graph_client::GraphClient;
use teams_graph::kho::{self, Kho};
use teams_graph::kho_dong_bo::{self, TOI_DA_GIAY};
use teams_graph::nguon::SoNguon;
use teams_graph::tai_khoan::{SoTaiKhoan, kho_token, thu_muc_du_lieu};

const LENH: &str = "trang-thai, xoa, dong-bo, tim, goi-y, nguoi";

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let (lenh, con_lai) = match args {
        [lenh, con_lai @ ..] => (*lenh, con_lai),
        [] => return Err(format!("Thiếu lệnh. Lệnh có: {LENH}")),
    };
    if !["trang-thai", "xoa", "dong-bo", "tim", "goi-y", "nguoi"].contains(&lenh) {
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
    let stdin = doc_stdin()?;
    let thu_muc = thu_muc_du_lieu()?;
    let so_nguon = SoNguon::doc(&thu_muc)?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    // The child of a background sync gets source and account on stdin, not on its command line.
    let tu_stdin = |k: &str| stdin[k].as_str().map(str::trim).unwrap_or("");
    let nguon = chon_nguon_tab(&so_nguon, tu_stdin("nguon"), arg_nguon)?;
    let tk = chon_tai_khoan_tab(&so_tk, tu_stdin("tai_khoan"), arg_tk)?;
    if lenh == "dong-bo" {
        let giay = stdin["toi_da_giay"]
            .as_u64()
            .or_else(|| stdin["inputs"]["toi_da_giay"].as_u64())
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
        ));
        // Keep the last error where `tim` and `trang-thai` can show it (the child prints nothing).
        let khoa = kho::khoa(&nguon.list_id, &tk.nhan);
        match &kq {
            Err(e) => crate::kho_nen::ghi_loi(&thu_muc, &khoa, Some(e)),
            Ok(k) if k.cu => crate::kho_nen::ghi_loi(
                &thu_muc,
                &khoa,
                Some("Không kết nối được SharePoint; đang dùng kho cũ."),
            ),
            Ok(k) if k.dang_chay_khac => {}
            Ok(_) => crate::kho_nen::ghi_loi(&thu_muc, &khoa, None),
        }
        let kq = kq?;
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
            "tim" => {
                json!({ "ids": [], "tong": 0, "bi_cat": false, "cap_nhat": null, "cu": true, "dang_lap": true, "tam": false })
            }
            "goi-y" => json!({ "goi_y": [], "dang_lap": true }),
            "nguoi" => json!({ "nguoi": [] }),
            _ => json!({ "so_don": 0, "cap_nhat": null, "dang_lap": false, "kich_thuoc": 0 }),
        });
    }
    let mut kho = Kho::mo(&thu_muc, &nguon.list_id, &nguon.ten, &tk.nhan, &nguon.vai)?;
    if lenh == "xoa" {
        return Ok(json!({ "da_xoa": kho.xoa()? }));
    }
    let tt = kho.trang_thai()?;
    let vao = lay_inputs(&stdin);
    let vao = if vao.is_empty() {
        stdin.as_object().cloned().unwrap_or_default()
    } else {
        vao
    };
    let chuoi = o_chu(&vao, "chuoi");
    let so = |ten: &str, mac_dinh: usize| {
        vao.get(ten)
            .and_then(Value::as_u64)
            .map_or(mac_dinh, |n| n as usize)
    };
    Ok(match lenh {
        "tim" => {
            let nguoi: Vec<String> = vao
                .get("nguoi")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let r = kho.tim(chuoi, &nguoi, so("gioi_han", kho::TIM_TOI_DA))?;
            json!({
                "ids": r.ids, "tong": r.tong, "bi_cat": r.bi_cat,
                "cap_nhat": tt.cap_nhat, "cu": kho::cu(tt.cap_nhat.as_deref()),
                "dang_lap": tt.dang_lap, "tam": false,
            })
        }
        "goi-y" => {
            let g = kho.goi_y(chuoi, so("toi_da", 6))?;
            json!({
                "goi_y": g.iter().map(|g| json!({ "loai": g.loai, "gia_tri": g.gia_tri, "so_don": g.so_don })).collect::<Vec<_>>(),
                "dang_lap": tt.dang_lap,
            })
        }
        "nguoi" => {
            let n = kho.nguoi(chuoi, so("gioi_han", 50))?;
            json!({ "nguoi": n.iter().map(|(ten, so_don)| json!({ "ten": ten, "so_don": so_don })).collect::<Vec<_>>() })
        }
        _ => {
            let mut ra = json!({
                "so_don": tt.so_don,
                "cap_nhat": tt.cap_nhat,
                "dang_lap": tt.dang_lap,
                "kich_thuoc": tt.kich_thuoc,
            });
            if let Some(l) = crate::kho_nen::doc_loi(&thu_muc, kho.khoa()) {
                ra["loi_cuoi"] = l;
            }
            ra
        }
    })
}
