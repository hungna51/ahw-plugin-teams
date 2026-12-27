//! One run of an Auto rule on new channel messages (`khi.loai = "tin_moi"`): reads the source
//! channel since the last run and forwards each message with its files and the tags of the order's
//! people (spec `chuyen-tin-tep-va-tag`). Each message is recorded as soon as it is out.

use crate::tab_auto::{KetQuaChay, tim_id_don_trong_kho, tim_url_don};
use crate::tab_xem::mo_client;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use teams_graph::auto_rule::{HanhDong, MucAuto, SoAuto, dien_bien, khop_tin};
use teams_graph::bieu_thuc::bay_gio_may;
use teams_graph::chat::{chuoi_cua_kenh, doc_tin, moc_ms};
use teams_graph::che_do_xem::o_chu;
use teams_graph::chuyen_tiep::{
    DAU_CHUOI_MOI, TinChuyen, da_chuyen, dau_chuyen, html_chuyen, loai_anh, thu_muc_tep,
};
use teams_graph::ghi::ThanhVien;
use teams_graph::graph_client::{GraphClient, SCOPE_CHAT_DOC, YeuCau};
use teams_graph::models::{AnhChuyen, DonTeams, HoiThoai, LoiTeams, NguoiTag, TinNhan};
use teams_graph::nguon::Nguon;
use teams_graph::parse_graph::bo_dau;
use teams_graph::song_song::chay_song_song;
use teams_graph::tai_khoan::SoTaiKhoan;

type Kq<T> = Result<T, LoiTeams>;

/// Pages of 50 threads read back at most.
// shortcut: 1000 threads after a long stop; raise it when a channel gets more than that in one stop.
const TOI_DA_TRANG: usize = 20;
/// The next run starts this much before the last one: a message may reach Graph late.
const LUI_MS: i64 = 120_000;
/// From this try on, what cannot be copied is named instead of holding the message back.
const LAN_CHAP_NHAN_THIEU: u32 = 3;
/// A rule that never ran forwards only the newest messages.
const TOI_DA_LAN_DAU: usize = 5;

struct Tin {
    t: TinNhan,
    ms: i64,
    link: String,
    /// The source thread and the order code it is about ("" when unknown).
    goc: String,
    ma: String,
}

/// A destination channel: the source record pointed at it, so the shared Graph calls go there.
struct Dich {
    n: Nguon,
    /// Order code → thread, of the newest threads.
    chuoi: HashMap<String, String>,
    thanh_vien: Option<Vec<ThanhVien>>,
}

/// What a source thread maps to in one destination channel.
struct Dinh {
    h: Option<HoiThoai>,
    tag: Vec<NguoiTag>,
    web_url: String,
    da_co: HashSet<String>,
}

struct Luot<'a> {
    gc: &'a GraphClient,
    nguon: &'a Nguon,
    kenh_nguon: &'a str,
    thu_muc: &'a Path,
    so_tk: &'a SoTaiKhoan,
    tin: Vec<Tin>,
    dich: BTreeMap<String, Dich>,
    dinh: HashMap<(String, String), Dinh>,
    so_tep: usize,
    ghi_chu: Vec<String>,
}

pub(crate) fn chay(
    muc: &MucAuto,
    kenh_nguon: &str,
    nguon: &Nguon,
    thu_muc: &Path,
    dry_run: bool,
) -> Kq<KetQuaChay> {
    let so_tk = SoTaiKhoan::doc(thu_muc)?;
    // Strictly use the AI account (never the main/workflow account).
    let nhan = so_tk
        .mac_dinh_ai
        .as_deref()
        .ok_or("Chưa đặt tài khoản AI mặc định trong tab Tài khoản Teams")?;
    let (gc, rt) = mo_client(so_tk.tim(nhan)?)?;
    rt.block_on(chay_luot(
        muc, kenh_nguon, nguon, thu_muc, dry_run, &gc, &so_tk,
    ))
}

async fn chay_luot(
    muc: &MucAuto,
    kenh_nguon: &str,
    nguon: &Nguon,
    thu_muc: &Path,
    dry_run: bool,
    gc: &GraphClient,
    so_tk: &SoTaiKhoan,
) -> Kq<KetQuaChay> {
    let qt = &muc.quy_tac;
    let bat_dau = chrono::Utc::now().timestamp_millis();
    let moc = muc.moc.or_else(|| moc_cu(muc));
    let kenh = nap_tat_ca_kenh(gc).await?;
    let (tid, cid) = kenh.tim(kenh_nguon)?;
    let mut dich = BTreeMap::new();
    for hd in &qt.lam {
        if let HanhDong::ChuyenTiepTin { kenh_dich } | HanhDong::GuiTin { kenh_dich, .. } = hd
            && !dich.contains_key(kenh_dich)
        {
            let (nhom_id, kenh_id) = kenh.tim(kenh_dich)?;
            let n = Nguon {
                nhom_id,
                kenh_id,
                ..nguon.clone()
            };
            let chuoi = match hd {
                HanhDong::ChuyenTiepTin { .. } => chuoi_gan_day(gc, &n).await?,
                _ => HashMap::new(),
            };
            dich.insert(
                kenh_dich.clone(),
                Dich {
                    n,
                    chuoi,
                    thanh_vien: None,
                },
            );
        }
    }
    let mut l = Luot {
        gc,
        nguon,
        kenh_nguon,
        thu_muc,
        so_tk,
        tin: doc_kenh_nguon(gc, &tid, &cid, kenh_nguon, moc).await?,
        dich,
        dinh: HashMap::new(),
        so_tep: 0,
        ghi_chu: Vec::new(),
    };

    let hom_nay = bay_gio_may().date();
    let can: Vec<usize> = (0..l.tin.len())
        .filter(|&i| {
            let x = &l.tin[i];
            moc.is_none_or(|m| x.ms > m)
                && !muc.da_xu_ly.contains(&format!("tin:{}", x.t.id))
                && khop_tin(&qt.dieu_kien, x.t.chu.trim(), hom_nay)
        })
        .collect();
    let bo = if moc.is_none() && !dry_run {
        can.len().saturating_sub(TOI_DA_LAN_DAU)
    } else {
        0
    };

    let luu = |f: &mut dyn FnMut(&mut MucAuto)| {
        SoAuto::cap_nhat(thu_muc, &nguon.list_id, &qt.ten, |m| f(m))
    };
    let mut kq = KetQuaChay::default();
    let mut so_tin = 0usize;
    let mut loi: Vec<String> = Vec::new();
    let mut moc_loi = i64::MAX;
    for (thu_tu, i) in can.into_iter().enumerate() {
        let id = l.tin[i].t.id.clone();
        let khoa = format!("tin:{id}");
        if thu_tu < bo {
            luu(&mut |m| {
                m.da_xu_ly.insert(khoa.clone());
            })?;
            continue;
        }
        let chap_nhan_thieu = muc.lan_thu.get(&id).copied().unwrap_or(0) + 1 >= LAN_CHAP_NHAN_THIEU;
        let mut mo_ta = Vec::new();
        let mut hong = None;
        for (stt, hd) in qt.lam.iter().enumerate() {
            // With several actions, the ones done before a failure are not done again.
            let khoa_hd = format!("{khoa}#{stt}");
            if muc.da_xu_ly.contains(&khoa_hd) {
                continue;
            }
            let viec = match hd {
                HanhDong::ChuyenTiepTin { kenh_dich } => {
                    if dry_run {
                        l.xem_truoc(i, kenh_dich).await.map(|s| mo_ta.extend(s))
                    } else {
                        l.chuyen(i, kenh_dich, chap_nhan_thieu)
                            .await
                            .map(|co| so_tin += usize::from(co))
                    }
                }
                HanhDong::GuiTin {
                    kenh_dich,
                    noi_dung,
                } => {
                    mo_ta.push(format!("gửi tin tới {kenh_dich}"));
                    if dry_run {
                        Ok(())
                    } else {
                        let chu = dien_bien(noi_dung, &id, &nguon.ten, &qt.ten);
                        let body = teams_graph::chat::body_tra_loi(&chu, &[]);
                        gc.dang_tin_dau(&l.dich[kenh_dich].n, &body)
                            .await
                            .map(|_| so_tin += 1)
                    }
                }
                HanhDong::ThongBao { noi_dung } => {
                    let chu = dien_bien(noi_dung, &id, &nguon.ten, &qt.ten);
                    mo_ta.push(format!("thông báo: {chu}"));
                    if !dry_run {
                        kq.tb_app.push(chu);
                    }
                    Ok(())
                }
                HanhDong::ChayWorkflow { workflow } => {
                    mo_ta.push(format!("gọi workflow `{workflow}`"));
                    if !dry_run {
                        kq.wf_goi.push(json!({
                            "workflow": workflow,
                            "ma_don": id,
                            "nguon": nguon.ten,
                            "ten_quy_tac": qt.ten,
                        }));
                    }
                    Ok(())
                }
                HanhDong::CapNhatCot { .. } => Ok(()),
            };
            if let Err(e) = viec {
                hong = Some(e);
                break;
            }
            if !dry_run && qt.lam.len() > 1 {
                luu(&mut |m| {
                    m.da_xu_ly.insert(khoa_hd.clone());
                })?;
            }
        }
        if dry_run {
            if let Some(e) = hong {
                return Err(e);
            }
            if !mo_ta.is_empty() {
                let x = &l.tin[i];
                kq.du_kien.push(json!({
                    "id": id,
                    "nguoi_gui": x.t.nguoi,
                    "chu_de": x.ma,
                    "noi_dung": x.t.chu,
                    "hanh_dong": mo_ta,
                }));
            }
            continue;
        }
        let Some(e) = hong else {
            luu(&mut |m| {
                m.da_xu_ly.insert(khoa.clone());
                m.lan_thu.remove(&id);
            })?;
            continue;
        };
        luu(&mut |m| *m.lan_thu.entry(id.clone()).or_default() += 1)?;
        moc_loi = moc_loi.min(l.tin[i].ms);
        loi.push(e.msg());
        // Asking on while Graph throttles only makes the wait longer; the rest is newer than this one.
        if matches!(e, LoiTeams::QuaTai(_)) {
            break;
        }
    }
    if dry_run {
        kq.tom_tat = format!("dự kiến {} tin", kq.du_kien.len());
        return Ok(kq);
    }
    let moc_moi = (bat_dau - LUI_MS).min(moc_loi.saturating_sub(1));
    luu(&mut |m| m.moc = Some(moc_moi))?;

    kq.tom_tat = format!("{so_tin} tin");
    if l.so_tep > 0 {
        kq.tom_tat += &format!(", {} tệp", l.so_tep);
    }
    if let Some(dau) = loi.first() {
        kq.tom_tat += &format!("; {} tin lỗi, sẽ thử lại: {dau}", loi.len());
    }
    for g in &l.ghi_chu {
        kq.tom_tat += &format!("; {g}");
    }
    Ok(kq)
}

/// A rule saved before `moc` existed: its newest handled message (a Teams id is its time in ms).
fn moc_cu(muc: &MucAuto) -> Option<i64> {
    muc.da_xu_ly
        .iter()
        .filter_map(|k| k.strip_prefix("tin:")?.parse().ok())
        .max()
}

impl Luot<'_> {
    /// Forwards one message; `false` when the destination already has it.
    async fn chuyen(&mut self, i: usize, kenh_dich: &str, chap_nhan_thieu: bool) -> Kq<bool> {
        let khoa = self.nap_dinh(i, kenh_dich, chap_nhan_thieu).await?;
        let gc = self.gc;
        let x = &self.tin[i];
        let dinh = &self.dinh[&khoa];
        if dinh.da_co.contains(&x.t.id) {
            return Ok(false);
        }
        let nd = &self.dich[kenh_dich].n;

        let mut thieu = Vec::new();
        let (mut anh, mut so_anh) = (Vec::new(), Vec::new());
        for (k, url) in x.t.anh.iter().enumerate() {
            let so = (k + 1).to_string();
            match gc.tai_bytes_url(self.nguon, url).await {
                Ok(byte) => {
                    anh.push(AnhChuyen {
                        tam_id: so.clone(),
                        loai_noi_dung: loai_anh(&byte).into(),
                        byte,
                    });
                    so_anh.push((url.clone(), Some(so)));
                }
                Err(_) if chap_nhan_thieu => {
                    thieu.push(format!("ảnh {so}"));
                    so_anh.push((url.clone(), None));
                }
                Err(e) => return Err(e),
            }
        }
        let thu_muc = thu_muc_tep(self.kenh_nguon, &x.ma);
        let mut tep = Vec::new();
        for f in &x.t.tep {
            let chep = async {
                let b = gc.tai_tep_chat(self.nguon, &f.duong_dan).await?;
                gc.chep_tep_sang_kenh(nd, &nd.kenh_id, &thu_muc, &f.ten, &b)
                    .await
            };
            match chep.await {
                Ok(t) => tep.push(t),
                Err(_) if chap_nhan_thieu => thieu.push(f.ten.clone()),
                Err(e) => return Err(LoiTeams::ThongThuong(format!("{}: {}", f.ten, e.msg()))),
            }
        }

        let dau = dau_chuyen(self.kenh_nguon, &x.t);
        let html = html_chuyen(&x.t.html, &so_anh);
        let du = TinChuyen {
            dau: &dau,
            html: &html,
            anh: &anh,
            tep: &tep,
            tag: &dinh.tag,
            thieu: &thieu,
            link: &x.link,
        };
        let mut so_tep = 0;
        let moi = match self.dang(nd, dinh, x, &du).await {
            // Refused for what it carries: the words still go, naming what stayed behind.
            Err(e) if chap_nhan_thieu && bi_tu_choi(&e) && !(anh.is_empty() && tep.is_empty()) => {
                let tat_ca: Vec<String> = (1..=x.t.anh.len())
                    .map(|k| format!("ảnh {k}"))
                    .chain(x.t.tep.iter().map(|f| f.ten.clone()))
                    .collect();
                let so_anh: Vec<_> = x.t.anh.iter().map(|u| (u.clone(), None)).collect();
                let html = html_chuyen(&x.t.html, &so_anh);
                let chi_chu = TinChuyen {
                    html: &html,
                    anh: &[],
                    tep: &[],
                    thieu: &tat_ca,
                    ..du
                };
                self.dang(nd, dinh, x, &chi_chu).await?
            }
            khac => {
                so_tep = anh.len() + tep.len();
                khac?
            }
        };
        if let Some(id) = moi {
            let (ma, kenh_id) = (x.ma.clone(), nd.kenh_id.clone());
            if !ma.is_empty() {
                let ds = &mut self.dich.get_mut(kenh_dich).unwrap().chuoi;
                ds.entry(ma).or_insert_with(|| id.clone());
            }
            self.dinh.get_mut(&khoa).unwrap().h = Some(chuoi(kenh_id, id));
        }
        self.so_tep += so_tep;
        Ok(true)
    }

    /// Posts a reply, or the first message of a new thread, whose id it returns.
    async fn dang(
        &self,
        nd: &Nguon,
        dinh: &Dinh,
        x: &Tin,
        t: &TinChuyen<'_>,
    ) -> Kq<Option<String>> {
        if let Some(h) = &dinh.h {
            self.gc.dang_tra_loi(nd, h, &t.tra_loi()).await?;
            return Ok(None);
        }
        let id_the = uuid::Uuid::new_v4().to_string();
        let (co_the, co_link) = t.mo_chuoi(self.kenh_nguon, &x.ma, &dinh.web_url, &id_the);
        // Only when Teams refused the card: after a 5xx it may be out already.
        match self.gc.dang_tin_dau(nd, &co_the).await {
            Err(e) if bi_tu_choi(&e) && co_link != co_the => {
                self.gc.dang_tin_dau(nd, &co_link).await.map(Some)
            }
            khac => khac.map(Some),
        }
    }

    async fn xem_truoc(&mut self, i: usize, kenh_dich: &str) -> Kq<Option<String>> {
        let khoa = self.nap_dinh(i, kenh_dich, true).await?;
        let (x, dinh) = (&self.tin[i], &self.dinh[&khoa]);
        if dinh.da_co.contains(&x.t.id) {
            return Ok(None);
        }
        let mut s = if dinh.h.is_some() {
            format!("trả lời vào chuỗi `{}` ở {kenh_dich}", x.ma)
        } else {
            format!("đăng mới ở {kenh_dich}")
        };
        if !dinh.tag.is_empty() {
            let ten: Vec<&str> = dinh.tag.iter().map(|t| t.ten.as_str()).collect();
            s += &format!(", tag {}", ten.join(", "));
        }
        let so = x.t.tep.len() + x.t.anh.len();
        if so > 0 {
            s += &format!(", kèm {so} tệp");
        }
        Ok(Some(s))
    }

    /// Finds, once per source thread, the order, whom to tag, the destination thread and what it
    /// already holds. `chap_nhan_thieu`: an order or members that cannot be read mean no tags;
    /// a destination thread that cannot be read is always an error, or messages would double.
    async fn nap_dinh(
        &mut self,
        i: usize,
        kenh_dich: &str,
        chap_nhan_thieu: bool,
    ) -> Kq<(String, String)> {
        let (goc, ma) = (self.tin[i].goc.clone(), self.tin[i].ma.clone());
        let khoa = (goc.clone(), kenh_dich.to_owned());
        if self.dinh.contains_key(&khoa) {
            return Ok(khoa);
        }
        let mut web_url = String::new();
        let mut don = None;
        if !ma.is_empty() {
            match self.tim_don(&ma).await {
                Ok(Some((id, d))) => {
                    web_url = tim_url_don(self.nguon, &id);
                    don = Some(d);
                }
                Ok(None) => self.ghi_chu_moi(format!("không thấy đơn `{ma}` nên không tag")),
                Err(e) if chap_nhan_thieu => {
                    self.ghi_chu_moi(format!(
                        "không đọc được đơn `{ma}` nên không tag: {}",
                        e.msg()
                    ));
                }
                Err(e) => return Err(e),
            }
        }
        let mut tag = Vec::new();
        if let Some(d) = &don {
            match self.nguoi_can_tag(d, kenh_dich).await {
                Ok(t) => tag = t,
                Err(e) if chap_nhan_thieu => {
                    self.ghi_chu_moi(format!(
                        "không đọc được người trong kênh nên không tag: {}",
                        e.msg()
                    ));
                }
                Err(e) => return Err(e),
            }
        }

        let dich = &self.dich[kenh_dich];
        let nd = &dich.n;
        let ung_vien = don
            .as_ref()
            .and_then(|d| chuoi_cua_kenh(&d.hoi_thoai_meta, &nd.kenh_id))
            .into_iter()
            .chain(
                dich.chuoi
                    .get(&ma)
                    .map(|id| chuoi(nd.kenh_id.clone(), id.clone())),
            );
        let mut h = None;
        let mut da_co = HashSet::new();
        for u in ung_vien {
            match self.gc.tai_chuoi_cua(nd, &u).await {
                Ok(co) => {
                    let cua_goc: Vec<&TinNhan> = self
                        .tin
                        .iter()
                        .filter(|x| x.goc == goc)
                        .map(|x| &x.t)
                        .collect();
                    da_co = da_chuyen(&co, self.kenh_nguon, &cua_goc);
                    h = Some(u);
                    break;
                }
                // The order still names a thread that was deleted.
                Err(e) if e.msg().starts_with("Graph 404") => {}
                Err(e) => return Err(e),
            }
        }
        self.dinh.insert(
            khoa.clone(),
            Dinh {
                h,
                tag,
                web_url,
                da_co,
            },
        );
        Ok(khoa)
    }

    fn ghi_chu_moi(&mut self, s: String) {
        if !self.ghi_chu.contains(&s) {
            self.ghi_chu.push(s);
        }
    }

    /// The order with code `ma`: from the list, else from the store on this machine.
    async fn tim_don(&self, ma: &str) -> Kq<Option<(String, DonTeams)>> {
        let xml = format!(
            "<View><Query><Where><Eq><FieldRef Name='Title'/><Value Type='Text'>{}</Value></Eq></Where></Query><ViewFields><FieldRef Name='ID'/><FieldRef Name='Title'/></ViewFields><RowLimit>1</RowLimit></View>",
            crate::tab_auto::thoat_xml(ma)
        );
        let trang = self.gc.doc_trang_xem(self.nguon, &xml, "").await?;
        let id = trang
            .dong
            .first()
            .map(|r| o_chu(&r["ID"]))
            .filter(|s| !s.is_empty())
            .or_else(|| tim_id_don_trong_kho(self.nguon, self.so_tk, self.thu_muc, ma));
        let Some(id) = id else { return Ok(None) };
        let d = self.gc.tai_mot_don(self.nguon, &id).await?.1;
        Ok(Some((id, d)))
    }

    /// The people of the assignee and checker columns, as members of the destination channel.
    async fn nguoi_can_tag(&mut self, d: &DonTeams, kenh_dich: &str) -> Kq<Vec<NguoiTag>> {
        let mut ten: Vec<&str> = Vec::new();
        for t in d.trien_khai.split(", ").chain(d.check.split(", ")) {
            let t = t.trim();
            if !t.is_empty() && !ten.contains(&t) {
                ten.push(t);
            }
        }
        if ten.is_empty() {
            return Ok(Vec::new());
        }
        let gc = self.gc;
        let dich = self.dich.get_mut(kenh_dich).unwrap();
        if dich.thanh_vien.is_none() {
            dich.thanh_vien = Some(gc.thanh_vien_kenh(&dich.n).await?);
        }
        let co = dich.thanh_vien.as_deref().unwrap_or_default();
        let mut tag: Vec<NguoiTag> = Vec::new();
        let mut vang = Vec::new();
        for t in ten {
            match co.iter().find(|m| bo_dau(&m.ten) == bo_dau(t)) {
                Some(m) if tag.iter().any(|x| x.id == m.id) => {}
                Some(m) => tag.push(NguoiTag {
                    id: m.id.clone(),
                    ten: m.ten.clone(),
                }),
                None => vang.push(format!("không tag được {t}: không có trong {kenh_dich}")),
            }
        }
        for v in vang {
            self.ghi_chu_moi(v);
        }
        Ok(tag)
    }
}

fn chuoi(channel_id: String, conv_id: String) -> HoiThoai {
    HoiThoai {
        conv_id,
        channel_id,
        team_internal_id: String::new(),
    }
}

fn bi_tu_choi(e: &LoiTeams) -> bool {
    ["Graph 400", "Graph 403", "Graph 413", "Graph 422"]
        .iter()
        .any(|p| e.msg().starts_with(p))
}

/// Order code → thread id of the 30 newest threads.
async fn chuoi_gan_day(gc: &GraphClient, n: &Nguon) -> Kq<HashMap<String, String>> {
    let url = format!(
        "/teams/{}/channels/{}/messages?$top=30",
        urlencoding::encode(&n.nhom_id),
        urlencoding::encode(&n.kenh_id)
    );
    let raw = gc.get_json(YeuCau::get(&url).scope(SCOPE_CHAT_DOC)).await?;
    let v: Value = serde_json::from_str(&raw).unwrap_or_default();
    let mut ra = HashMap::new();
    for m in v["value"].as_array().into_iter().flatten() {
        let ma = crate::tab_auto::ma_chu_de_tu_tin(m);
        if let Some(id) = m["id"].as_str()
            && !m["deletedDateTime"].is_string()
            && !ma.is_empty()
        {
            ra.entry(ma).or_insert_with(|| id.to_owned());
        }
    }
    Ok(ra)
}

/// The messages of people in the threads that moved since `moc`, oldest first. Without a mark only
/// the newest page is read. A thread's older messages come too: the check for copies needs them.
async fn doc_kenh_nguon(
    gc: &GraphClient,
    nhom_id: &str,
    kenh_id: &str,
    kenh_nguon: &str,
    moc: Option<i64>,
) -> Kq<Vec<Tin>> {
    let mut url = Some(format!(
        "/teams/{}/channels/{}/messages?$top=50&$expand=replies",
        urlencoding::encode(nhom_id),
        urlencoding::encode(kenh_id)
    ));
    let mut ra = Vec::new();
    for _ in 0..TOI_DA_TRANG {
        let Some(u) = url.take() else { break };
        let raw = gc.get_json(YeuCau::get(&u).scope(SCOPE_CHAT_DOC)).await?;
        let mut v: Value = serde_json::from_str(&raw).unwrap_or_default();
        let mut co_moi = false;
        for th in v["value"].as_array_mut().into_iter().flatten() {
            let mut tra_loi = match th["replies"].take() {
                Value::Array(a) => a,
                _ => Vec::new(),
            };
            let mut tiep = th[concat!("replies", "@odata.nextLink")]
                .as_str()
                .map(str::to_owned);
            for _ in 0..TOI_DA_TRANG {
                let Some(u) = tiep.take() else { break };
                let raw = gc.get_json(YeuCau::get(&u).scope(SCOPE_CHAT_DOC)).await?;
                let v: Value = serde_json::from_str(&raw).unwrap_or_default();
                tra_loi.extend(v["value"].as_array().cloned().unwrap_or_default());
                tiep = v["@odata.nextLink"].as_str().map(str::to_owned);
            }
            let goc = th["id"].as_str().unwrap_or_default().to_owned();
            let ma = crate::tab_auto::ma_chu_de_tu_tin(th);
            let xoa = th["deletedDateTime"].is_string();
            for m in std::iter::once(&*th).chain(&tra_loi) {
                let Some(ms) = m["createdDateTime"].as_str().and_then(moc_ms) else {
                    continue;
                };
                co_moi |= moc.is_some_and(|x| ms > x);
                if xoa {
                    continue;
                }
                for t in doc_tin(&m.to_string()) {
                    let rong = t.chu.trim().is_empty() && t.tep.is_empty() && t.anh.is_empty();
                    if t.la_tin_nguoi && !rong && !co_dau_chuyen_tiep(&t.chu, kenh_nguon) {
                        ra.push(Tin {
                            ms,
                            link: m["webUrl"].as_str().unwrap_or_default().to_owned(),
                            goc: goc.clone(),
                            ma: ma.clone(),
                            t,
                        });
                    }
                }
            }
        }
        // A whole page with nothing new ends the look back.
        if co_moi {
            url = v["@odata.nextLink"].as_str().map(str::to_owned);
        }
    }
    ra.sort_by_key(|x| x.ms);
    Ok(ra)
}

/// The threads of `kenh` (channel or team names) with any activity after `tu`: a new post, a reply
/// to an old one, an edit. Teams lists the thread that moved last first, so only the first pages are
/// read. An answer that may be incomplete is an error: the caller moves its mark on this.
pub(crate) async fn chuoi_moi(gc: &GraphClient, kenh: &[String], tu: i64) -> Kq<Vec<Value>> {
    let cac = nap_tat_ca_kenh(gc).await?;
    let mut ra = Vec::new();
    for ten in kenh {
        let (nhom_id, kenh_id) = cac.tim(ten)?;
        let (ds, _) = chuoi_moi_cua_kenh(gc, &nhom_id, &kenh_id, ten, Some(tu), 50).await?;
        ra.extend(ds.iter().map(|th| {
            serde_json::json!({
                "kenh": ten,
                "goc": th["id"],
                "don": crate::tab_auto::ma_chu_de_tu_tin(th),
            })
        }));
    }
    Ok(ra)
}

/// The threads of one channel that moved after `tu`, as Graph gives them, and the newest time
/// Teams wrote on any of them; `top` threads a page. Without `tu` only that time is read, from the
/// first page.
pub(crate) async fn chuoi_moi_cua_kenh(
    gc: &GraphClient,
    nhom_id: &str,
    kenh_id: &str,
    ten: &str,
    tu: Option<i64>,
    top: usize,
) -> Kq<(Vec<Value>, Option<i64>)> {
    const TRANG: usize = 200;
    let mut ra = Vec::new();
    let mut moc = tu;
    let mut url = Some(format!(
        "/teams/{}/channels/{}/messages?$top={top}&$expand=replies",
        urlencoding::encode(nhom_id),
        urlencoding::encode(kenh_id)
    ));
    let mut trang = 0;
    while let Some(u) = url.take() {
        trang += 1;
        if trang > TRANG {
            return Err(LoiTeams::ThongThuong(format!(
                "Kênh `{ten}` có quá nhiều chuỗi mới, hãy lùi mốc lại gần hơn"
            )));
        }
        let raw = gc.get_json(YeuCau::get(&u).scope(SCOPE_CHAT_DOC)).await?;
        let mut v: Value = serde_json::from_str(&raw).unwrap_or_default();
        let sau = v["@odata.nextLink"].as_str().map(str::to_owned);
        let Value::Array(ds) = v["value"].take() else {
            return Err(LoiTeams::TamThoi(format!(
                "Kênh `{ten}` trả lời không đọc được"
            )));
        };
        let mut co_moi = false;
        for th in ds {
            let tra_loi = th["replies"].as_array().into_iter().flatten();
            let cuoi = std::iter::once(&th)
                .chain(tra_loi)
                .flat_map(|m| [&m["createdDateTime"], &m["lastModifiedDateTime"]])
                .filter_map(|x| x.as_str().and_then(moc_ms))
                .max();
            moc = moc.max(cuoi);
            let Some(tu) = tu else { continue };
            let moi = cuoi.is_some_and(|ms| ms > tu);
            co_moi |= moi;
            // Not every reply came along: the unread ones may be the new ones.
            if moi || th[concat!("replies", "@odata.nextLink")].is_string() {
                ra.push(th);
            }
        }
        // A whole page with nothing new ends the look back.
        if co_moi {
            url = sau;
        }
    }
    Ok((ra, moc))
}

/// Reads `trang` pages of a channel, newest thread first, and adds every thread with its replies to `tep`, one JSON a
/// line. `tiep` is where the last call stopped; the answer says where this one did, null at the end of the channel.
pub(crate) async fn quet_kenh(
    gc: &GraphClient,
    ten: &str,
    tiep: Option<&str>,
    trang: usize,
    tep: &std::path::Path,
) -> Kq<Value> {
    use std::io::Write;
    let mut url = match tiep {
        // The account's token goes with every request: only Graph itself may get it.
        Some(u) if u.starts_with("https://graph.microsoft.com/") => Some(u.to_owned()),
        Some(u) => {
            return Err(LoiTeams::ThongThuong(format!(
                "`tiep` không phải địa chỉ của Graph: {u}"
            )));
        }
        None => {
            let (nhom_id, kenh_id) = nap_tat_ca_kenh(gc).await?.tim(ten)?;
            Some(format!(
                "/teams/{}/channels/{}/messages?$top=50&$expand=replies",
                urlencoding::encode(&nhom_id),
                urlencoding::encode(&kenh_id)
            ))
        }
    };
    let hong = |e: std::io::Error| {
        LoiTeams::ThongThuong(format!("Không ghi được `{}`: {e}", tep.display()))
    };
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(tep)
        .map_err(hong)?;
    let mut so = 0;
    for _ in 0..trang {
        let Some(u) = url.take() else { break };
        let raw = gc.get_json(YeuCau::get(&u).scope(SCOPE_CHAT_DOC)).await?;
        let v: Value = serde_json::from_str(&raw).unwrap_or_default();
        let Some(ds) = v["value"].as_array() else {
            return Err(LoiTeams::TamThoi(format!(
                "Kênh `{ten}` trả lời không đọc được"
            )));
        };
        // A call that breaks half way is done again from the last answer: its first pages are then there twice.
        let dong: String = ds.iter().map(|th| format!("{th}\n")).collect();
        f.write_all(dong.as_bytes()).map_err(hong)?;
        so += ds.len();
        url = v["@odata.nextLink"].as_str().map(str::to_owned);
    }
    Ok(serde_json::json!({ "so": so, "tiep": url }))
}

/// Saves files and pictures of channel messages, twelve at a time: a file by its `contentUrl`, a picture by its address
/// in Graph. Returns the ones that could not be had, `[address, reason]`.
pub(crate) async fn tai_lien_ket(
    gc: &GraphClient,
    viec: Vec<(String, std::path::PathBuf)>,
) -> Vec<(String, String)> {
    const TOI_DA: u64 = 300 << 20;
    let futs: Vec<_> = viec
        .iter()
        .map(|(url, dich)| async move {
            let muc = if url.starts_with("https://graph.microsoft.com/") {
                url.clone()
            } else {
                format!(
                    "/shares/{}/driveItem/content",
                    teams_graph::chat::ma_share(url)
                )
            };
            let yc = YeuCau::get(&muc).scope(SCOPE_CHAT_DOC);
            let yc = if muc == *url { yc } else { YeuCau::get(&muc) };
            match gc.tai_ve(yc, dich, TOI_DA, None).await {
                Ok(Some(_)) => None,
                Ok(None) => Some((url.clone(), "lớn hơn 300 MB".to_owned())),
                Err(e) => Some((url.clone(), e.msg())),
            }
        })
        .collect();
    chay_song_song(futs, 12)
        .await
        .into_iter()
        .flatten()
        .collect()
}

/// Already a forwarded message: forwarding it again would loop.
fn co_dau_chuyen_tiep(chu: &str, kenh_nguon: &str) -> bool {
    chu.contains("[Chuyển tiếp từ ")
        || chu.contains(DAU_CHUOI_MOI)
        || chu.starts_with(&format!("[{}]", kenh_nguon.trim()))
}

type TeamChs = (String, String, Vec<(String, String)>);

struct CacKenh {
    nhom: Vec<TeamChs>,
    /// A team whose channels could not be read: the reason when a name is then not found.
    loi: Option<LoiTeams>,
}

/// Fetches channels for all joined teams in parallel to stay well under 30s.
async fn nap_tat_ca_kenh(gc: &GraphClient) -> Kq<CacKenh> {
    let teams = gc.nhom_cua_toi().await?;
    let futs: Vec<_> = teams
        .iter()
        .map(|(tid, _)| async move { gc.kenh_cua_nhom(tid).await })
        .collect();
    let mut loi = None;
    let mut nhom = Vec::new();
    for ((tid, ten), kenh) in teams.iter().zip(chay_song_song(futs, 8).await) {
        match kenh {
            Ok(k) => nhom.push((tid.clone(), ten.clone(), k)),
            Err(e) => loi = Some(e),
        }
    }
    Ok(CacKenh { nhom, loi })
}

impl CacKenh {
    /// `(team id, channel id)` by channel name first, then by team name (its `General` or first
    /// channel).
    fn tim(&self, ten: &str) -> Kq<(String, String)> {
        let want = ten.trim().to_lowercase();
        for (tid, _, chs) in &self.nhom {
            if let Some((cid, _)) = chs.iter().find(|(_, cn)| cn.trim().to_lowercase() == want) {
                return Ok((tid.clone(), cid.clone()));
            }
        }
        for (tid, tname, chs) in &self.nhom {
            if tname.trim().to_lowercase() == want
                && let Some((cid, _)) = chs
                    .iter()
                    .find(|(_, cn)| cn.eq_ignore_ascii_case("General"))
                    .or_else(|| chs.first())
            {
                return Ok((tid.clone(), cid.clone()));
            }
        }
        let thieu = format!("Không tìm thấy team/kênh `{ten}` trong Teams");
        Err(match &self.loi {
            Some(e) => LoiTeams::TamThoi(format!("{thieu}; có nhóm chưa đọc được: {}", e.msg())),
            None => LoiTeams::ThongThuong(thieu),
        })
    }
}
