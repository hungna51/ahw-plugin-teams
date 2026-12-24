//! AHW plugin executable. The first argument picks the mode.

mod chuyen_tin;
mod cua_so_don;
mod dang_nhap;
mod file_menu;
mod form_don;
mod ghi;
mod hanh_dong;
mod kho_lenh;
mod kho_nen;
mod nghe;
mod tab_auto;
mod tab_bang_don;
mod tab_chi_tiet;
mod tab_don;
mod tab_kho;
mod tab_nhan_viec;
mod tab_sua_nhieu;
mod tab_tag;
mod tab_tai_khoan;
mod tab_thiet_lap;
mod tab_thong_bao;
mod tab_tim;
mod tab_xem;

use hanh_dong::Che;
use serde_json::Value;
use std::process::ExitCode;

const MODES: [&str; 7] = [
    "block",
    "tool",
    "tab",
    "kho",
    "listen",
    "login",
    "file-menu",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ket_qua: Result<Value, String> = match args.as_slice() {
        ["block", ten] => return hanh_dong::chay(Che::Khoi, ten),
        ["tool", ten] => return hanh_dong::chay(Che::CongCu, ten),
        ["tab", "kho", rest @ ..] => tab_kho::chay(rest),
        ["tab", "don", rest @ ..] => tab_don::chay(rest),
        ["tab", "che-do-xem", rest @ ..] => tab_xem::chay(rest),
        ["tab", "che-do-xem-luu", rest @ ..] => tab_bang_don::luu(rest),
        ["tab", "auto", rest @ ..] => tab_auto::chay(rest),
        ["tab", "thong-bao", rest @ ..] => tab_thong_bao::chay(rest),
        ["tab", "tag", rest @ ..] => tab_tag::chay(rest),
        ["tab", "nhan-viec", rest @ ..] => tab_nhan_viec::chay(rest),
        ["tab", "sua-nhieu", rest @ ..] => tab_sua_nhieu::chay(rest),
        ["tab", "chi-tiet", rest @ ..] => tab_chi_tiet::chay(rest),
        ["tab", "cua-so-don", rest @ ..] => cua_so_don::chay(rest),
        ["tab", "thiet-lap", rest @ ..] => tab_thiet_lap::chay(rest),
        ["tab", "tai-khoan", lenh @ ..] => tab_tai_khoan::chay(lenh),
        ["login", lenh @ ..] => {
            dang_nhap::chay(lenh).map(|chu| serde_json::json!({ "view": "text", "text": chu }))
        }
        // Search helpers of the Orders tab, run like `tab che-do-xem-luu` (account of the workflow).
        ["tab", ten @ ("tim-goi-y" | "tim-nguoi"), rest @ ..] => {
            let lenh = &ten[4..];
            let args: Vec<&str> = std::iter::once(lenh).chain(rest.iter().copied()).collect();
            kho_lenh::chay(&args).map(|mut v| {
                v["view"] = serde_json::json!(ten.replace('-', "_"));
                v
            })
        }
        ["kho", lenh @ ..] => kho_lenh::chay(lenh),
        ["file-menu", action] => file_menu::chay(action),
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
