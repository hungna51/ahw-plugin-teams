//! Accounts tab (`tab tai-khoan`, P14, specs/plugin-teams.md TK1, TK2, TK7–TK10).

use crate::tab_don::{doc_stdin, lay_inputs, o_chu};
use serde_json::{Value, json};
use std::process::{Command, Stdio};
use std::time::Duration;
use teams_graph::cau_hinh::CauHinh;
use teams_graph::tai_khoan::{
    LoiToken, MacDinh, SoTaiKhoan, TokenStore, doi_token, kho_token, thu_muc_du_lieu,
};

#[cfg(windows)]
fn khoi_chay_dang_nhap(nhan: &str, lai: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    CauHinh::tu_moi_truong()?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let flag = if lai { "--lai-env" } else { "--label-env" };
    // UseShellExecute=true uses ShellExecuteExW, which does not inherit AHW's stdout/stderr pipes.
    let script = "\
$p = New-Object System.Diagnostics.ProcessStartInfo; \
$p.FileName = $env:AHW_TEAMS_LOGIN_EXE; \
$p.Arguments = ('login ' + $env:AHW_TEAMS_LOGIN_FLAG); \
$p.UseShellExecute = $true; \
$p.WindowStyle = [System.Diagnostics.ProcessWindowStyle]::Hidden; \
[System.Diagnostics.Process]::Start($p) | Out-Null";
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("AHW_TEAMS_LOGIN_EXE", &exe)
        .env("AHW_TEAMS_LOGIN_FLAG", flag)
        .env("AHW_TEAMS_LOGIN_LABEL", nhan)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Không mở được trình đăng nhập: {e}"))?;
    if !status.success() {
        return Err("Không mở được trình đăng nhập.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn khoi_chay_dang_nhap(nhan: &str, lai: bool) -> Result<(), String> {
    use std::io::Write;
    CauHinh::tu_moi_truong()?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let flag = if lai { "--lai-stdin" } else { "--label-stdin" };
    let mut child = Command::new(exe)
        .args(["login", flag])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Không mở được trình đăng nhập: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(nhan.as_bytes())
            .map_err(|e| format!("Không truyền được nhãn đăng nhập: {e}"))?;
    }
    Ok(())
}

fn kiem_tra_trang_thai(
    t_id: &str,
    kho: &dyn TokenStore,
    cau_hinh: Option<&CauHinh>,
    http_rt: Option<&(teams_graph::reqwest::Client, tokio::runtime::Runtime)>,
) -> &'static str {
    let has_tok = matches!(kho.doc(t_id), Ok(Some(tok)) if !tok.trim().is_empty());
    if !has_tok {
        return "Cần đăng nhập lại";
    }
    let (Some(cfg), Some((http, rt))) = (cau_hinh, http_rt) else {
        return "Đang đăng nhập";
    };
    match rt.block_on(doi_token(
        http,
        &cfg.ung_dung(),
        "offline_access User.Read",
        kho,
        t_id,
    )) {
        Ok(_) => "Đang đăng nhập",
        Err(LoiToken::CanDangNhapLai) => "Cần đăng nhập lại",
        Err(LoiToken::MatMang(_) | LoiToken::Khac(_)) => "Đang đăng nhập (chưa kiểm tra được)",
    }
}

fn dung_man_hinh(so: &SoTaiKhoan, kho: &dyn TokenStore, thong_bao: Option<&str>) -> Value {
    let cau_hinh = CauHinh::tu_moi_truong().ok();
    let http_rt = cau_hinh.as_ref().and_then(|_| {
        let http = teams_graph::reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .ok()?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        Some((http, rt))
    });
    let rows: Vec<Value> = so
        .tai_khoan
        .iter()
        .map(|t| {
            let trang_thai = kiem_tra_trang_thai(&t.id, kho, cau_hinh.as_ref(), http_rt.as_ref());
            json!([t.nhan, t.ten, t.email, trang_thai])
        })
        .collect();

    let wf = so.mac_dinh_workflow.as_deref().unwrap_or("");
    let ai = so.mac_dinh_ai.as_deref().unwrap_or("");
    let mut tom_tat = format!(
        "Có {} tài khoản · Mặc định workflow: {} · Mặc định AI: {}",
        so.tai_khoan.len(),
        if wf.is_empty() { "(chưa chọn)" } else { wf },
        if ai.is_empty() { "(chưa chọn)" } else { ai },
    );
    if let Some(tb) = thong_bao {
        tom_tat.push('\n');
        tom_tat.push_str(tb);
    }

    let nhan_ds: Vec<Value> = so.tai_khoan.iter().map(|t| json!(t.nhan)).collect();
    let mut mac_dinh_actions = Vec::new();
    let mut quan_ly_actions = vec![
        json!({
            "label": "Thêm tài khoản",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "them"],
            "timeout_s": 30,
            "inputs": [
                { "name": "nhan", "label": "Nhãn tài khoản", "kind": "text", "required": true }
            ]
        }),
        json!({
            "label": "Làm mới",
            "command": ["teams-plugin.exe", "tab", "tai-khoan"],
            "timeout_s": 30
        }),
    ];

    if !nhan_ds.is_empty() {
        mac_dinh_actions.push(json!({
            "label": "Đặt mặc định workflow",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "mac-dinh", "workflow"],
            "timeout_s": 30,
            "inputs": [
                { "name": "nhan", "label": "Tài khoản cho workflow", "kind": "choice", "choices": nhan_ds, "default": wf }
            ]
        }));
        mac_dinh_actions.push(json!({
            "label": "Đặt mặc định AI",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "mac-dinh", "ai"],
            "timeout_s": 30,
            "inputs": [
                { "name": "nhan", "label": "Tài khoản AI", "kind": "choice", "choices": nhan_ds, "default": ai }
            ]
        }));
        quan_ly_actions.push(json!({
            "label": "Đăng nhập lại",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "dang-nhap-lai"],
            "timeout_s": 30,
            "inputs": [
                { "name": "nhan", "label": "Tài khoản", "kind": "choice", "choices": nhan_ds, "default": so.tai_khoan[0].nhan }
            ]
        }));
        quan_ly_actions.push(json!({
            "label": "Đổi nhãn",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "doi-nhan"],
            "timeout_s": 30,
            "inputs": [
                { "name": "cu", "label": "Nhãn hiện tại", "kind": "choice", "choices": nhan_ds, "default": so.tai_khoan[0].nhan },
                { "name": "moi", "label": "Nhãn mới", "kind": "text", "required": true },
                { "name": "xac_nhan", "label": "Xác nhận (khối đang ghi nhãn cũ sẽ lỗi)", "kind": "choice", "choices": ["Chưa xác nhận", "Đồng ý đổi"], "default": "Chưa xác nhận" }
            ]
        }));
        quan_ly_actions.push(json!({
            "label": "Đăng xuất",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "dang-xuat"],
            "timeout_s": 30,
            "inputs": [
                { "name": "nhan", "label": "Tài khoản", "kind": "choice", "choices": nhan_ds, "default": so.tai_khoan[0].nhan }
            ]
        }));
        quan_ly_actions.push(json!({
            "label": "Đăng xuất tất cả",
            "command": ["teams-plugin.exe", "tab", "tai-khoan", "dang-xuat-tat-ca"],
            "timeout_s": 30
        }));
    }

    let mut sections = vec![
        json!({
            "title": "Danh sách tài khoản",
            "view": "table",
            "columns": ["Nhãn", "Tên", "Email", "Trạng thái"],
            "rows": rows,
            "actions": quan_ly_actions
        }),
        json!({
            "title": "Mặc định & Thông báo",
            "view": "text",
            "text": tom_tat,
            "actions": mac_dinh_actions
        }),
    ];
    if mac_dinh_actions.is_empty()
        && let Some(obj) = sections[1].as_object_mut()
    {
        obj.remove("actions");
    }

    json!({
        "view": "sections",
        "sections": sections
    })
}

pub fn chay(lenh: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let thu_muc = thu_muc_du_lieu()?;
    let mut so = SoTaiKhoan::doc(&thu_muc)?;
    // What AHW asks before it sends for the AI: the account to name, and that this version
    // knows `gui-tin`'s `mot_lan`. No network and no token.
    if lenh == ["ai"] {
        return Ok(json!({ "tai_khoan": so.mac_dinh_ai, "mot_lan": true }));
    }
    let kho = kho_token();

    let thong_bao: Option<String> = match lenh {
        [] => None,
        ["them"] => {
            let nhan = o_chu(&inputs, "nhan");
            if nhan.is_empty() {
                return Err("Nhãn tài khoản không được để trống.".into());
            }
            if so.tai_khoan.iter().any(|t| t.nhan == nhan) {
                return Err(format!("Nhãn `{nhan}` đã được dùng"));
            }
            khoi_chay_dang_nhap(nhan, false)?;
            Some(format!(
                "Đã mở trình duyệt đăng nhập cho `{nhan}`. Đăng nhập xong hãy bấm Làm mới."
            ))
        }
        ["dang-nhap-lai"] => {
            let nhan = o_chu(&inputs, "nhan");
            so.tim(nhan)?;
            khoi_chay_dang_nhap(nhan, true)?;
            Some(format!(
                "Đã mở trình duyệt đăng nhập lại cho `{nhan}`. Đăng nhập xong hãy bấm Làm mới."
            ))
        }
        ["dang-xuat"] => {
            let nhan = o_chu(&inputs, "nhan");
            let id = so.tim(nhan)?.id.clone();
            so.dang_xuat(nhan, kho.as_ref())?;
            quen_tai_khoan(&thu_muc, &id);
            let cb = xoa_kho(&thu_muc, nhan);
            so.ghi(&thu_muc)?;
            Some(format!("Đã đăng xuất `{nhan}`.{cb}"))
        }
        ["dang-xuat", nhan] => {
            let id = so.tim(nhan)?.id.clone();
            so.dang_xuat(nhan, kho.as_ref())?;
            quen_tai_khoan(&thu_muc, &id);
            let cb = xoa_kho(&thu_muc, nhan);
            so.ghi(&thu_muc)?;
            Some(format!("Đã đăng xuất `{nhan}`.{cb}"))
        }
        ["dang-xuat-tat-ca"] => {
            let nhan_het: Vec<String> = so.tai_khoan.iter().map(|t| t.nhan.clone()).collect();
            let id_het: Vec<String> = so.tai_khoan.iter().map(|t| t.id.clone()).collect();
            so.dang_xuat_tat_ca(kho.as_ref())?;
            id_het.iter().for_each(|id| quen_tai_khoan(&thu_muc, id));
            let cb: String = nhan_het.iter().map(|n| xoa_kho(&thu_muc, n)).collect();
            so.ghi(&thu_muc)?;
            Some(format!("Đã đăng xuất tất cả tài khoản.{cb}"))
        }
        ["mac-dinh", vai @ ("workflow" | "ai")] => {
            let nhan = o_chu(&inputs, "nhan");
            let v = if *vai == "ai" {
                MacDinh::Ai
            } else {
                MacDinh::Workflow
            };
            so.dat_mac_dinh(v, nhan)?;
            so.ghi(&thu_muc)?;
            Some(format!("Đã đặt `{nhan}` làm mặc định {vai}."))
        }
        ["mac-dinh", vai @ ("workflow" | "ai"), nhan] => {
            let v = if *vai == "ai" {
                MacDinh::Ai
            } else {
                MacDinh::Workflow
            };
            so.dat_mac_dinh(v, nhan)?;
            so.ghi(&thu_muc)?;
            Some(format!("Đã đặt `{nhan}` làm mặc định {vai}."))
        }
        ["doi-nhan"] => {
            let cu = o_chu(&inputs, "cu");
            let moi = o_chu(&inputs, "moi");
            let xac_nhan = o_chu(&inputs, "xac_nhan");
            so.tim(cu)?;
            if xac_nhan != "Đồng ý đổi" {
                Some(format!(
                    "Cảnh báo: Chưa đổi nhãn `{cu}` → `{moi}`. Mọi khối đang ghi nhãn `{cu}` sẽ lỗi sau khi đổi; chọn \"Đồng ý đổi\" để xác nhận."
                ))
            } else {
                so.doi_nhan(cu, moi)?;
                let cb = xoa_kho(&thu_muc, cu);
                so.ghi(&thu_muc)?;
                Some(format!("Đã đổi nhãn `{cu}` → `{moi}`.{cb}"))
            }
        }
        _ => {
            return Err(format!(
                "Lệnh tab tài khoản không hợp lệ: {}",
                lenh.join(" ")
            ));
        }
    };

    Ok(dung_man_hinh(&so, kho.as_ref(), thong_bao.as_deref()))
}
/// The order store of a signed-out or renamed account goes with it (G15 điều 6). A failure does
/// not block signing out (the store is only a copy), but the user is told and `kho xoa` or the next
/// open of the store removes what is left. Returns text to append to the message, empty when fine.
use teams_graph::nho_tam::quen_tai_khoan;

fn xoa_kho(thu_muc: &std::path::Path, nhan: &str) -> String {
    match teams_graph::kho::xoa_tai_khoan(thu_muc, nhan) {
        Ok(_) => String::new(),
        Err(e) => format!(
            " Cảnh báo: chưa xóa được kho đơn trên máy của `{nhan}` ({e}). Dùng lệnh `kho xoa` để xóa sau."
        ),
    }
}
