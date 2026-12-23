//! `teams-plugin tab nhan-viec`: what AHW takes orders from. Read only: it never sends or
//! writes anything on Teams or Lists, and keeps no state of its own.
//!
//! - `tai-khoan`: the AI account and the account of the workflow, without the network.
//! - `nguoi`, stdin `{ten}`: members of the source channels by name, with their user id.
//! - no argument, stdin `{tu_ms, moc}`: the messages since `tu_ms` that tag the AI account,
//!   with the sender's id, and the orders whose assignee became the AI account, with who set
//!   it (empty when the history does not say). `moc` is this command's own cursor, which the
//!   caller keeps; `loi` names what could not be read.

use crate::tab_don::{chon_tai_khoan_tab, doc_stdin};
use crate::tab_thong_bao::don_cua_chu_de;
use crate::tab_xem::mo_client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use teams_graph::cau_hinh::CauHinh;
use teams_graph::chat::{doc_hoi_thoai, moc_ms};
use teams_graph::graph_client::{GraphClient, SCOPE_CHAT_DOC, YeuCau};
use teams_graph::kho::{DonTomTat, ban_do_don_thong_bao};
use teams_graph::models::{DonTeams, LoiTeams};
use teams_graph::nguon::{Nguon, SoNguon, Vai};
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, thu_muc_du_lieu};

/// Pages of 50 threads read back in one channel.
const TRANG_TIN: usize = 20;
/// Pages of one order list in one read (200 rows each).
const TRANG_DONG: usize = 250;
const DAI_TOI_DA: usize = 4000;
const META: &str = "teamsConversationMetadata";

/// What is kept between reads, per source.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Moc {
    link: Option<String>,
    /// Thread id to (channel, item id, order code).
    chuoi: BTreeMap<String, (String, String, String)>,
}

struct Ai {
    id: String,
    ten: String,
}

fn nguoi_json(t: Option<&TaiKhoan>) -> Value {
    t.map_or(Value::Null, |t| json!({ "id": t.id, "ten": t.ten }))
}

fn tai_khoan_cua<'a>(so: &'a SoTaiKhoan, nhan: &Option<String>) -> Option<&'a TaiKhoan> {
    nhan.as_deref().and_then(|n| so.tim(n).ok())
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let thu_muc = thu_muc_du_lieu()?;
    let so_tk = SoTaiKhoan::doc(&thu_muc)?;
    let ai = tai_khoan_cua(&so_tk, &so_tk.mac_dinh_ai);
    let chu = tai_khoan_cua(&so_tk, &so_tk.mac_dinh_workflow);
    match args {
        ["tai-khoan"] => Ok(json!({ "ai": nguoi_json(ai), "chu": nguoi_json(chu) })),
        ["nguoi"] => tim_nguoi(&thu_muc, &so_tk, stdin["ten"].as_str().unwrap_or_default()),
        [] => {
            let ai = ai.ok_or(
                "Chưa đặt tài khoản AI (Cài đặt › Plugin › Teams › Tài khoản)".to_string(),
            )?;
            let tu = stdin["tu_ms"]
                .as_i64()
                .ok_or("Thiếu tham số `tu_ms`".to_string())?;
            let cu: BTreeMap<String, Moc> =
                serde_json::from_value(stdin["moc"].clone()).unwrap_or_default();
            let ai = Ai {
                id: ai.id.clone(),
                ten: ai.ten.clone(),
            };
            let mut ra = doc_moi(&thu_muc, &so_tk, &ai, tu, cu)?;
            ra["ai"] = json!({ "id": ai.id, "ten": ai.ten });
            ra["chu"] = nguoi_json(chu);
            Ok(ra)
        }
        _ => Err(format!("Lệnh nhận việc không hợp lệ: {}", args.join(" "))),
    }
}

fn tim_nguoi(thu_muc: &Path, so_tk: &SoTaiKhoan, ten: &str) -> Result<Value, String> {
    let tim = teams_graph::parse_graph::bo_dau(ten.trim()).to_lowercase();
    if tim.is_empty() {
        return Ok(json!({ "nguoi": [] }));
    }
    let so_nguon = SoNguon::doc(thu_muc)?;
    let (gc, rt) = mo_client(chon_tai_khoan_tab(so_tk, "", None)?)?;
    let mut ra = Vec::new();
    let mut thay = BTreeSet::new();
    for n in &so_nguon.nguon {
        let ds = rt.block_on(gc.thanh_vien_kenh(n)).map_err(|e| e.msg())?;
        for t in ds {
            let khop = teams_graph::parse_graph::bo_dau(&t.ten)
                .to_lowercase()
                .contains(&tim);
            if khop && !t.id.is_empty() && ra.len() < 20 && thay.insert(t.id.clone()) {
                ra.push(json!({ "id": t.id, "ten": t.ten }));
            }
        }
    }
    Ok(json!({ "nguoi": ra }))
}

fn doc_moi(
    thu_muc: &Path,
    so_tk: &SoTaiKhoan,
    ai: &Ai,
    tu: i64,
    mut cu: BTreeMap<String, Moc>,
) -> Result<Value, String> {
    let so_nguon = SoNguon::doc(thu_muc)?;
    let goc = CauHinh::tu_moi_truong()?.goc_graph;
    let (gc, rt) = mo_client(chon_tai_khoan_tab(so_tk, "", None)?)?;
    let ban_do = ban_do_don_thong_bao(thu_muc);
    let (mut tin, mut giao, mut loi) = (Vec::new(), Vec::new(), Vec::new());
    for n in &so_nguon.nguon {
        let mut moc = cu.get(&n.ten).cloned().unwrap_or_default();
        match rt.block_on(doc_don_doi(&gc, &goc, n, ai, tu, &mut moc)) {
            Ok(moi) => {
                giao.extend(moi);
                // Kept only when the whole list was read, so a failed part is read again.
                cu.insert(n.ten.clone(), moc.clone());
            }
            Err(e) => loi.push(format!("{}: danh sách đơn: {}", n.ten, e.msg())),
        }
        if n.nhom_id.is_empty() || n.kenh_id.is_empty() {
            continue;
        }
        let mut kenh: BTreeSet<&str> = moc.chuoi.values().map(|c| c.0.as_str()).collect();
        kenh.insert(&n.kenh_id);
        for k in kenh {
            let chinh = k == n.kenh_id;
            let theo_ten = chinh.then(|| ban_do.get(&n.ten)).flatten();
            match rt.block_on(doc_tin_kenh(&gc, n, k, ai, tu, &moc, theo_ten)) {
                Ok(moi) => tin.extend(moi),
                // A channel of an old forwarded thread the account is not in: not an error.
                Err(e)
                    if !chinh
                        && ["Graph 403", "Graph 404"]
                            .iter()
                            .any(|m| e.msg().starts_with(m)) => {}
                Err(e) => loi.push(format!("{}: tin nhắn: {}", n.ten, e.msg())),
            }
        }
    }
    let mut thay = BTreeSet::new();
    tin.retain(|t: &Value| thay.insert(t["id"].to_string()));
    Ok(json!({ "tin": tin, "giao": giao, "moc": cu, "loi": loi }))
}

/// A stored cursor is only followed to the same Graph, so the token goes nowhere else.
fn link_an_toan(goc: &str, link: &str) -> bool {
    link.strip_prefix(goc.trim_end_matches('/'))
        .is_some_and(|rest| rest.starts_with("/v1.0/"))
}

/// Whether the AI account is one of the people of an assignee column.
fn co_ai(trien_khai: &str, ai: &Ai) -> bool {
    !ai.ten.trim().is_empty() && trien_khai.split(", ").any(|t| t.trim() == ai.ten.trim())
}

/// The rows of one list changed since the cursor: the threads they name, and the assignments
/// to the AI account.
async fn doc_don_doi(
    gc: &GraphClient,
    goc: &str,
    n: &Nguon,
    ai: &Ai,
    tu: i64,
    moc: &mut Moc,
) -> Result<Vec<Value>, LoiTeams> {
    let goc_list = format!("/sites/{}/lists/{}", n.site_id, n.list_id);
    // A stored cursor keeps the columns it was made with; a new one asks the list for them.
    let cu = moc.link.clone().filter(|l| link_an_toan(goc, l));
    let dau = || async {
        let mut cot = vec!["Title".to_string()];
        let raw = gc
            .get_json(YeuCau::get(&format!("{goc_list}/columns")))
            .await?;
        // The thread column's own name may carry a suffix.
        cot.extend(
            teams_graph::parse_graph::doc_cot(&raw)
                .into_iter()
                .map(|c| c.ten)
                .filter(|t| t.starts_with(META)),
        );
        if let Some(c) = n.vai.get(&Vai::NguoiLam) {
            cot.push(c.clone());
            // A person column comes back as `<name>LookupId`; only a select of that name
            // returns it.
            cot.push(format!("{c}LookupId"));
        }
        Ok::<_, LoiTeams>(format!(
            "{goc_list}/items/delta?$expand=fields($select={})&$top=200",
            cot.join(",")
        ))
    };
    let mut link = match cu {
        Some(link) => link,
        None => dau().await?,
    };
    let mut trang = Vec::new();
    let mut lam_lai = false;
    let mut con = None;
    for _ in 0..TRANG_DONG {
        let t = match gc.get_json(YeuCau::get(&link)).await {
            Ok(t) => t,
            // The cursor expired: read the whole list again; `tu` still bounds what counts.
            Err(LoiTeams::DeltaHetHan) if !lam_lai => {
                lam_lai = true;
                link = dau().await?;
                trang.clear();
                continue;
            }
            Err(e) => return Err(e),
        };
        let (sau, delta) = teams_graph::delta::lien_ket(&t);
        trang.push(t);
        match sau {
            Some(sau) => link = sau,
            None => {
                con = delta;
                break;
            }
        }
    }
    // Past the page limit the next read goes on from where this one stopped.
    moc.link = con.or(Some(link));

    let mut dong: Vec<Value> = Vec::new();
    for t in &trang {
        let v: Value = serde_json::from_str(t).unwrap_or_default();
        for it in v["value"].as_array().into_iter().flatten() {
            let id = it["id"].as_str().unwrap_or_default();
            moc.chuoi.retain(|_, c| c.1 != id);
            if it.get("@removed").is_some() || it.get("deleted").is_some() {
                continue;
            }
            let ma = it["fields"]["Title"].as_str().unwrap_or_default();
            let meta = (it["fields"].as_object().into_iter().flatten())
                .find(|(k, _)| k.starts_with(META))
                .and_then(|(_, v)| v.as_str())
                .unwrap_or_default();
            for h in doc_hoi_thoai(meta) {
                moc.chuoi
                    .insert(h.conv_id, (h.channel_id, id.to_string(), ma.to_string()));
            }
            dong.push(it.clone());
        }
    }
    if dong.is_empty() || !n.vai.contains_key(&Vai::NguoiLam) {
        return Ok(Vec::new());
    }
    let ds = gc
        .doc_dong(n, vec![json!({ "value": dong }).to_string()])
        .await?;
    let mut giao = Vec::new();
    for d in ds.don.iter().filter(|d| co_ai(&d.trien_khai, ai)) {
        let Some(it) = dong.iter().find(|it| it["id"].as_str() == Some(&d.id)) else {
            continue;
        };
        let sua = it["lastModifiedDateTime"]
            .as_str()
            .and_then(moc_ms)
            .unwrap_or(i64::MAX);
        // A row not changed since `tu` cannot have been assigned after it.
        if sua < tu {
            continue;
        }
        let tao = it["createdDateTime"].as_str().and_then(moc_ms);
        giao.push(lan_giao(gc, n, ai, d, tao, sua).await?);
    }
    Ok(giao)
}

/// When the assignee of `d` became the AI account and who did it, from the row's history.
async fn lan_giao(
    gc: &GraphClient,
    n: &Nguon,
    ai: &Ai,
    d: &DonTeams,
    tao: Option<i64>,
    sua: i64,
) -> Result<Value, LoiTeams> {
    let url = format!(
        "/sites/{}/lists/{}/items/{}/versions?$expand=fields",
        n.site_id,
        n.list_id,
        urlencoding::encode(&d.id)
    );
    let mut ban: Vec<Value> = Vec::new();
    for t in gc.get_trang(YeuCau::get(&url), 5).await? {
        let v: Value = serde_json::from_str(&t).unwrap_or_default();
        ban.extend(v["value"].as_array().cloned().unwrap_or_default());
    }
    // Newest first, whatever order the server used.
    ban.sort_by_key(|b| std::cmp::Reverse(b["lastModifiedDateTime"].as_str().and_then(moc_ms)));
    let dong: Vec<Value> = ban
        .iter()
        .map(|b| json!({ "id": b["id"], "fields": b["fields"] }))
        .collect();
    let doc = gc
        .doc_dong(n, vec![json!({ "value": dong }).to_string()])
        .await?;
    let co = |b: &Value| {
        doc.don
            .iter()
            .find(|x| b["id"].as_str() == Some(&x.id))
            .is_some_and(|x| co_ai(&x.trien_khai, ai))
    };
    let so = ban.iter().take_while(|b| co(b)).count();
    // The row names the AI but the history does not show it: who did it is not known.
    if so == 0 {
        return Ok(json!({
            "nguon": n.ten, "don": d.id, "ma": d.title,
            "boi_id": "", "boi": "", "luc_ms": sua,
        }));
    }
    let lan = &ban[so - 1];
    let luc = lan["lastModifiedDateTime"].as_str().and_then(moc_ms);
    // Seen as a change from someone else, or the row was made that way. Otherwise the
    // oldest version at hand need not be the one that set it.
    let biet = so < ban.len() || (luc.is_some() && luc == tao);
    let boi = |k: &str| {
        if biet {
            lan["lastModifiedBy"]["user"][k]
                .as_str()
                .unwrap_or_default()
        } else {
            ""
        }
    };
    Ok(json!({
        "nguon": n.ten,
        "don": d.id,
        "ma": d.title,
        "boi_id": boi("id"),
        "boi": boi("displayName"),
        "luc_ms": luc.unwrap_or(0),
    }))
}

/// The messages of `kenh` since `tu` that tag the AI account and are not its own.
async fn doc_tin_kenh(
    gc: &GraphClient,
    n: &Nguon,
    kenh: &str,
    ai: &Ai,
    tu: i64,
    moc: &Moc,
    theo_ten: Option<&BTreeMap<String, DonTomTat>>,
) -> Result<Vec<Value>, LoiTeams> {
    let moi = |m: &Value| {
        m["createdDateTime"]
            .as_str()
            .and_then(moc_ms)
            .is_some_and(|at| at >= tu)
    };
    let mut url = Some(format!(
        "/teams/{}/channels/{}/messages?$top=50&$expand=replies",
        urlencoding::encode(&gc.nhom_cua_kenh(n, kenh).await?),
        urlencoding::encode(kenh)
    ));
    let mut ra = Vec::new();
    for _ in 0..TRANG_TIN {
        let Some(u) = url.take() else { break };
        let raw = gc.get_json(YeuCau::get(&u).scope(SCOPE_CHAT_DOC)).await?;
        let v: Value = serde_json::from_str(&raw).unwrap_or_default();
        let mut co_moi = false;
        for th in v["value"].as_array().into_iter().flatten() {
            let mut tra_loi = th["replies"].as_array().cloned().unwrap_or_default();
            let mut tiep = th[concat!("replies", "@odata.nextLink")]
                .as_str()
                .map(str::to_owned);
            for _ in 0..TRANG_TIN {
                let Some(u) = tiep.take() else { break };
                let raw = gc.get_json(YeuCau::get(&u).scope(SCOPE_CHAT_DOC)).await?;
                let v: Value = serde_json::from_str(&raw).unwrap_or_default();
                tra_loi.extend(v["value"].as_array().cloned().unwrap_or_default());
                tiep = v["@odata.nextLink"].as_str().map(str::to_owned);
            }
            let goc_id = th["id"].as_str().unwrap_or_default();
            let don = moc
                .chuoi
                .get(goc_id)
                .map(|c| (c.1.clone(), c.2.clone()))
                .or_else(|| don_cua_chu_de(th, theo_ten).map(|d| (d.id.clone(), d.ma.clone())))
                .unwrap_or_default();
            for m in std::iter::once(th).chain(&tra_loi) {
                if !moi(m) {
                    continue;
                }
                co_moi = true;
                if let Some(t) = xet(n, m, ai, &don) {
                    ra.push(t);
                }
            }
        }
        // A whole page with nothing new ends the look back.
        if co_moi {
            url = v["@odata.nextLink"].as_str().map(str::to_owned);
        }
    }
    Ok(ra)
}

fn xet(n: &Nguon, m: &Value, ai: &Ai, don: &(String, String)) -> Option<Value> {
    if m["deletedDateTime"].is_string()
        || m["messageType"].as_str().unwrap_or("message") != "message"
    {
        return None;
    }
    let tu_id = m["from"]["user"]["id"].as_str().unwrap_or_default();
    if tu_id == ai.id {
        return None;
    }
    // The tags of the AI account, by the id Teams gives, never by the words of the message.
    let tag: Vec<i64> = m["mentions"]
        .as_array()?
        .iter()
        .filter(|g| g["mentioned"]["user"]["id"].as_str() == Some(&ai.id))
        .filter_map(|g| g["id"].as_i64())
        .collect();
    if tag.is_empty() {
        return None;
    }
    let ten = ["user", "application"]
        .iter()
        .find_map(|k| m["from"][k]["displayName"].as_str())
        .unwrap_or("Ai đó");
    let tep: Vec<Value> = m["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["contentType"] == "reference")
        .filter_map(|a| {
            let url = a["contentUrl"].as_str().filter(|u| !u.is_empty())?;
            Some(json!({ "ten": a["name"].as_str().unwrap_or("tệp"), "url": url }))
        })
        .collect();
    Some(json!({
        "id": m["id"],
        "nguon": n.ten,
        "don": don.0,
        "ma": don.1,
        "nguoi_id": tu_id,
        "nguoi": ten,
        "noi_dung": chu_cua(m["body"]["content"].as_str().unwrap_or_default(), &tag),
        "luc_ms": m["createdDateTime"].as_str().and_then(moc_ms),
        "tep": tep,
    }))
}

/// The words of a message without the tags of the AI account.
fn chu_cua(html: &str, tag: &[i64]) -> String {
    let mut chu = html.to_string();
    for id in tag {
        let mo = format!("<at id=\"{id}\">");
        while let Some(a) = chu.find(&mo) {
            let Some(b) = chu[a..].find("</at>") else {
                break;
            };
            chu.replace_range(a..a + b + "</at>".len(), " ");
        }
    }
    let chu = chu
        .replace("</p>", "\n")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    let mut ra = String::new();
    let mut trong = false;
    for c in chu.chars() {
        match c {
            '<' => trong = true,
            '>' => trong = false,
            _ if !trong => ra.push(c),
            _ => {}
        }
    }
    let ra = ra
        .replace("&nbsp;", " ")
        .replace('\u{a0}', " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let dong: Vec<String> = ra
        .lines()
        .map(|d| d.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|d| !d.is_empty())
        .collect();
    dong.join("\n").chars().take(DAI_TOI_DA).collect()
}
