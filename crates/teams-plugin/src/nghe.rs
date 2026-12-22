//! `teams-plugin listen`: the process AHW keeps running while a workflow that uses a block of
//! the plugin runs. It trades JSON lines with AHW on stdin and stdout (AHW spec G7) and does
//! three things: makes a job when an order starts to match an input block's filter (spec DV),
//! resumes a job parked at a wait-for-reply block when its thread gets a message that tags the
//! block's account (spec CP), and resumes jobs parked for "sign in again" once the account has
//! signed in (spec WF3).

use crate::hanh_dong::{don_json, tin_json};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant, SystemTime};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::chat::{chuoi_cua_kenh, doc_tin, moc_ms};
use teams_graph::delta::doc_delta;
use teams_graph::graph_client::{GraphClient, SCOPE_CHAT_DOC, YeuCau};
use teams_graph::loc::BoLoc;
use teams_graph::models::LoiTeams;
use teams_graph::nguon::SoNguon;
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, kho_token, thu_muc_du_lieu};

const KHOI_NGUON: &str = "teams_don_moi";
const KHOI_CHO: &str = "teams_cho_phan_hoi";
/// Seconds between two looks at a source list (spec DV6) and at a parked thread (spec CP4).
const CHU_KY_DON: (u64, u64, u64) = (15, 30, 300);
const CHU_KY_CHO: (u64, u64, u64) = (30, 60, 600);
/// The longest wait between two tries after a network error (spec DV11).
const LUI_TOI_DA: u64 = 300;
/// Seconds between two looks at the token store for accounts that had to sign in again.
const CHU_KY_DANG_NHAP: u64 = 5;

/// How long one "second" of the cycles lasts. A debug build takes `AHW_TEAMS_GIAY_MS` so the
/// tests need not wait real cycles.
fn giay(n: u64) -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("AHW_TEAMS_GIAY_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Duration::from_millis(ms * n);
    }
    Duration::from_secs(n)
}

fn bay_gio_ms() -> i64 {
    let tu = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    tu.map_or(0, |d| d.as_millis() as i64)
}

fn gui(dong: &Value) {
    let mut ra = std::io::stdout().lock();
    let _ = writeln!(ra, "{dong}").and_then(|()| ra.flush());
}

/// Builds a concise Vietnamese bell message for a reply in an order's thread.
fn tom_tat_thong_bao(don_ma: &str, nguoi: &str, noi_dung: &str, co_tag: bool) -> String {
    let nguoi = if nguoi.trim().is_empty() {
        "Ai đó"
    } else {
        nguoi.trim()
    };
    let noi_dung: String = noi_dung
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(120)
        .collect();
    let hanh_dong = if co_tag {
        format!("{nguoi} đã tag trong tin nhắn mới")
    } else {
        format!("tin nhắn mới từ {nguoi}")
    };
    let tien_to = if don_ma.trim().is_empty() {
        hanh_dong
    } else {
        format!("Đơn {don_ma}: {hanh_dong}")
    };
    if noi_dung.is_empty() {
        tien_to
    } else {
        format!("{tien_to}: {noi_dung}")
    }
}

/// An input block as its config says.
struct KhoiNguon {
    id: String,
    nguon: String,
    tai_khoan: String,
    loc: BoLoc,
    chu_ky: u64,
    /// When to look at the list next.
    toi: Instant,
    /// Seconds to wait after the last failed try; 0 when the last try worked.
    lui: u64,
    can_dang_nhap: bool,
}

/// What an input block remembers between runs: `listen/don-<block>.json`.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct TrangThai {
    /// Source and filter the rest was built for; another one starts over (spec DV7).
    dau_van_tay: String,
    delta: Option<String>,
    /// The first full read is done: from now on a new match makes a job.
    co_moc: bool,
    dang_khop: BTreeSet<String>,
    /// Order id to the key of its job that has not ended (spec DV3).
    co_job: BTreeMap<String, String>,
    /// `job` lines AHW has not acknowledged, by key; sent again at the next start (spec DV4).
    cho_ack: BTreeMap<String, Value>,
}

/// A wait-for-reply block as its config says.
struct KhoiCho {
    /// Account labels to watch (up to 2, deduplicated); an empty string means workflow default.
    tai_khoan: Vec<String>,
    chu_ky: u64,
    /// Emit a `notify` line when any new message arrives even without a tag.
    bao_tin_moi: bool,
}

/// A job parked at a wait-for-reply block: `listen/cho.json`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct JobDo {
    khoa: String,
    khoi: String,
    nguon: String,
    kenh: String,
    chuoi: String,
    /// Messages after this time count, in milliseconds since 1970.
    moc: i64,
    /// Id of the order on Lists, handed back so the next block knows which order it is.
    #[serde(default)]
    don: String,
    /// Order title used in notification text.
    #[serde(default)]
    don_ma: String,
    /// Message ids already reported via `notify`, to avoid repeats while parked.
    #[serde(default)]
    da_bao: BTreeSet<String>,
}

struct Nghe {
    thu_muc: PathBuf,
    /// Shared so a request can run while a client borrowed from `self` is in use.
    rt: std::sync::Arc<tokio::runtime::Runtime>,
    nguon: Vec<KhoiNguon>,
    /// Wait block id to its config.
    cho: HashMap<String, KhoiCho>,
    do_: Vec<JobDo>,
    /// `auth:<account id>` keys of parked jobs, with the refresh token seen when they parked.
    dang_nhap: BTreeMap<String, Option<String>>,
    /// Keys AHW named in `wait` lines before `ready`: the parked jobs that still exist.
    con: Option<BTreeSet<String>>,
    /// No request before this time: Microsoft asked us to wait (spec DV11).
    nghi_toi: Instant,
    toi_cho: Instant,
    toi_dang_nhap: Instant,
    khach: HashMap<String, GraphClient>,
}

pub fn chay() -> ExitCode {
    match Nghe::moi().and_then(|mut n| n.vong()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(loi) => {
            eprintln!("{loi}");
            ExitCode::from(1)
        }
    }
}

fn so(cau_hinh: &Value, khoa: &str, (min, mac_dinh, max): (u64, u64, u64)) -> u64 {
    cau_hinh[khoa].as_u64().unwrap_or(mac_dinh).clamp(min, max)
}

fn danh_sach(cau_hinh: &Value, khoa: &str) -> Vec<String> {
    let chu = cau_hinh[khoa].as_str().unwrap_or_default();
    let muc = chu.split(',').map(str::trim).filter(|m| !m.is_empty());
    muc.map(str::to_string).collect()
}

impl Nghe {
    fn moi() -> Result<Self, String> {
        let thu_muc = thu_muc_du_lieu()?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let mut nghe = Self {
            rt: std::sync::Arc::new(rt.map_err(|e| e.to_string())?),
            nguon: Vec::new(),
            cho: HashMap::new(),
            do_: Vec::new(),
            dang_nhap: BTreeMap::new(),
            con: Some(BTreeSet::new()),
            nghi_toi: Instant::now(),
            toi_cho: Instant::now(),
            toi_dang_nhap: Instant::now(),
            khach: HashMap::new(),
            thu_muc,
        };
        nghe.do_ = nghe.doc_tep("cho.json").unwrap_or_default();
        Ok(nghe)
    }

    fn tep(&self, ten: &str) -> PathBuf {
        self.thu_muc.join("listen").join(ten)
    }

    fn doc_tep<T: serde::de::DeserializeOwned>(&self, ten: &str) -> Option<T> {
        serde_json::from_slice(&std::fs::read(self.tep(ten)).ok()?).ok()
    }

    /// Written to a temp file and renamed, so a kill leaves the old file or the new one.
    fn ghi_tep<T: serde::Serialize>(&self, ten: &str, noi_dung: &T) {
        let dich = self.tep(ten);
        let tam = dich.with_extension("tmp");
        let ghi = (|| {
            std::fs::create_dir_all(dich.parent().unwrap_or(Path::new(".")))?;
            std::fs::write(&tam, serde_json::to_vec(noi_dung)?)?;
            std::fs::rename(&tam, &dich)
        })();
        if let Err(e) = ghi {
            eprintln!("không ghi được {}: {e}", dich.display());
        }
    }

    fn trang_thai(&self, khoi: &str) -> TrangThai {
        self.doc_tep(&format!("don-{khoi}.json"))
            .unwrap_or_default()
    }

    fn luu_trang_thai(&self, khoi: &str, tt: &TrangThai) {
        self.ghi_tep(&format!("don-{khoi}.json"), tt);
    }

    /// Reads stdin until it closes; between lines it does the work that is due.
    fn vong(&mut self) -> Result<(), String> {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            for dong in std::io::stdin().lock().lines() {
                let Ok(dong) = dong else { break };
                if tx.send(dong).is_err() {
                    break;
                }
            }
        });
        loop {
            if !self.doc_dong(&rx)? {
                return Ok(());
            }
            let nay = Instant::now();
            if nay < self.nghi_toi || self.con.is_some() {
                continue;
            }
            for i in 0..self.nguon.len() {
                if nay >= self.nguon[i].toi && Instant::now() >= self.nghi_toi {
                    self.hoi_don(i);
                }
            }
            if nay >= self.toi_cho {
                self.hoi_chuoi();
            }
            if nay >= self.toi_dang_nhap {
                self.xem_dang_nhap();
                self.toi_dang_nhap = Instant::now() + giay(CHU_KY_DANG_NHAP);
            }
        }
    }

    /// Handles the lines that have come; `false` once stdin has closed.
    fn doc_dong(&mut self, rx: &Receiver<String>) -> Result<bool, String> {
        let mut cho = giay(1) / 10;
        loop {
            match rx.recv_timeout(cho) {
                Ok(dong) => self.mot_dong(&dong)?,
                Err(RecvTimeoutError::Timeout) => return Ok(true),
                Err(RecvTimeoutError::Disconnected) => return Ok(false),
            }
            cho = Duration::ZERO;
        }
    }

    fn mot_dong(&mut self, dong: &str) -> Result<(), String> {
        let v: Value =
            serde_json::from_str(dong).map_err(|e| format!("dòng từ AHW không phải JSON: {e}"))?;
        if let Some(khoi) = v.get("blocks") {
            return self.nhan_khoi(khoi);
        }
        if let Some(khoa) = v["ack"].as_str() {
            self.voi_job(khoa, |tt, khoa| tt.cho_ack.remove(khoa).is_some());
        } else if let Some(n) = v.get("nack") {
            let khoa = n["key"].as_str().unwrap_or_default();
            eprintln!(
                "AHW từ chối job `{khoa}`: {}",
                n["reason"].as_str().unwrap_or_default()
            );
            self.voi_job(khoa, |tt, khoa| {
                tt.co_job.retain(|_, k| k != khoa);
                tt.cho_ack.remove(khoa).is_some()
            });
        } else if let Some(khoa) = v["done"].as_str() {
            self.voi_job(khoa, |tt, khoa| {
                let truoc = tt.co_job.len();
                tt.co_job.retain(|_, k| k != khoa);
                tt.co_job.len() != truoc
            });
        } else if let Some(w) = v.get("wait") {
            self.nhan_wait(w);
        } else if let Some(khoa) = v["cancel"].as_str() {
            self.dang_nhap.remove(khoa);
            self.do_.retain(|j| j.khoa != khoa);
            self.ghi_tep("cho.json", &self.do_);
        } else if v.get("ready").is_some() {
            self.san_sang();
        }
        Ok(())
    }

    /// Runs `sua` on the state of every input block; a state it changed is saved.
    fn voi_job(&self, khoa: &str, sua: impl Fn(&mut TrangThai, &str) -> bool) {
        for k in &self.nguon {
            let mut tt = self.trang_thai(&k.id);
            if sua(&mut tt, khoa) {
                self.luu_trang_thai(&k.id, &tt);
            }
        }
    }

    /// The `blocks` line: the blocks of the plugin in the workflow, with their config.
    fn nhan_khoi(&mut self, khoi: &Value) -> Result<(), String> {
        let sai = || "dòng `blocks` sai định dạng: cần mảng các {id, kind, config}".to_string();
        let ds = khoi.as_array().ok_or_else(sai)?;
        let so_nguon = SoNguon::doc(&self.thu_muc)?;
        let (mut nguon, mut cho) = (Vec::new(), HashMap::new());
        for k in ds {
            let (Some(id), Some(kind)) = (k["id"].as_str(), k["kind"].as_str()) else {
                return Err(sai());
            };
            let c = &k["config"];
            let nhan = c["tai_khoan"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_string();
            if kind == KHOI_CHO {
                let mut tai_khoan = Vec::new();
                for key in ["tai_khoan", "tai_khoan_2"] {
                    let v = c[key].as_str().unwrap_or_default().trim();
                    if !v.is_empty() && !tai_khoan.iter().any(|x: &String| x == v) {
                        tai_khoan.push(v.to_string());
                    }
                }
                if tai_khoan.is_empty() {
                    tai_khoan.push(String::new());
                }
                let bao_tin_moi = c["bao_tin_moi"].as_bool().unwrap_or(false);
                let chu_ky = so(c, "chu_ky_giay", CHU_KY_CHO);
                eprintln!("khối `{id}`: đọc chuỗi mỗi {chu_ky} giây");
                cho.insert(
                    id.to_string(),
                    KhoiCho {
                        tai_khoan,
                        chu_ky,
                        bao_tin_moi,
                    },
                );
                continue;
            }
            if kind != KHOI_NGUON || c["tu_nhan"] == false {
                continue;
            }
            let loc = BoLoc {
                trang_thai: danh_sach(c, "trang_thai"),
                nguoi_lam: danh_sach(c, "nguoi_lam"),
                nguoi_check: danh_sach(c, "nguoi_check"),
                do_kho: danh_sach(c, "do_kho"),
            };
            let ten = c["nguon"].as_str().unwrap_or_default().trim();
            let n = match (ten, so_nguon.nguon.as_slice()) {
                ("", [mot]) => Ok(mot),
                ("", _) => Err("chưa chọn nguồn".to_string()),
                (ten, _) => so_nguon.tim(ten),
            };
            // A block that cannot work is reported and left out; the others go on (spec DV2).
            let n = n.and_then(|n| {
                if loc.trong() {
                    return Err(
                        "bật tự nhận đơn thì bộ lọc phải có ít nhất một vai cột".to_string()
                    );
                }
                n.kiem_bo_loc(&loc).map(|()| n.ten.clone())
            });
            let ten_nguon = match n {
                Ok(ten) => ten,
                Err(loi) => {
                    eprintln!("khối `{id}`: lỗi cấu hình: {loi}");
                    continue;
                }
            };
            let chu_ky = so(c, "chu_ky_giay", CHU_KY_DON);
            eprintln!("khối `{id}`: hỏi đơn mới mỗi {chu_ky} giây");
            // A block that was already listening keeps its place in the cycle.
            let cu = self.nguon.iter().find(|x| x.id == id);
            nguon.push(KhoiNguon {
                id: id.to_string(),
                nguon: ten_nguon,
                tai_khoan: nhan,
                loc,
                chu_ky,
                toi: cu.map_or_else(Instant::now, |x| x.toi),
                lui: 0,
                can_dang_nhap: false,
            });
        }
        (self.nguon, self.cho) = (nguon, cho);
        Ok(())
    }

    /// `ready`: every parked job AHW still has was named before it, so the rest is dropped
    /// (AHW spec G7 item 43); then the jobs AHW never acknowledged are sent again (spec DV4).
    fn san_sang(&mut self) {
        if let Some(con) = self.con.take() {
            self.do_.retain(|j| con.contains(&j.khoa));
            self.dang_nhap.retain(|k, _| con.contains(k));
            self.ghi_tep("cho.json", &self.do_);
        }
        for k in &self.nguon {
            for dong in self.trang_thai(&k.id).cho_ack.values() {
                gui(dong);
            }
        }
    }

    fn tai_khoan(&self, nhan: &str) -> Result<TaiKhoan, String> {
        let so = SoTaiKhoan::doc(&self.thu_muc)?;
        let nhan = if nhan.is_empty() {
            so.mac_dinh_workflow.as_deref()
        } else {
            Some(nhan)
        };
        let nhan =
            nhan.ok_or("Chưa chọn tài khoản mặc định cho workflow. Chọn trong tab Tài khoản (Cài đặt › Plugin › Teams).")?;
        so.tim(nhan).cloned()
    }

    /// The client of the account with label `nhan`, made once and kept for its tokens.
    fn khach(&mut self, nhan: &str) -> Result<&GraphClient, LoiTeams> {
        if !self.khach.contains_key(nhan) {
            let gc = GraphClient::new(
                CauHinh::tu_moi_truong()?,
                kho_token(),
                self.tai_khoan(nhan)?,
            )?;
            self.khach.insert(nhan.to_string(), gc);
        }
        Ok(&self.khach[nhan])
    }

    /// What every failed request does to the cycle; `true` when the caller should say so.
    fn sau_loi(&mut self, loi: &LoiTeams) {
        if let LoiTeams::QuaTai(n) = loi {
            // Nothing is asked before Microsoft's own delay has passed (spec DV11).
            self.nghi_toi = Instant::now() + giay(*n);
        }
    }

    /// One look at the list of input block `i` (spec DV, plan 7a).
    // shortcut: every input block asks delta by itself; share one call between the blocks of
    // one source and account when a workflow has many.
    fn hoi_don(&mut self, i: usize) {
        let (id, nhan) = (self.nguon[i].id.clone(), self.nguon[i].tai_khoan.clone());
        let kq = self.mot_luot(i);
        let k = &mut self.nguon[i];
        match kq {
            Ok(()) => {
                if k.can_dang_nhap {
                    eprintln!("khối `{id}`: tài khoản đã đăng nhập lại, nghe tiếp");
                }
                (k.lui, k.can_dang_nhap) = (0, false);
                k.toi = Instant::now() + giay(k.chu_ky);
            }
            Err(loi @ LoiTeams::CanDangNhapLai(_)) => {
                if !k.can_dang_nhap {
                    eprintln!("khối `{id}` tạm dừng: {}", loi.msg());
                }
                k.can_dang_nhap = true;
                k.toi = Instant::now() + giay(CHU_KY_DANG_NHAP);
                // The next try reads the token store again.
                self.khach.remove(&nhan);
            }
            Err(loi) => {
                // The gaps between tries grow, up to five minutes (spec DV11).
                k.lui = if k.lui == 0 {
                    5
                } else {
                    (k.lui * 2).min(LUI_TOI_DA)
                };
                k.toi = Instant::now() + giay(k.lui);
                eprintln!("khối `{id}`: {}; thử lại sau {} giây", loi.msg(), k.lui);
                self.sau_loi(&loi);
            }
        }
    }

    fn mot_luot(&mut self, i: usize) -> Result<(), LoiTeams> {
        let (id, ten, nhan, loc) = {
            let k = &self.nguon[i];
            (
                k.id.clone(),
                k.nguon.clone(),
                k.tai_khoan.clone(),
                k.loc.clone(),
            )
        };
        let so_nguon = SoNguon::doc(&self.thu_muc)?;
        let n = so_nguon.tim(&ten)?.clone();
        let mut tt = self.trang_thai(&id);
        let dau_van_tay = format!("{ten}|{}", serde_json::to_string(&loc).unwrap_or_default());
        if tt.dau_van_tay != dau_van_tay {
            // Another source or filter: what matches now is the new starting point (spec DV7).
            tt = TrangThai {
                dau_van_tay,
                co_job: tt.co_job,
                cho_ack: tt.cho_ack,
                ..TrangThai::default()
            };
        }
        let rt = std::sync::Arc::clone(&self.rt);
        let gc = self.khach(&nhan)?;
        let ca_danh_sach = tt.delta.is_none();
        let (trang, delta) = match rt.block_on(gc.hoi_delta(&n, tt.delta.as_deref())) {
            // The link is too old: the next round reads the whole list and compares (spec DV11).
            Err(LoiTeams::DeltaHetHan) => {
                tt.delta = None;
                self.luu_trang_thai(&id, &tt);
                self.nguon[i].toi = Instant::now();
                return Ok(());
            }
            khac => khac?,
        };
        let (doi, xoa) = doc_delta(&trang);
        let don = if doi.is_empty() {
            Vec::new()
        } else {
            rt.block_on(gc.doc_dong(&n, trang))?.don
        };
        let khop: BTreeSet<String> = (don.iter().filter(|d| loc.khop(d)))
            .map(|d| d.id.clone())
            .collect();
        let mut moi: Vec<String> = Vec::new();
        if ca_danh_sach {
            if tt.co_moc {
                moi = khop.difference(&tt.dang_khop).cloned().collect();
            }
            tt.dang_khop = khop;
            tt.co_moc = true;
        } else {
            for d in &don {
                if !khop.contains(&d.id) {
                    tt.dang_khop.remove(&d.id);
                } else if tt.dang_khop.insert(d.id.clone()) {
                    moi.push(d.id.clone());
                }
            }
            for x in &xoa {
                tt.dang_khop.remove(x);
            }
        }
        // An order whose job has not ended makes no second job (spec DV3).
        moi.retain(|m| !tt.co_job.contains_key(m));
        let mut dong = Vec::new();
        for m in &moi {
            let Some(d) = don.iter().find(|d| d.id == *m) else {
                continue;
            };
            let mut v = don_json(&n, d, true);
            let tep = if d.co_tep {
                rt.block_on(gc.tep_cua_don(&n, &d.id))?
            } else {
                Vec::new()
            };
            v["tep"] = json!(tep.iter().map(|t| t.ten.as_str()).collect::<Vec<_>>());
            let khoa = format!("{id}:{}", d.id);
            let job = json!({ "job": { "block": id, "key": khoa, "outputs": { "don": v } } });
            tt.co_job.insert(d.id.clone(), khoa.clone());
            tt.cho_ack.insert(khoa, job.clone());
            dong.push(job);
        }
        tt.delta = delta;
        // Saved before the lines go out: a kill in between sends them again, never loses them.
        self.luu_trang_thai(&id, &tt);
        dong.iter().for_each(gui);
        Ok(())
    }

    /// A `wait` line: a job parked at a wait-for-reply block, or one parked for a sign-in.
    fn nhan_wait(&mut self, w: &Value) {
        let Some(khoa) = w["key"].as_str() else {
            return;
        };
        if let Some(con) = &mut self.con {
            con.insert(khoa.to_string());
        }
        if let Some(id) = khoa.strip_prefix("auth:") {
            let dang_co = kho_token().doc(id).ok().flatten();
            self.dang_nhap.entry(khoa.to_string()).or_insert(dang_co);
            return;
        }
        let khoi = w["block"].as_str().unwrap_or_default().to_string();
        // Parked before this run: its mark stays as it was (spec CP6).
        if !self.cho.contains_key(&khoi) || self.do_.iter().any(|j| j.khoa == khoa) {
            return;
        }
        match self.do_job(khoa, &khoi, &w["inputs"]["in"]) {
            Ok(job) => {
                self.do_.push(job);
                self.ghi_tep("cho.json", &self.do_);
            }
            // The job fails at the block instead of waiting for nothing (spec CP7).
            Err(loi) => gui(&json!({ "resume": { "key": khoa, "error": loi.msg() } })),
        }
    }

    fn do_job(&mut self, khoa: &str, khoi: &str, vao: &Value) -> Result<JobDo, LoiTeams> {
        let so_nguon = SoNguon::doc(&self.thu_muc)?;
        let n = match (vao["nguon"].as_str(), so_nguon.nguon.as_slice()) {
            (Some(ten), _) => so_nguon.tim(ten)?.clone(),
            (None, [mot]) => mot.clone(),
            _ => return Err("Cổng `in` của khối chờ phản hồi thiếu `nguon`".into()),
        };
        let don = match &vao["id"] {
            Value::String(s) => s.clone(),
            Value::Number(x) => x.to_string(),
            _ => return Err("Cổng `in` của khối chờ phản hồi thiếu `id` của đơn".into()),
        };
        let moc = match &vao["moc"] {
            Value::String(s) => moc_ms(s).unwrap_or_else(bay_gio_ms),
            Value::Number(x) => x.as_i64().unwrap_or_else(bay_gio_ms),
            _ => bay_gio_ms(),
        };
        let nhan = self.cho[khoi].tai_khoan[0].clone();
        let rt = std::sync::Arc::clone(&self.rt);
        let gc = self.khach(&nhan)?;
        let d = rt.block_on(gc.tai_mot_don(&n, &don))?.1;
        let h = chuoi_cua_kenh(&d.hoi_thoai_meta, &n.kenh_id);
        let h =
            h.ok_or_else(|| LoiTeams::from(format!("Đơn `{}` chưa có chuỗi tin nhắn", d.title)))?;
        Ok(JobDo {
            khoa: khoa.to_string(),
            khoi: khoi.to_string(),
            nguon: n.ten,
            kenh: h.channel_id,
            chuoi: h.conv_id,
            moc,
            don: don.clone(),
            don_ma: d.title,
            da_bao: BTreeSet::new(),
        })
    }

    /// Reads the thread of every parked job, one after the other (spec CP4, plan 7b).
    fn hoi_chuoi(&mut self) {
        let chu_ky = self
            .cho
            .values()
            .map(|c| c.chu_ky)
            .min()
            .unwrap_or(CHU_KY_CHO.1);
        self.toi_cho = Instant::now() + giay(chu_ky);
        for job in self.do_.clone() {
            if Instant::now() < self.nghi_toi {
                return;
            }
            match self.mot_chuoi(&job) {
                Ok((Some(ra), _)) => {
                    self.do_.retain(|j| j.khoa != job.khoa);
                    self.ghi_tep("cho.json", &self.do_);
                    gui(&json!({ "resume": { "key": job.khoa, "outputs": { "out": ra } } }));
                }
                Ok((None, da_bao_moi)) => {
                    if !da_bao_moi.is_empty()
                        && let Some(cu) = self.do_.iter_mut().find(|j| j.khoa == job.khoa)
                    {
                        cu.da_bao.extend(da_bao_moi);
                        self.ghi_tep("cho.json", &self.do_);
                    }
                }
                Err(loi) => {
                    eprintln!("chuỗi của job `{}`: {}", job.khoa, loi.msg());
                    self.sau_loi(&loi);
                }
            }
            // One request a second for each channel is Microsoft's limit.
            std::thread::sleep(giay(1));
        }
    }

    /// The messages after the job's mark, if one of them tags any of the block's watched accounts
    /// and was not sent by them (spec CP1 to CP3). Also emits `notify` lines for tagged messages
    /// and (when `bao_tin_moi` is enabled) untagged new messages not yet reported.
    fn mot_chuoi(&mut self, job: &JobDo) -> Result<(Option<Value>, BTreeSet<String>), LoiTeams> {
        let Some(kc) = self.cho.get(&job.khoi) else {
            return Ok((None, BTreeSet::new()));
        };
        let ds_nhan = kc.tai_khoan.clone();
        let bao_tin_moi = kc.bao_tin_moi;
        let doc_nhan = ds_nhan[0].clone();
        let mut toi_ids = BTreeSet::new();
        for nhan in &ds_nhan {
            if let Ok(tk) = self.tai_khoan(nhan) {
                toi_ids.insert(tk.id);
            }
        }
        let n = SoNguon::doc(&self.thu_muc)?.tim(&job.nguon)?.clone();
        let rt = std::sync::Arc::clone(&self.rt);
        let gc = self.khach(&doc_nhan)?;
        toi_ids.insert(gc.tai_khoan().id.clone());
        let nhom = rt.block_on(gc.nhom_cua_kenh(&n, &job.kenh))?;
        let url = format!(
            "/teams/{}/channels/{}/messages/{}/replies?$top=50",
            nhom,
            urlencoding::encode(&job.kenh),
            urlencoding::encode(&job.chuoi)
        );
        let trang = rt.block_on(gc.get_trang(YeuCau::get(&url).scope(SCOPE_CHAT_DOC), 20))?;
        let (mut sau, mut moc, mut goi) = (BTreeSet::new(), job.moc, false);
        let mut moc_chu = String::new();
        let mut can_bao: Vec<(String, bool)> = Vec::new();
        for t in &trang {
            let v: Value = serde_json::from_str(t).unwrap_or_default();
            for m in v["value"].as_array().into_iter().flatten() {
                let luc = m["createdDateTime"].as_str().unwrap_or_default();
                let Some(ms) = moc_ms(luc).filter(|ms| *ms > job.moc) else {
                    continue;
                };
                let id = m["id"].as_str().unwrap_or_default().to_string();
                sau.insert(id.clone());
                if ms > moc {
                    (moc, moc_chu) = (ms, luc.to_string());
                }
                let tu = m["from"]["user"]["id"].as_str().unwrap_or_default();
                if toi_ids.contains(tu) {
                    continue;
                }
                let tag = m["mentions"].as_array().into_iter().flatten();
                let tag_trung = tag.clone().any(|g| {
                    g["mentioned"]["user"]["id"]
                        .as_str()
                        .is_some_and(|u| toi_ids.contains(u))
                });
                if tag_trung {
                    goi = true;
                    can_bao.push((id, true));
                } else if bao_tin_moi {
                    can_bao.push((id, false));
                }
            }
        }
        let mut tin_all: Vec<_> = trang
            .iter()
            .flat_map(|t| doc_tin(t))
            .filter(|t| sau.contains(&t.id))
            .collect();
        tin_all.sort_by_key(|t| t.luc);
        let mut da_bao_moi = BTreeSet::new();
        for (id, co_tag) in can_bao {
            if job.da_bao.contains(&id) || !da_bao_moi.insert(id.clone()) {
                continue;
            }
            let message = match tin_all.iter().find(|t| t.id == id) {
                Some(t) => tom_tat_thong_bao(&job.don_ma, &t.nguoi, &t.chu, co_tag),
                None => tom_tat_thong_bao(&job.don_ma, "", "", co_tag),
            };
            gui(&json!({
                "notify": {
                    "block": job.khoi,
                    "key": job.khoa,
                    "message": message,
                }
            }));
        }
        if !goi {
            return Ok((None, da_bao_moi));
        }
        let tin: Vec<Value> = tin_all.iter().map(tin_json).collect();
        Ok((
            Some(json!({ "tin": tin, "moc": moc_chu, "id": job.don, "nguon": job.nguon })),
            da_bao_moi,
        ))
    }

    /// Resumes the jobs parked for an account whose refresh token has changed: it signed in
    /// again (spec WF3, plan 7c).
    fn xem_dang_nhap(&mut self) {
        let kho = kho_token();
        let xong: Vec<String> = (self.dang_nhap.iter())
            .filter(|(khoa, luc_do)| {
                let id = khoa.strip_prefix("auth:").unwrap_or_default();
                let nay = kho.doc(id).ok().flatten();
                nay.is_some() && nay != **luc_do
            })
            .map(|(khoa, _)| khoa.clone())
            .collect();
        for khoa in xong {
            self.dang_nhap.remove(&khoa);
            // The clients made before hold the old token's failure.
            self.khach.clear();
            gui(&json!({ "resume": { "key": khoa, "outputs": Map::new() } }));
        }
    }
}
