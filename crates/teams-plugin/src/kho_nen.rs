//! Background sync of the order store (G15 điều 4.1, 5.2): a detached child `kho dong-bo` so the
//! command that asked returns at once. A round that cannot finish in its time goes on at the next
//! trigger (the store keeps the last page it saved).

use std::io::Write;
use std::process::{Command, Stdio};
use teams_graph::nguon::Nguon;
use teams_graph::tai_khoan::TaiKhoan;

/// Budget of the first full read (the default round is 30 s).
const LAN_DAU_GIAY: u64 = 600;
/// Set to anything to start no child (tests, or a machine that must stay quiet).
pub const KHONG_NEN: &str = "AHW_TEAMS_KHONG_NEN";

/// Starts `kho dong-bo` for (source, account) and does not wait. `lan_dau` gives it the long
/// budget. Best effort: a failure to start is not an error of the caller.
pub fn dong_bo_nen(nguon: &Nguon, tk: &TaiKhoan, lan_dau: bool) {
    if std::env::var_os(KHONG_NEN).is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut c = Command::new(exe);
    c.args(["kho", "dong-bo", &nguon.ten, &tk.nhan])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | DETACHED_PROCESS
        c.creation_flags(0x0800_0000 | 0x0000_0008);
    }
    // The child handle is dropped: it runs on alone.
    if let Ok(mut con) = c.spawn()
        && let Some(mut vao) = con.stdin.take()
    {
        let giay = if lan_dau { LAN_DAU_GIAY } else { 30 };
        let _ = vao.write_all(format!("{{\"toi_da_giay\":{giay}}}").as_bytes());
    }
}

/// After the plugin wrote to the list (G15 điều 5.2c): bring an existing store up to date. No
/// store yet: nothing, the first build starts when the tab opens.
pub fn sau_ghi(nguon: &Nguon, tk: &TaiKhoan) {
    if let Ok(thu_muc) = teams_graph::tai_khoan::thu_muc_du_lieu()
        && teams_graph::kho::co_tep(&thu_muc)
    {
        dong_bo_nen(nguon, tk, false);
    }
}
