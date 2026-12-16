//! Accounts tab (`tab tai-khoan`, P14, specs/plugin-teams.md TK1, TK2, TK7–TK10).

use serde_json::{Map, Value, json};
use std::io::Read;
use std::process::{Command, Stdio};
use teams_graph::tai_khoan::{MacDinh, SoTaiKhoan, TokenStore, kho_token, thu_muc_du_lieu};

fn doc_stdin() -> Result<Value, String> {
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

fn lay_inputs(stdin: &Value) -> Map<String, Value> {
    stdin
        .get("inputs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn o_chu<'a>(inputs: &'a Map<String, Value>, ten: &str) -> &'a str {
    inputs
        .get(ten)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

fn khoi_chay_dang_nhap(nhan: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(exe)
        .args(["login", "--label", nhan])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Không mở được trình đăng nhập: {e}"))?;
    Ok(())
}

fn dung_man_hinh(so: &SoTaiKhoan, kho: &dyn TokenStore, thong_bao: Option<&str>) -> Value {
    let rows: Vec<Value> = so
        .tai_khoan
        .iter()
        .map(|t| {
            let trang_thai = match kho.doc(&t.id) {
                Ok(Some(tok)) if !tok.trim().is_empty() => "Đang đăng nhập",
                _ => "Cần đăng nhập lại",
            };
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
            khoi_chay_dang_nhap(nhan)?;
            Some(format!(
                "Đã mở trình duyệt đăng nhập cho `{nhan}`. Đăng nhập xong hãy bấm Làm mới."
            ))
        }
        ["dang-xuat"] => {
            let nhan = o_chu(&inputs, "nhan");
            so.dang_xuat(nhan, kho.as_ref())?;
            so.ghi(&thu_muc)?;
            Some(format!("Đã đăng xuất `{nhan}`."))
        }
        ["dang-xuat", nhan] => {
            so.dang_xuat(nhan, kho.as_ref())?;
            so.ghi(&thu_muc)?;
            Some(format!("Đã đăng xuất `{nhan}`."))
        }
        ["dang-xuat-tat-ca"] => {
            so.dang_xuat_tat_ca(kho.as_ref())?;
            so.ghi(&thu_muc)?;
            Some("Đã đăng xuất tất cả tài khoản.".into())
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
                so.ghi(&thu_muc)?;
                Some(format!("Đã đổi nhãn `{cu}` → `{moi}`."))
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
