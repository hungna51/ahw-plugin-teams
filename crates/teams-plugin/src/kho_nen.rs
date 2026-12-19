//! Background sync of the order store (G15 điều 4.1, 5.2): a detached child `kho dong-bo` so the
//! command that asked returns at once. A round that cannot finish in its time goes on at the next
//! trigger (the store keeps the last page it saved). The child prints nothing, so its last error
//! is kept in `kho-<khoa>.loi` for `tim` and `kho trang-thai`.

use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};
use teams_graph::kho;
use teams_graph::nguon::Nguon;
use teams_graph::tai_khoan::{TaiKhoan, thu_muc_du_lieu};

/// Budget of the first full read (the default round is 30 s).
const LAN_DAU_GIAY: u64 = 600;
/// No second child for the same store within this time (every first-page request asks for one).
const CHO_GIAY: u64 = 30;
/// Set to a non-empty value to start no child (tests, or a machine that must stay quiet).
pub const KHONG_NEN: &str = "AHW_TEAMS_KHONG_NEN";

/// Starts `kho dong-bo` for (source, account) and does not wait. `lan_dau` gives it the long
/// budget. `ep` skips the 30 s throttle (after a write the data changed). Best effort: a failure
/// to start is not an error of the caller.
pub fn dong_bo_nen(nguon: &Nguon, tk: &TaiKhoan, lan_dau: bool, ep: bool) {
    if std::env::var_os(KHONG_NEN).is_some_and(|v| !v.is_empty()) {
        return;
    }
    let (Ok(exe), Ok(thu_muc)) = (std::env::current_exe(), thu_muc_du_lieu()) else {
        return;
    };
    // The marker is touched at each start; a fresh one means a child went out a moment ago.
    let dau = thu_muc.join(format!("kho-{}.spawn", kho::khoa(&nguon.list_id, &tk.nhan)));
    let moi = std::fs::metadata(&dau)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|d| d < Duration::from_secs(CHO_GIAY));
    if moi && !ep {
        return;
    }
    let _ = std::fs::write(&dau, b"");
    let mut c = Command::new(exe);
    // Source and account go on stdin: a label may be an address, and argv is visible to others.
    c.args(["kho", "dong-bo"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS (CREATE_NO_WINDOW is ignored together with it: the child has no console).
        c.creation_flags(0x0000_0008);
    }
    // The child handle is dropped: it runs on alone.
    if let Ok(mut con) = c.spawn()
        && let Some(mut vao) = con.stdin.take()
    {
        let giay = if lan_dau { LAN_DAU_GIAY } else { 30 };
        let _ = vao.write_all(
            json!({"toi_da_giay": giay, "nguon": nguon.ten, "tai_khoan": tk.nhan})
                .to_string()
                .as_bytes(),
        );
    }
}

/// After the plugin wrote to the list (G15 điều 5.2c): bring an existing store up to date. No
/// store yet: nothing, the first build starts when the tab opens.
pub fn sau_ghi(nguon: &Nguon, tk: &TaiKhoan) {
    if let Ok(thu_muc) = thu_muc_du_lieu()
        && kho::co_tep(&thu_muc)
    {
        dong_bo_nen(nguon, tk, false, true);
    }
}

fn tep_loi(thu_muc: &Path, khoa: &str) -> std::path::PathBuf {
    thu_muc.join(format!("kho-{khoa}.loi"))
}

/// Keeps (or with `None` clears) the last sync error: time and a short message, no token.
pub fn ghi_loi(thu_muc: &Path, khoa: &str, loi: Option<&str>) {
    let tep = tep_loi(thu_muc, khoa);
    match loi {
        None => {
            let _ = std::fs::remove_file(tep);
        }
        Some(l) => {
            let ngan: String = l.chars().take(200).collect();
            let v = json!({"luc": chrono::Utc::now().to_rfc3339(), "loi": ngan});
            let _ = std::fs::write(tep, v.to_string());
        }
    }
}

/// `{luc, loi}` of the last failed round, if the last round failed.
pub fn doc_loi(thu_muc: &Path, khoa: &str) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(tep_loi(thu_muc, khoa)).ok()?).ok()
}
