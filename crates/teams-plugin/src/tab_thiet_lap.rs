//! Setup tab (`tab thiet-lap`, P15, specs/plugin-teams.md GD8): manages order sources
//! by picking Teams groups, channels, SharePoint lists, and mapping column roles.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use teams_graph::cau_hinh::CauHinh;
use teams_graph::don::DanhSachSite;
use teams_graph::graph_client::GraphClient;
use teams_graph::models::CotList;
use teams_graph::nguon::{Nguon, SoNguon, Vai};
use teams_graph::tai_khoan::{SoTaiKhoan, kho_token, thu_muc_du_lieu};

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

fn chon_tai_khoan(so: &SoTaiKhoan) -> Option<teams_graph::tai_khoan::TaiKhoan> {
    let nhan = so
        .mac_dinh_ai
        .as_deref()
        .or(so.mac_dinh_workflow.as_deref());
    if let Some(n) = nhan
        && let Ok(tk) = so.tim(n)
    {
        return Some(tk.clone());
    }
    so.tai_khoan.first().cloned()
}

fn tom_tat_vai(n: &Nguon) -> String {
    Vai::TAT_CA
        .into_iter()
        .filter_map(|v| n.vai.get(&v).map(|c| format!("{v}={c}")))
        .collect::<Vec<_>>()
        .join(", ")
}

struct ViewThietLap<'a> {
    so_nguon: &'a SoNguon,
    nhom_ds: &'a [(String, String)],
    nhom_chon: &'a str,
    kenh_ds: &'a [(String, String)],
    list_ds: &'a [DanhSachSite],
    nguon_chon: Option<&'a Nguon>,
    cots: &'a [CotList],
    thong_bao: Option<&'a str>,
    loi_graph: Option<&'a str>,
}

fn dung_man_hinh(v: &ViewThietLap<'_>) -> Value {
    let so_nguon = v.so_nguon;
    let nhom_ds = v.nhom_ds;
    let nhom_chon = v.nhom_chon;
    let kenh_ds = v.kenh_ds;
    let list_ds = v.list_ds;
    let nguon_chon = v.nguon_chon;
    let cots = v.cots;
    let thong_bao = v.thong_bao;
    let loi_graph = v.loi_graph;
    let nguon_rows: Vec<Value> = so_nguon
        .nguon
        .iter()
        .map(|n| {
            json!({
                "id": n.ten,
                "cells": [n.ten, n.nhom_id, n.kenh_id, n.site_id, n.list_id, tom_tat_vai(n)]
            })
        })
        .collect();

    let mut sections = Vec::new();

    let mut chao = format!("Đã khai {} nguồn đơn.", so_nguon.nguon.len());
    if let Some(tb) = thong_bao {
        chao.push('\n');
        chao.push_str(tb);
    }
    if let Some(e) = loi_graph {
        chao.push('\n');
        chao.push_str(e);
    }

    let ten_nhom_chon = nhom_ds
        .iter()
        .find(|(id, _)| id == nhom_chon)
        .map(|(_, t)| t.as_str())
        .unwrap_or(nhom_chon);
    let nhom_choices: Vec<Value> = nhom_ds
        .iter()
        .map(|(id, ten)| json!({ "value": id, "label": ten }))
        .collect();
    let kenh_choices: Vec<Value> = kenh_ds
        .iter()
        .map(|(id, ten)| json!({ "value": id, "label": ten }))
        .collect();
    let list_choices: Vec<Value> = list_ds
        .iter()
        .map(|l| json!({ "value": l.list_id, "label": l.ten }))
        .collect();

    let mut them_actions = Vec::new();
    if !nhom_choices.is_empty() {
        them_actions.push(json!({
            "label": "Đổi nhóm",
            "command": ["teams-plugin.exe", "tab", "thiet-lap", "chon-nhom"],
            "timeout_s": 60,
            "inputs": [
                { "name": "nhom", "label": "Nhóm Teams", "kind": "choice", "choices": nhom_choices, "default": nhom_chon }
            ]
        }));
    }
    if !nhom_choices.is_empty() && !kenh_choices.is_empty() && !list_choices.is_empty() {
        them_actions.push(json!({
            "label": "Thêm nguồn",
            "command": ["teams-plugin.exe", "tab", "thiet-lap", "them"],
            "timeout_s": 60,
            "inputs": [
                { "name": "ten", "label": "Tên nguồn", "kind": "text", "required": true },
                { "name": "nhom", "label": "Nhóm Teams", "kind": "choice", "choices": nhom_choices, "default": nhom_chon },
                { "name": "kenh", "label": "Kênh", "kind": "choice", "choices": kenh_choices, "default": kenh_ds[0].0 },
                { "name": "danh_sach", "label": "Danh sách", "kind": "choice", "choices": list_choices, "default": list_ds[0].list_id }
            ]
        }));
    }

    let mut sec_nhom = json!({
        "title": "Thêm nguồn mới",
        "view": "text",
        "text": if nhom_ds.is_empty() {
            format!("{chao}\nChưa tải được danh sách nhóm Teams.")
        } else {
            format!("{chao}\nNhóm đang chọn: {ten_nhom_chon} ({} kênh, {} danh sách).", kenh_ds.len(), list_ds.len())
        }
    });
    if !them_actions.is_empty() {
        sec_nhom["actions"] = json!(them_actions);
    }
    sections.push(sec_nhom);

    let mut sec_bang = json!({
        "title": "Danh sách nguồn (bấm dòng để chọn gán vai cột)",
        "view": "table",
        "columns": ["Tên", "Nhóm", "Kênh", "Site", "Danh sách", "Vai cột"],
        "rows": nguon_rows,
        "row_action": {
            "command": ["teams-plugin.exe", "tab", "thiet-lap", "chon-nguon"],
            "timeout_s": 60
        }
    });

    if !so_nguon.nguon.is_empty() {
        let nguon_choices: Vec<Value> = so_nguon.nguon.iter().map(|n| json!(n.ten)).collect();
        let active = nguon_chon.unwrap_or(&so_nguon.nguon[0]);
        let cot_choices = |cur: Option<&str>| {
            let mut ds = vec![json!({ "value": "", "label": "(Bỏ trống)" })];
            let mut has_cur = cur.is_none_or(str::is_empty);
            for c in cots {
                let nhan = if c.tieu_de.is_empty() || c.tieu_de == c.ten {
                    c.ten.clone()
                } else {
                    format!("{} ({})", c.tieu_de, c.ten)
                };
                if Some(c.ten.as_str()) == cur {
                    has_cur = true;
                }
                ds.push(json!({ "value": c.ten, "label": nhan }));
            }
            if !has_cur && let Some(c) = cur {
                ds.push(json!(c));
            }
            ds
        };
        let role_inputs: Vec<Value> = Vai::TAT_CA
            .into_iter()
            .map(|v| {
                let cur = active.vai.get(&v).map(String::as_str);
                json!({
                    "name": v.ten(),
                    "label": format!("Vai {v}"),
                    "kind": "choice",
                    "choices": cot_choices(cur),
                    "default": cur.unwrap_or("")
                })
            })
            .collect();
        let mut vai_inputs = vec![json!({
            "name": "nguon",
            "label": "Nguồn",
            "kind": "choice",
            "choices": nguon_choices,
            "default": active.ten
        })];
        vai_inputs.extend(role_inputs);

        sec_bang["actions"] = json!([
            {
                "label": "Gán vai cột",
                "command": ["teams-plugin.exe", "tab", "thiet-lap", "gan-vai"],
                "timeout_s": 60,
                "inputs": vai_inputs
            },
            {
                "label": "Đổi tên nguồn",
                "command": ["teams-plugin.exe", "tab", "thiet-lap", "doi-ten"],
                "timeout_s": 30,
                "inputs": [
                    { "name": "cu", "label": "Nguồn hiện tại", "kind": "choice", "choices": nguon_choices, "default": active.ten },
                    { "name": "moi", "label": "Tên mới", "kind": "text", "required": true }
                ]
            },
            {
                "label": "Xóa nguồn",
                "command": ["teams-plugin.exe", "tab", "thiet-lap", "xoa"],
                "timeout_s": 30,
                "inputs": [
                    { "name": "ten", "label": "Nguồn cần xóa", "kind": "choice", "choices": nguon_choices, "default": active.ten }
                ]
            },
            {
                "label": "Làm mới",
                "command": ["teams-plugin.exe", "tab", "thiet-lap"],
                "timeout_s": 60
            }
        ]);
    }
    sections.push(sec_bang);

    json!({
        "view": "sections",
        "sections": sections
    })
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let data_dir = thu_muc_du_lieu()?;
    let mut so_nguon = SoNguon::doc(&data_dir)?;
    let so_tk = SoTaiKhoan::doc(&data_dir)?;

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let gc = chon_tai_khoan(&so_tk)
        .map(|tk| GraphClient::new(CauHinh::tu_moi_truong()?, kho_token(), tk).map_err(|e| e.msg()))
        .transpose()?;

    let mut chon_nhom_id = o_chu(&inputs, "nhom").to_string();
    let mut chon_nguon_ten = stdin
        .get("row")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    let thong_bao: Option<String> = match args {
        [] | ["chon-nhom"] | ["chon-nguon"] => None,
        ["them"] => {
            let gc_ref = gc
                .as_ref()
                .ok_or("Chưa đăng nhập tài khoản nào. Hãy đăng nhập ở tab Tài khoản trước.")?;
            let ten = o_chu(&inputs, "ten");
            let nhom = o_chu(&inputs, "nhom");
            let kenh = o_chu(&inputs, "kenh");
            let list_id = o_chu(&inputs, "danh_sach");
            if nhom.is_empty() || kenh.is_empty() || list_id.is_empty() {
                return Err("Hãy chọn đủ nhóm, kênh và danh sách.".into());
            }
            chon_nhom_id = nhom.to_string();
            let lists = rt
                .block_on(gc_ref.danh_sach_cua_nhom(nhom))
                .map_err(|e| e.msg())?;
            let picked = lists
                .into_iter()
                .find(|l| l.list_id == list_id)
                .ok_or_else(|| {
                    format!("Không tìm thấy danh sách `{list_id}` trong nhóm `{nhom}`.")
                })?;
            so_nguon.them(Nguon {
                ten: ten.to_string(),
                nhom_id: nhom.to_string(),
                kenh_id: kenh.to_string(),
                site_id: picked.site_id,
                list_id: picked.list_id,
                list_url: picked.web_url,
                vai: BTreeMap::new(),
            })?;
            so_nguon.ghi(&data_dir)?;
            chon_nguon_ten = ten.to_string();
            Some(format!("Đã thêm nguồn `{ten}`."))
        }
        ["gan-vai"] => {
            let ten = o_chu(&inputs, "nguon");
            for v in Vai::TAT_CA {
                if let Some(val) = inputs.get(v.ten()).and_then(Value::as_str) {
                    let c = val.trim();
                    so_nguon.gan_vai(ten, v, (!c.is_empty()).then_some(c))?;
                }
            }
            so_nguon.ghi(&data_dir)?;
            chon_nguon_ten = ten.to_string();
            Some(format!("Đã cập nhật vai cột cho `{ten}`."))
        }
        ["doi-ten"] => {
            let cu = o_chu(&inputs, "cu");
            let moi = o_chu(&inputs, "moi");
            so_nguon.doi_ten(cu, moi)?;
            so_nguon.ghi(&data_dir)?;
            chon_nguon_ten = moi.to_string();
            Some(format!("Đã đổi tên nguồn `{cu}` → `{moi}`."))
        }
        ["xoa"] => {
            let ten = o_chu(&inputs, "ten");
            so_nguon.xoa(ten)?;
            so_nguon.ghi(&data_dir)?;
            Some(format!("Đã xóa nguồn `{ten}`."))
        }
        _ => {
            return Err(format!(
                "Lệnh tab thiết lập không hợp lệ: {}",
                args.join(" ")
            ));
        }
    };

    let mut loi_graph: Option<String> = None;
    let mut nhom_ds = Vec::new();
    let mut kenh_ds = Vec::new();
    let mut list_ds = Vec::new();
    let nguon_chon = if !chon_nguon_ten.is_empty() {
        so_nguon.nguon.iter().find(|n| n.ten == chon_nguon_ten)
    } else {
        so_nguon.nguon.first()
    };
    let mut cots = Vec::new();

    if let Some(gc_ref) = &gc {
        match rt.block_on(gc_ref.nhom_cua_toi()) {
            Ok(ds) => nhom_ds = ds,
            Err(e) => loi_graph = Some(format!("Lỗi đọc danh sách nhóm: {}", e.msg())),
        }
        if chon_nhom_id.is_empty()
            && let Some((id, _)) = nhom_ds.first()
        {
            chon_nhom_id = id.clone();
        }
        if !chon_nhom_id.is_empty() {
            kenh_ds = rt
                .block_on(gc_ref.kenh_cua_nhom(&chon_nhom_id))
                .unwrap_or_default();
            list_ds = rt
                .block_on(gc_ref.danh_sach_cua_nhom(&chon_nhom_id))
                .unwrap_or_default();
        }
        if let Some(n) = nguon_chon {
            cots = rt
                .block_on(gc_ref.cot_cua_list(&n.site_id, &n.list_id))
                .unwrap_or_default();
        }
    } else {
        loi_graph = Some("Chưa có tài khoản đăng nhập. Hãy mở tab Tài khoản để đăng nhập.".into());
    }

    Ok(dung_man_hinh(&ViewThietLap {
        so_nguon: &so_nguon,
        nhom_ds: &nhom_ds,
        nhom_chon: &chon_nhom_id,
        kenh_ds: &kenh_ds,
        list_ds: &list_ds,
        nguon_chon,
        cots: &cots,
        thong_bao: thong_bao.as_deref(),
        loi_graph: loi_graph.as_deref(),
    }))
}
