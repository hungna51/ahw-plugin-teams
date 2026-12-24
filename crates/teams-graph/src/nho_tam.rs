//! What rarely changes, remembered between two runs so that opening an order asks for less
//! (`docs/specs/mo-don-nhanh.md` B2). One small file per answer, in a folder per account that
//! signing out removes. Only the reading commands turn it on (`GraphClient::bat_nho`); a write
//! always reads again. The right to edit and tokens are never kept here.

use crate::graph_client::GraphClient;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The team and the names of a channel.
pub const GIAY_KENH: u64 = 7 * 24 * 3600;
/// The name of a person on the site.
pub const GIAY_NGUOI: u64 = 24 * 3600;
/// The columns of a list, the members of a channel.
pub const GIAY_NGAN: u64 = 600;
/// Age at which the 60 second look renews a `GIAY_NGAN` answer, so an open rarely waits for it.
pub const GIAY_LAM_MOI: u64 = 480;

fn ten_sach(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn thu_muc_nho(du_lieu: &Path, tai_khoan_id: &str) -> PathBuf {
    du_lieu.join("nho").join(ten_sach(tai_khoan_id))
}

/// Forgets everything remembered for an account (sign-out).
pub fn quen_tai_khoan(du_lieu: &Path, tai_khoan_id: &str) {
    let _ = std::fs::remove_dir_all(thu_muc_nho(du_lieu, tai_khoan_id));
}

fn bay_gio() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Writes a file whole or not at all: a reader never sees half of it.
pub fn ghi_nguyen(tep: &Path, noi_dung: &[u8]) -> std::io::Result<()> {
    let cha = tep.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(cha)?;
    let tam = tep_tam(tep);
    let kq = std::fs::File::create(&tam)
        .and_then(|mut f| f.write_all(noi_dung))
        .and_then(|()| std::fs::rename(&tam, tep));
    if kq.is_err() {
        let _ = std::fs::remove_file(&tam);
    }
    kq
}

/// A name next to `tep` for the bytes on their way.
pub(crate) fn tep_tam(tep: &Path) -> PathBuf {
    tep.with_file_name(format!(".{}.dang-tai", uuid::Uuid::new_v4().simple()))
}

impl GraphClient {
    /// Remembers under `du_lieu/nho/<account>` from now on.
    pub fn bat_nho(&mut self, du_lieu: &Path) {
        self.nho = Some(thu_muc_nho(du_lieu, &self.tai_khoan().id));
    }

    /// The answer kept under `khoa` when it is under `giay` old. A file that cannot be read
    /// counts as nothing.
    pub(crate) fn nho_doc(&self, khoa: &str, giay: u64) -> Option<Value> {
        let tep = self.nho.as_ref()?.join(format!("{}.json", ten_sach(khoa)));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(tep).ok()?).ok()?;
        let tuoi = bay_gio().checked_sub(v["luc"].as_u64()?)?;
        (tuoi < giay).then(|| v["v"].clone())
    }

    /// The memory is a help: a folder that cannot be written costs one more read next time.
    pub(crate) fn nho_ghi(&self, khoa: &str, v: &Value) {
        if let Some(thu_muc) = &self.nho {
            let s = json!({ "luc": bay_gio(), "v": v }).to_string();
            let _ = ghi_nguyen(
                &thu_muc.join(format!("{}.json", ten_sach(khoa))),
                s.as_bytes(),
            );
        }
    }

    pub(crate) fn nho_quen(&self, khoa: &str) {
        if let Some(thu_muc) = &self.nho {
            let _ = std::fs::remove_file(thu_muc.join(format!("{}.json", ten_sach(khoa))));
        }
    }
}
