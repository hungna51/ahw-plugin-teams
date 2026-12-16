//! AHW plugin executable. The first argument picks the mode.

mod dang_nhap;
mod ghi;
mod hanh_dong;
mod nghe;
mod tab_chi_tiet;
mod tab_don;
mod tab_kho;
mod tab_thiet_lap;

use hanh_dong::Che;
use serde_json::Value;
use std::process::ExitCode;
use teams_graph::tai_khoan::{MacDinh, SoTaiKhoan, kho_token, thu_muc_du_lieu};

const MODES: [&str; 5] = ["block", "tool", "tab", "listen", "login"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ket_qua: Result<Value, String> = match args.as_slice() {
        ["block", ten] => return hanh_dong::chay(Che::Khoi, ten),
        ["tool", ten] => return hanh_dong::chay(Che::CongCu, ten),
        ["tab", "kho", rest @ ..] => tab_kho::chay(rest),
        ["tab", "don", rest @ ..] => tab_don::chay(rest),
        ["tab", "chi-tiet", rest @ ..] => tab_chi_tiet::chay(rest),
        ["tab", "thiet-lap", rest @ ..] => tab_thiet_lap::chay(rest),
        ["tab", "tai-khoan", lenh @ ..] => {
            tai_khoan(lenh).map(|chu| serde_json::json!({ "view": "text", "text": chu }))
        }
        ["login", lenh @ ..] => {
            dang_nhap::chay(lenh).map(|chu| serde_json::json!({ "view": "text", "text": chu }))
        }
        ["listen"] => return nghe::chay(),
        [mode, ..] if MODES.contains(mode) => Err(format!("mode `{mode}` is not implemented yet")),
        _ => {
            eprintln!("usage: teams-plugin <{}>", MODES.join("|"));
            return ExitCode::from(2);
        }
    };
    match ket_qua {
        Ok(val) => {
            println!("{val}");
            ExitCode::SUCCESS
        }
        Err(loi) => {
            eprintln!("{loi}");
            ExitCode::from(1)
        }
    }
}

/// Buttons of the accounts tab. The table itself comes with task P14.
fn tai_khoan(lenh: &[&str]) -> Result<String, String> {
    let thu_muc = thu_muc_du_lieu()?;
    let mut so = SoTaiKhoan::doc(&thu_muc)?;
    let kho = kho_token();
    let chu = match lenh {
        ["dang-xuat", nhan] => {
            so.dang_xuat(nhan, kho.as_ref())?;
            format!("Đã đăng xuất `{nhan}`")
        }
        ["dang-xuat-tat-ca"] => {
            so.dang_xuat_tat_ca(kho.as_ref())?;
            "Đã đăng xuất tất cả".to_string()
        }
        ["mac-dinh", vai @ ("workflow" | "ai"), nhan] => {
            let vai = if *vai == "ai" {
                MacDinh::Ai
            } else {
                MacDinh::Workflow
            };
            so.dat_mac_dinh(vai, nhan)?;
            format!("Đã đặt `{nhan}` làm mặc định")
        }
        _ => {
            return Err(format!(
                "Lệnh tab tài khoản không hợp lệ: {}",
                lenh.join(" ")
            ));
        }
    };
    so.ghi(&thu_muc)?;
    Ok(chu)
}
