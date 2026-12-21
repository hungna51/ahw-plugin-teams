//! G15 order store: a small SQLite copy of four fields per order (code, doer, checker, note)
//! for accent-folded search. SharePoint stays the source of truth; the file can be deleted any time.
//!
//! One file `kho.sqlite` serves every (source, account) pair, told apart by `khoa`: a short hash
//! of the list id and the account label (no names, no GUIDs). This slice holds the file, the
//! schema, the rebuild rules and the records; sync and search come later.

use crate::nguon::Vai;
use crate::parse_graph::{bo_dau, bo_html};
use crate::tai_khoan::SoTaiKhoan;
use rusqlite::{
    Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior, params,
    params_from_iter,
};
use sha2::{Digest, Sha256};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;

/// Schema version (`PRAGMA user_version` for the file, `kho_meta.phien_ban` for a key).
pub const PHIEN_BAN_GIAN_DO: i64 = 1;
/// Version of `bo_dau`. Bump it when the fold changes: `tim` is then recomputed.
pub const PHIEN_BAN_BO_DAU: i64 = 1;
/// The note keeps this many characters (spec G15, N4).
pub const CHU_Y_TOI_DA: usize = 500;
pub const TEN_TEP: &str = "kho.sqlite";
/// Separates several names inside one field.
const NGAN_TEN: char = '\n';
/// Key suffix of the shadow generation a full resync builds (spec G15 điều 6, 410).
const HAU_TO_BONG: &str = "#";
/// Roles whose column assignment decides the store; changing one rebuilds it.
const VAI_KHO: [Vai; 3] = [Vai::NguoiLam, Vai::NguoiCheck, Vai::ChuY];

const GIAN_DO: &str = "
CREATE TABLE IF NOT EXISTS kho_don (
    khoa TEXT NOT NULL, id INTEGER NOT NULL, ma TEXT NOT NULL, nguoi_lam TEXT NOT NULL,
    nguoi_check TEXT NOT NULL, chu_y TEXT NOT NULL, tim TEXT NOT NULL, sua TEXT NOT NULL,
    PRIMARY KEY (khoa, id)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS kho_meta (
    khoa TEXT PRIMARY KEY, nguon TEXT NOT NULL, tai_khoan TEXT NOT NULL, delta TEXT,
    cap_nhat TEXT, vai TEXT NOT NULL, phien_ban INTEGER NOT NULL,
    phien_ban_bo_dau INTEGER NOT NULL, trang_thai TEXT NOT NULL
);";

fn loi(e: rusqlite::Error) -> String {
    format!("Kho đơn trên máy gặp lỗi: {e}")
}

/// Short store key for a list and an account label.
pub fn khoa(list_id: &str, tai_khoan: &str) -> String {
    let mut h = Sha256::new();
    h.update(list_id.as_bytes());
    h.update([0]);
    h.update(tai_khoan.as_bytes());
    h.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The search string: the four fields joined, accent-folded, lowercase.
pub fn chuoi_tim(ma: &str, nguoi_lam: &str, nguoi_check: &str, chu_y: &str) -> String {
    bo_dau(&format!("{ma} {nguoi_lam} {nguoi_check} {chu_y}").replace(NGAN_TEN, " "))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanGhi {
    /// SharePoint item `ID`.
    pub id: i64,
    pub ma: String,
    /// Display names joined by newlines.
    pub nguoi_lam: String,
    pub nguoi_check: String,
    pub chu_y: String,
    /// `lastModifiedDateTime`.
    pub sua: String,
    pub tim: String,
}

impl BanGhi {
    pub fn moi(
        id: i64,
        ma: &str,
        nguoi_lam: &[&str],
        nguoi_check: &[&str],
        chu_y: &str,
        sua: &str,
    ) -> Self {
        let ghep = |ds: &[&str]| {
            ds.iter()
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(&NGAN_TEN.to_string())
        };
        let (nguoi_lam, nguoi_check) = (ghep(nguoi_lam), ghep(nguoi_check));
        let chu_y: String = bo_html(chu_y).chars().take(CHU_Y_TOI_DA).collect();
        let ma = ma.trim().to_string();
        let tim = chuoi_tim(&ma, &nguoi_lam, &nguoi_check, &chu_y);
        Self {
            id,
            ma,
            nguoi_lam,
            nguoi_check,
            chu_y,
            sua: sua.to_string(),
            tim,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrangThai {
    pub so_don: i64,
    pub cap_nhat: Option<String>,
    pub dang_lap: bool,
    /// Size of the whole `kho.sqlite` file in bytes.
    pub kich_thuoc: u64,
}

pub struct Kho {
    conn: Connection,
    khoa: String,
    tep: PathBuf,
    mo_ta: MoTa,
}

/// What it takes to open the same store again after the file was replaced.
#[derive(Clone)]
struct MoTa {
    thu_muc: PathBuf,
    list_id: String,
    nguon: String,
    tai_khoan: String,
    vai: String,
}

/// An internal error that remembers whether the file looks corrupt.
struct Loi {
    msg: String,
    hong: bool,
}

impl From<rusqlite::Error> for Loi {
    fn from(e: rusqlite::Error) -> Self {
        Self {
            hong: la_tep_hong(&e),
            msg: loi(e),
        }
    }
}

impl From<String> for Loi {
    fn from(msg: String) -> Self {
        Self { msg, hong: false }
    }
}

/// True when the data folder already has a store file.
pub fn co_tep(thu_muc: &Path) -> bool {
    thu_muc.join(TEN_TEP).is_file()
}

fn ket_noi(tep: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(tep)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    // A search scans the whole store: map the file and keep 64 MB of pages instead of 2 MB.
    conn.query_row("PRAGMA mmap_size = 268435456", [], |_| Ok(()))?;
    conn.pragma_update(None, "cache_size", -65536)?;
    // Deleted names must not linger in free pages.
    conn.pragma_update(None, "secure_delete", "ON")?;
    let doc = |c: &Connection| c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
    // Only a fresh or foreign file takes the write lock; a normal open stays a reader.
    if doc(&conn)? != PHIEN_BAN_GIAN_DO {
        let tx = Transaction::new_unchecked(&conn, TransactionBehavior::Immediate)?;
        let hien = doc(&tx)?;
        if hien != PHIEN_BAN_GIAN_DO {
            if hien != 0 {
                // Unknown schema: the store is only a copy, so rebuild it.
                tx.execute_batch("DROP TABLE IF EXISTS kho_don; DROP TABLE IF EXISTS kho_meta;")?;
            }
            tx.execute_batch(GIAN_DO)?;
            tx.pragma_update(None, "user_version", PHIEN_BAN_GIAN_DO)?;
        }
        tx.commit()?;
    }
    Ok(conn)
}

fn la_tep_hong(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

/// Moves a corrupt store aside as `.hong`. Says so when another program holds the file.
fn doi_ten_hong(thu_muc: &Path) -> Result<(), String> {
    const GIU: &str = "đang bị chương trình khác giữ. Hãy đóng chương trình đó rồi thử lại.";
    let tep = thu_muc.join(TEN_TEP);
    let hong = thu_muc.join(format!("{TEN_TEP}.hong"));
    if hong.exists() && std::fs::remove_file(&hong).is_err() {
        return Err(format!("Không xóa được tệp kho hỏng cũ vì {GIU}"));
    }
    for hau_to in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(thu_muc.join(format!("{TEN_TEP}{hau_to}")));
    }
    std::fs::rename(&tep, &hong).map_err(|_| format!("Kho đơn trên máy bị hỏng nhưng tệp {GIU}"))
}

/// Opens the shared file. A corrupt one is renamed to `.hong` and a new one is made.
fn mo_ket_noi(thu_muc: &Path) -> Result<(Connection, PathBuf), String> {
    std::fs::create_dir_all(thu_muc).map_err(|_| "Không tạo được thư mục dữ liệu của kho đơn.")?;
    let tep = thu_muc.join(TEN_TEP);
    match ket_noi(&tep) {
        Ok(c) => Ok((c, tep)),
        Err(e) if la_tep_hong(&e) => {
            doi_ten_hong(thu_muc)?;
            Ok((ket_noi(&tep).map_err(loi)?, tep))
        }
        Err(e) => Err(loi(e)),
    }
}

/// Role to column for the roles the store depends on, as a stable string.
fn chuoi_vai(vai: &BTreeMap<Vai, String>) -> String {
    let cac: BTreeMap<&str, &str> = VAI_KHO
        .iter()
        .filter_map(|v| vai.get(v).map(|c| (v.ten(), c.as_str())))
        .collect();
    serde_json::to_string(&cac).unwrap_or_default()
}

type DongMeta = (String, i64, i64);

fn doc_meta(c: &Connection, khoa: &str) -> rusqlite::Result<Option<DongMeta>> {
    c.query_row(
        "SELECT vai, phien_ban, phien_ban_bo_dau FROM kho_meta WHERE khoa = ?1",
        [khoa],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
}

/// Drops stores whose account label is no longer in `accounts.json` (left behind by a failed
/// sign-out clean-up). With no readable account list nothing is dropped.
fn xoa_mo_coi(conn: &Connection, thu_muc: &Path) -> rusqlite::Result<()> {
    if !thu_muc.join("accounts.json").is_file() {
        return Ok(());
    }
    let Ok(so) = SoTaiKhoan::doc(thu_muc) else {
        return Ok(());
    };
    let nhan: Vec<&str> = so.tai_khoan.iter().map(|t| t.nhan.as_str()).collect();
    let dk = if nhan.is_empty() {
        "1 = 1".to_string()
    } else {
        format!("tai_khoan NOT IN ({})", vec!["?"; nhan.len()].join(","))
    };
    let co: bool = conn.query_row(
        &format!("SELECT EXISTS (SELECT 1 FROM kho_meta WHERE {dk})"),
        params_from_iter(&nhan),
        |r| r.get(0),
    )?;
    if !co {
        return Ok(());
    }
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    tx.execute(
        &format!("DELETE FROM kho_don WHERE khoa IN (SELECT khoa FROM kho_meta WHERE {dk})"),
        params_from_iter(&nhan),
    )?;
    tx.execute(
        &format!("DELETE FROM kho_meta WHERE {dk}"),
        params_from_iter(&nhan),
    )?;
    tx.commit()
}

impl Kho {
    /// Opens the store of one (source, account). Applies the rebuild rules (spec G15 điều 2.4):
    /// changed roles or schema version drop this key's rows; changed fold version recomputes `tim`.
    /// A corrupt file is moved aside once and the open is tried again.
    pub fn mo(
        thu_muc: &Path,
        list_id: &str,
        nguon: &str,
        tai_khoan: &str,
        vai: &BTreeMap<Vai, String>,
    ) -> Result<Self, String> {
        let mo_ta = MoTa {
            thu_muc: thu_muc.to_path_buf(),
            list_id: list_id.to_string(),
            nguon: nguon.to_string(),
            tai_khoan: tai_khoan.to_string(),
            vai: chuoi_vai(vai),
        };
        match Self::mo_mot_lan(mo_ta.clone()) {
            Err(l) if l.hong => {
                doi_ten_hong(&mo_ta.thu_muc)?;
                Self::mo_mot_lan(mo_ta).map_err(|l| l.msg)
            }
            kq => kq.map_err(|l| l.msg),
        }
    }

    fn mo_mot_lan(mo_ta: MoTa) -> Result<Self, Loi> {
        let (mut conn, tep) = mo_ket_noi(&mo_ta.thu_muc)?;
        let khoa = khoa(&mo_ta.list_id, &mo_ta.tai_khoan);
        let dung = |cu: &Option<DongMeta>| matches!(cu, Some((v, pb, _)) if *v == mo_ta.vai && *pb == PHIEN_BAN_GIAN_DO);
        // Read first: a normal open must not take the write lock.
        let cu = doc_meta(&conn, &khoa)?;
        if !dung(&cu) || cu.as_ref().is_some_and(|c| c.2 != PHIEN_BAN_BO_DAU) {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let cu = doc_meta(&tx, &khoa)?;
            // A shadow built under the old roles or fold would swap in stale rows.
            let bong = format!("{khoa}{HAU_TO_BONG}");
            tx.execute("DELETE FROM kho_don WHERE khoa = ?1", [&bong])?;
            tx.execute("DELETE FROM kho_meta WHERE khoa = ?1", [&bong])?;
            if dung(&cu) {
                if cu.is_some_and(|c| c.2 != PHIEN_BAN_BO_DAU) {
                    tinh_lai_tim(&tx, &khoa)?;
                }
            } else {
                tx.execute("DELETE FROM kho_don WHERE khoa = ?1", [&khoa])?;
                tx.execute(
                    "INSERT OR REPLACE INTO kho_meta VALUES (?1, ?2, ?3, NULL, NULL, ?4, ?5, ?6, 'dang_lap')",
                    params![
                        khoa,
                        mo_ta.nguon,
                        mo_ta.tai_khoan,
                        mo_ta.vai,
                        PHIEN_BAN_GIAN_DO,
                        PHIEN_BAN_BO_DAU
                    ],
                )?;
            }
            tx.commit()?;
        }
        xoa_mo_coi(&conn, &mo_ta.thu_muc)?;
        Ok(Self {
            conn,
            khoa,
            tep,
            mo_ta,
        })
    }

    /// Runs `f`; on a corrupt-file error moves the file aside, reopens, and runs `f` once more.
    fn thu_lai<T>(&mut self, f: impl Fn(&mut Kho) -> Result<T, Loi>) -> Result<T, String> {
        match f(self) {
            Err(l) if l.hong => {
                // Let go of the file first: a held file cannot be renamed.
                self.conn = Connection::open_in_memory().map_err(loi)?;
                doi_ten_hong(&self.mo_ta.thu_muc)?;
                *self = Self::mo_mot_lan(self.mo_ta.clone()).map_err(|l| l.msg)?;
                f(self).map_err(|l| l.msg)
            }
            kq => kq.map_err(|l| l.msg),
        }
    }

    /// Writes a batch in one transaction: all of it or none. A repeated `id` replaces the old row.
    pub fn ghi_lo(&mut self, lo: &[BanGhi]) -> Result<(), String> {
        self.thu_lai(|k| {
            let tx = k.conn.transaction()?;
            {
                let mut cau = tx.prepare_cached(
                    "INSERT OR REPLACE INTO kho_don VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )?;
                for b in lo {
                    cau.execute(params![
                        k.khoa,
                        b.id,
                        b.ma,
                        b.nguoi_lam,
                        b.nguoi_check,
                        b.chu_y,
                        b.tim,
                        b.sua
                    ])?;
                }
            }
            Ok(tx.commit()?)
        })
    }

    pub fn lay(&mut self, id: i64) -> Result<Option<BanGhi>, String> {
        self.thu_lai(|k| {
            Ok(k.conn
                .query_row(
                    "SELECT id, ma, nguoi_lam, nguoi_check, chu_y, sua, tim FROM kho_don WHERE khoa = ?1 AND id = ?2",
                    params![k.khoa, id],
                    |r| {
                        Ok(BanGhi {
                            id: r.get(0)?,
                            ma: r.get(1)?,
                            nguoi_lam: r.get(2)?,
                            nguoi_check: r.get(3)?,
                            chu_y: r.get(4)?,
                            sua: r.get(5)?,
                            tim: r.get(6)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    pub fn khoa(&self) -> &str {
        &self.khoa
    }

    /// `(delta or next-page link, trang_thai)` of any key, `None` if the key has no meta row.
    pub fn meta_khoa(&mut self, khoa: &str) -> Result<Option<(Option<String>, String)>, String> {
        self.thu_lai(|k| {
            Ok(k.conn
                .query_row(
                    "SELECT delta, trang_thai FROM kho_meta WHERE khoa = ?1",
                    [khoa],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?)
        })
    }

    /// Link and state of this key's shadow, only if it was built under the same roles and
    /// versions as the live store; any other shadow is stale and counts as absent.
    pub fn meta_bong(&mut self) -> Result<Option<(Option<String>, String)>, String> {
        self.thu_lai(|k| {
            let bong = format!("{}{HAU_TO_BONG}", k.khoa);
            Ok(k.conn
                .query_row(
                    "SELECT b.delta, b.trang_thai FROM kho_meta b JOIN kho_meta a ON a.khoa = ?1 \
                     WHERE b.khoa = ?2 AND b.vai = a.vai AND b.phien_ban = a.phien_ban \
                     AND b.phien_ban_bo_dau = a.phien_ban_bo_dau",
                    [&k.khoa, &bong],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?)
        })
    }

    /// Starts (or restarts) the shadow generation of this key: an empty `dang_lap` copy that a
    /// full resync fills while the live rows stay searchable. Returns the shadow key.
    pub fn mo_bong(&mut self) -> Result<String, String> {
        self.thu_lai(|k| {
            let bong = format!("{}{HAU_TO_BONG}", k.khoa);
            let tx = k.conn.transaction()?;
            tx.execute("DELETE FROM kho_don WHERE khoa = ?1", [&bong])?;
            tx.execute(
                "INSERT OR REPLACE INTO kho_meta SELECT ?1, nguon, tai_khoan, NULL, NULL, vai, phien_ban, \
                 phien_ban_bo_dau, 'dang_lap' FROM kho_meta WHERE khoa = ?2",
                params![bong, k.khoa],
            )?;
            tx.commit()?;
            Ok(bong)
        })
    }

    /// Drops this key's rows and link so the full read starts again (state `dang_lap`).
    pub fn lam_lai(&mut self) -> Result<(), String> {
        self.thu_lai(|k| {
            let tx = k.conn.transaction()?;
            tx.execute("DELETE FROM kho_don WHERE khoa = ?1", [&k.khoa])?;
            tx.execute(
                "UPDATE kho_meta SET delta = NULL, cap_nhat = NULL, trang_thai = 'dang_lap' WHERE khoa = ?1",
                [&k.khoa],
            )?;
            Ok(tx.commit()?)
        })
    }

    /// One sync batch in one transaction: upsert `lo`, delete `xoa` (ids), save the link.
    /// `xong = Some(time)` ends the round: the key becomes `san_sang`; if `khoa` is the shadow
    /// key, its rows replace the live ones in the same transaction.
    pub fn luu_lo(
        &mut self,
        khoa: &str,
        lo: &[BanGhi],
        xoa: &[i64],
        delta: Option<&str>,
        xong: Option<&str>,
    ) -> Result<(), String> {
        self.thu_lai(|k| {
            let tx = k.conn.transaction()?;
            {
                let mut them = tx.prepare_cached(
                    "INSERT OR REPLACE INTO kho_don VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )?;
                for b in lo {
                    them.execute(params![
                        khoa,
                        b.id,
                        b.ma,
                        b.nguoi_lam,
                        b.nguoi_check,
                        b.chu_y,
                        b.tim,
                        b.sua
                    ])?;
                }
                let mut bo = tx.prepare_cached("DELETE FROM kho_don WHERE khoa = ?1 AND id = ?2")?;
                for id in xoa {
                    bo.execute(params![khoa, id])?;
                }
            }
            let muc = if xong.is_some() { &k.khoa } else { khoa };
            if xong.is_some() && khoa != k.khoa {
                tx.execute("DELETE FROM kho_don WHERE khoa = ?1", [&k.khoa])?;
                tx.execute(
                    "UPDATE kho_don SET khoa = ?1 WHERE khoa = ?2",
                    params![k.khoa, khoa],
                )?;
                tx.execute("DELETE FROM kho_meta WHERE khoa = ?1", [khoa])?;
            }
            tx.execute(
                "UPDATE kho_meta SET delta = ?2, cap_nhat = COALESCE(?3, cap_nhat), \
                 trang_thai = CASE WHEN ?3 IS NULL THEN trang_thai ELSE 'san_sang' END WHERE khoa = ?1",
                params![muc, delta, xong],
            )?;
            Ok(tx.commit()?)
        })
    }

    pub fn trang_thai(&mut self) -> Result<TrangThai, String> {
        self.thu_lai(|k| {
            let so_don = k.conn.query_row(
                "SELECT COUNT(*) FROM kho_don WHERE khoa = ?1",
                [&k.khoa],
                |r| r.get(0),
            )?;
            let (cap_nhat, tt): (Option<String>, String) = k.conn.query_row(
                "SELECT cap_nhat, trang_thai FROM kho_meta WHERE khoa = ?1",
                [&k.khoa],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Ok(TrangThai {
                so_don,
                cap_nhat,
                dang_lap: tt == "dang_lap",
                kich_thuoc: std::fs::metadata(&k.tep).map(|m| m.len()).unwrap_or(0),
            })
        })
    }

    /// Deletes this store's rows and its meta; returns how many orders went.
    pub fn xoa(self) -> Result<i64, String> {
        xoa_cac(&self.conn, "khoa = ?1 OR khoa = ?1 || '#'", &self.khoa)
    }
}

/// Recomputes `tim` in pages of 5000 rows keyed on `id`, inside the caller's transaction.
fn tinh_lai_tim(tx: &Transaction, khoa: &str) -> rusqlite::Result<()> {
    type Hang = (i64, String, String, String, String);
    let mut sau = i64::MIN;
    loop {
        let hang: Vec<Hang> = tx
            .prepare_cached(
                "SELECT id, ma, nguoi_lam, nguoi_check, chu_y FROM kho_don
                 WHERE khoa = ?1 AND id > ?2 ORDER BY id LIMIT 5000",
            )?
            .query_map(params![khoa, sau], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<Result<_, _>>()?;
        let Some(cuoi) = hang.last() else { break };
        sau = cuoi.0;
        for (id, ma, nl, nc, cy) in hang {
            tx.execute(
                "UPDATE kho_don SET tim = ?1 WHERE khoa = ?2 AND id = ?3",
                params![chuoi_tim(&ma, &nl, &nc, &cy), khoa, id],
            )?;
        }
    }
    tx.execute(
        "UPDATE kho_meta SET phien_ban_bo_dau = ?1 WHERE khoa = ?2",
        params![PHIEN_BAN_BO_DAU, khoa],
    )?;
    Ok(())
}

/// Deletes the stores matching `dieu_kien` on `kho_meta` (one bound text), orders first,
/// both tables in one transaction.
fn xoa_cac(conn: &Connection, dieu_kien: &str, gia_tri: &str) -> Result<i64, String> {
    let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate).map_err(loi)?;
    let da_xoa = tx
        .execute(
            &format!(
                "DELETE FROM kho_don WHERE khoa IN (SELECT khoa FROM kho_meta WHERE {dieu_kien})"
            ),
            [gia_tri],
        )
        .map_err(loi)?;
    tx.execute(
        &format!("DELETE FROM kho_meta WHERE {dieu_kien}"),
        [gia_tri],
    )
    .map_err(loi)?;
    tx.commit().map_err(loi)?;
    // Fold the WAL back so deleted names do not stay in the side file.
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    Ok(da_xoa as i64)
}

/// Deletes every store of one account label (sign-out, spec G15 điều 6), and any store whose
/// account is gone. No file means nothing to do.
pub fn xoa_tai_khoan(thu_muc: &Path, nhan: &str) -> Result<i64, String> {
    if !co_tep(thu_muc) {
        return Ok(0);
    }
    let (conn, _) = mo_ket_noi(thu_muc)?;
    let n = xoa_cac(&conn, "tai_khoan = ?1", nhan)?;
    xoa_mo_coi(&conn, thu_muc).map_err(loi)?;
    Ok(n)
}

/// Hard cap on ids returned by `tim`: SharePoint takes at most 500 values in `ID In`.
pub const TIM_TOI_DA: usize = 500;
/// Characters kept around the match in a `chu_y` suggestion.
const CUM_CHU_Y: usize = 40;
/// A store updated longer ago than this is `cu` (spec G15, N5).
const CU_SAU_GIAY: i64 = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KetQuaTim {
    pub ids: Vec<i64>,
    pub tong: i64,
    pub bi_cat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoiY {
    /// `ma`, `nguoi_lam`, `nguoi_check` or `chu_y`.
    pub loai: &'static str,
    /// Original accented text.
    pub gia_tri: String,
    pub so_don: i64,
}

/// True when the store was never updated or not within the last 5 minutes.
pub fn cu(cap_nhat: Option<&str>) -> bool {
    cap_nhat
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .is_none_or(|t| (chrono::Utc::now() - t.to_utc()).num_seconds() > CU_SAU_GIAY)
}

/// Folded words of a query; empty for a blank query.
fn tu_khoa(chuoi: &str) -> Vec<String> {
    bo_dau(chuoi).split_whitespace().map(String::from).collect()
}

impl Kho {
    /// Orders where every word of `chuoi` is a substring of `tim` and every name in `nguoi`
    /// is exactly one of the two people fields. Rank: code prefix, people, note; ties: longer
    /// then larger code first (same as a numeric order for codes of one pattern).
    /// A blank `chuoi` with no `nguoi` finds nothing.
    pub fn tim(
        &mut self,
        chuoi: &str,
        nguoi: &[String],
        gioi_han: usize,
    ) -> Result<KetQuaTim, String> {
        let tu = tu_khoa(chuoi);
        let nguoi: Vec<&str> = nguoi
            .iter()
            .map(|n| n.trim())
            .filter(|n| !n.is_empty() && !n.contains(NGAN_TEN))
            .collect();
        if tu.is_empty() && nguoi.is_empty() {
            return Ok(KetQuaTim {
                ids: vec![],
                tong: 0,
                bi_cat: false,
            });
        }
        let gioi_han = gioi_han.min(TIM_TOI_DA);
        let mut dk = String::from("khoa = ?");
        let mut ps = vec![self.khoa.clone()];
        for t in &tu {
            dk += " AND instr(tim, ?) > 0";
            ps.push(t.clone());
        }
        for n in nguoi {
            dk += " AND (instr(char(10)||nguoi_lam||char(10), char(10)||?||char(10)) > 0
                      OR instr(char(10)||nguoi_check||char(10), char(10)||?||char(10)) > 0)";
            ps.extend([n.to_string(), n.to_string()]);
        }
        // Rank in Rust over the matches only (SQLite's sorter was 5x slower than the scan itself),
        // streaming rows and keeping the best `gioi_han` in a heap whose top is the worst kept.
        let sql = format!("SELECT id, ma, tim, nguoi_lam, nguoi_check FROM kho_don WHERE {dk}");
        // Order: rank, then longer code, then larger code, then larger id (smaller = better).
        type Hang = (u8, Reverse<usize>, Reverse<String>, Reverse<i64>);
        let (mut ket, tong) = self.thu_lai(|k| {
            let mut cau = k.conn.prepare_cached(&sql)?;
            let mut rows = cau.query(params_from_iter(&ps))?;
            let mut heap: BinaryHeap<Hang> = BinaryHeap::new();
            let mut tong = 0_i64;
            while let Some(r) = rows.next()? {
                tong += 1;
                if gioi_han == 0 {
                    continue;
                }
                let (id, ma, tim, nl, nc): (i64, String, String, String, String) =
                    (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
                let hang = match tu.first() {
                    Some(dau) if tim.starts_with(dau.as_str()) => 0,
                    // The people sit between the code and the note inside `tim`.
                    Some(_) => {
                        let nguoi: String = tim
                            .chars()
                            .skip(ma.chars().count() + 1)
                            .take(nl.chars().count() + nc.chars().count() + 1)
                            .collect();
                        u8::from(!tu.iter().any(|t| nguoi.contains(t.as_str()))) + 1
                    }
                    None => 0,
                };
                heap.push((hang, Reverse(ma.chars().count()), Reverse(ma), Reverse(id)));
                if heap.len() > gioi_han {
                    heap.pop();
                }
            }
            Ok((heap.into_sorted_vec(), tong))
        })?;
        Ok(KetQuaTim {
            ids: ket.drain(..).map(|h| h.3.0).collect(),
            tong,
            bi_cat: tong > TIM_TOI_DA as i64,
        })
    }

    /// Up to `toi_da` suggestions from code, doer, checker and note, matching the whole folded
    /// `chuoi` as a substring. Order: prefix match, more orders, then text. Candidates come from
    /// at most 3000 matching rows (code prefix first, then word starts, then the rest); each
    /// chosen suggestion gets its exact `so_don` from a count over the whole store.
    pub fn goi_y(&mut self, chuoi: &str, toi_da: usize) -> Result<Vec<GoiY>, String> {
        let q = bo_dau(chuoi);
        if q.is_empty() {
            return Ok(vec![]);
        }
        const MAU: usize = 3000;
        const THU_TU: [&str; 4] = ["ma", "nguoi_lam", "nguoi_check", "chu_y"];
        self.thu_lai(|k| {
            let mut dem: BTreeMap<(&'static str, String), i64> = BTreeMap::new();
            let mut da_thay: HashSet<i64> = HashSet::new();
            for loc in [
                "instr(tim, ?2) = 1",
                "instr(tim, ' ' || ?2) > 0",
                "instr(tim, ?2) > 0",
            ] {
                if da_thay.len() >= MAU {
                    break;
                }
                let mut cau = k.conn.prepare_cached(&format!(
                    "SELECT id, ma, nguoi_lam, nguoi_check, chu_y FROM kho_don
                     WHERE khoa = ?1 AND {loc} LIMIT {MAU}"
                ))?;
                let mut hang = cau.query(params![k.khoa, q])?;
                while let Some(h) = hang.next()? {
                    if da_thay.len() >= MAU || !da_thay.insert(h.get(0)?) {
                        continue;
                    }
                    let mut gap = |loai, gia_tri: &str| {
                        if !gia_tri.is_empty() && bo_dau(gia_tri).contains(&q) {
                            *dem.entry((loai, gia_tri.to_string())).or_insert(0) += 1;
                        }
                    };
                    gap("ma", &h.get::<_, String>(1)?);
                    for (loai, cot) in [("nguoi_lam", 2), ("nguoi_check", 3)] {
                        let ten: String = h.get(cot)?;
                        // The same name twice in one field counts one order.
                        let mut da: Vec<&str> = vec![];
                        for t in ten.split(NGAN_TEN) {
                            if !da.contains(&t) {
                                da.push(t);
                                gap(loai, t);
                            }
                        }
                    }
                    if let Some(cum) = cum_chu_y(&h.get::<_, String>(4)?, &q) {
                        gap("chu_y", &cum);
                    }
                }
            }
            let xep = |v: &mut Vec<(bool, GoiY, String)>| {
                v.sort_by(|a, b| {
                    let pos = |g: &GoiY| THU_TU.iter().position(|l| *l == g.loai);
                    (a.0, -a.1.so_don, &a.2, &a.1.gia_tri, pos(&a.1)).cmp(&(
                        b.0,
                        -b.1.so_don,
                        &b.2,
                        &b.1.gia_tri,
                        pos(&b.1),
                    ))
                });
            };
            let mut v: Vec<(bool, GoiY, String)> = dem
                .into_iter()
                .map(|((loai, gia_tri), so_don)| {
                    let f = bo_dau(&gia_tri);
                    (
                        !f.starts_with(&q),
                        GoiY {
                            loai,
                            gia_tri,
                            so_don,
                        },
                        f,
                    )
                })
                .collect();
            xep(&mut v);
            v.truncate(toi_da);
            for (_, g, f) in &mut v {
                g.so_don = k.dem_gia_tri(g.loai, &g.gia_tri, f)?;
            }
            xep(&mut v);
            Ok(v.into_iter().map(|x| x.1).collect())
        })
    }

    /// Exact number of orders holding a suggested value in its field (`f` is its folded text).
    fn dem_gia_tri(&self, loai: &str, gia_tri: &str, f: &str) -> rusqlite::Result<i64> {
        let ten =
            |cot: &str| format!("instr(char(10)||{cot}||char(10), char(10)||?2||char(10)) > 0");
        let ket_qua = |dk: &str, tham_so: &str| {
            self.conn.query_row(
                &format!("SELECT COUNT(*) FROM kho_don WHERE khoa = ?1 AND {dk}"),
                params![self.khoa, tham_so],
                |r| r.get(0),
            )
        };
        match loai {
            "ma" => ket_qua("ma = ?2", gia_tri),
            "nguoi_lam" => ket_qua(&ten("nguoi_lam"), gia_tri),
            "nguoi_check" => ket_qua(&ten("nguoi_check"), gia_tri),
            _ => {
                // The phrase sits inside the note: filter on `tim`, then check the note itself.
                let mut cau = self
                    .conn
                    .prepare("SELECT chu_y FROM kho_don WHERE khoa = ?1 AND instr(tim, ?2) > 0")?;
                let mut hang = cau.query(params![self.khoa, f])?;
                let mut n = 0;
                while let Some(h) = hang.next()? {
                    n += i64::from(bo_dau(&h.get::<_, String>(0)?).contains(f));
                }
                Ok(n)
            }
        }
    }

    /// Distinct people from both person fields with their order count, most orders first.
    /// `chuoi` filters by folded words (blank: everyone).
    pub fn nguoi(&mut self, chuoi: &str, gioi_han: usize) -> Result<Vec<(String, i64)>, String> {
        let tu = tu_khoa(chuoi);
        self.thu_lai(|k| {
            let mut dk = String::from("khoa = ?");
            let mut ps = vec![k.khoa.clone()];
            for t in &tu {
                dk += " AND instr(tim, ?) > 0";
                ps.push(t.clone());
            }
            let mut cau = k.conn.prepare(&format!(
                "SELECT nguoi_lam, nguoi_check FROM kho_don WHERE {dk} AND (nguoi_lam <> '' OR nguoi_check <> '')"
            ))?;
            let mut hang = cau.query(params_from_iter(&ps))?;
            let mut dem: BTreeMap<String, i64> = BTreeMap::new();
            while let Some(h) = hang.next()? {
                let (a, b): (String, String) = (h.get(0)?, h.get(1)?);
                let mut da: Vec<&str> = vec![];
                for t in a.split(NGAN_TEN).chain(b.split(NGAN_TEN)) {
                    if !t.is_empty() && !da.contains(&t) {
                        da.push(t);
                        *dem.entry(t.to_string()).or_insert(0) += 1;
                    }
                }
            }
            let mut v: Vec<(String, i64)> = dem
                .into_iter()
                .filter(|(n, _)| {
                    let f = bo_dau(n);
                    tu.iter().all(|t| f.contains(t.as_str()))
                })
                .collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            v.truncate(gioi_han);
            Ok(v)
        })
    }
}

/// Minimal order fields used to match Teams messages and filter AI-assigned orders.
#[derive(Debug, Clone)]
pub struct DonTomTat {
    pub id: String,
    pub ma: String,
    pub nguoi_lam: String,
    pub nguoi_check: String,
}

/// Maps `source_name -> lowercased order code -> DonTomTat` for matching
/// channel messages to local orders without extra Graph requests.
pub fn ban_do_don_thong_bao(thu_muc: &Path) -> BTreeMap<String, BTreeMap<String, DonTomTat>> {
    let mut map: BTreeMap<String, BTreeMap<String, DonTomTat>> = BTreeMap::new();
    let db = thu_muc.join(TEN_TEP);
    let Ok(conn) = Connection::open(db) else {
        return map;
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT m.nguon, d.id, d.ma, d.nguoi_lam, d.nguoi_check
         FROM kho_don d
         JOIN kho_meta m ON m.khoa = d.khoa",
    ) else {
        return map;
    };
    let Ok(rows) = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            DonTomTat {
                id: r.get::<_, i64>(1)?.to_string(),
                ma: r.get::<_, String>(2)?,
                nguoi_lam: r.get::<_, String>(3)?,
                nguoi_check: r.get::<_, String>(4)?,
            },
        ))
    }) else {
        return map;
    };
    for (nguon, don) in rows.flatten() {
        let key = don.ma.trim().to_ascii_lowercase();
        if !key.is_empty() {
            map.entry(nguon).or_default().insert(key, don);
        }
    }
    map
}

/// Folds one character the way `bo_dau` does, without the trim.
fn bo_dau_ky_tu(c: char) -> String {
    let mut s = String::new();
    for d in c.to_string().nfd() {
        if !('\u{0300}'..='\u{036F}').contains(&d) {
            s.extend(if matches!(d, 'đ' | 'Đ') { 'd' } else { d }.to_lowercase());
        }
    }
    s
}

/// About 40 characters of the note around the first folded match of `q`, cut from the
/// original text (accents kept, also when the note is in decomposed form).
fn cum_chu_y(chu_y: &str, q: &str) -> Option<String> {
    let goc: Vec<char> = chu_y.chars().collect();
    let mut gap = String::new();
    // Folded char index -> original char index.
    let mut ve: Vec<usize> = vec![];
    for (i, c) in goc.iter().enumerate() {
        for d in bo_dau_ky_tu(*c).chars() {
            gap.push(d);
            ve.push(i);
        }
    }
    let p = gap[..gap.find(q)?].chars().count();
    let (dau, cuoi) = (ve[p], ve[p + q.chars().count() - 1]);
    let pad = CUM_CHU_Y.saturating_sub(cuoi - dau + 1) / 2;
    let mut tu = dau.saturating_sub(pad);
    // Do not cut a loose accent off its letter.
    while tu > 0 && ('\u{0300}'..='\u{036F}').contains(&goc[tu]) {
        tu -= 1;
    }
    let cum: String = goc.iter().skip(tu).take(CUM_CHU_Y).collect();
    Some(cum.trim().to_string())
}
