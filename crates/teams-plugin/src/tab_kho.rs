//! Completed-orders warehouse tab (`tab kho`, P18, specs/plugin-teams.md GD7):
//! strictly read-only listing and search of order folders across configured warehouse paths,
//! with a row action opening the chosen folder in Explorer.

use serde_json::{Map, Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use teams_graph::parse_graph::bo_dau;

const MAX_HIEN: usize = 500;

struct MucKho {
    ten: String,
    kho: String,
    duong_dan: PathBuf,
}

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

fn goc_kho() -> Vec<PathBuf> {
    std::env::var("AHW_SETTING_KHO_HOAN_THANH")
        .unwrap_or_default()
        .split([';', '\n', '\r'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

fn quet_kho(gocs: &[PathBuf]) -> (Vec<MucKho>, Vec<String>) {
    let mut muc = Vec::new();
    let mut thieu = Vec::new();
    for goc in gocs {
        if !goc.is_dir() {
            thieu.push(goc.to_string_lossy().into_owned());
            continue;
        }
        let Ok(entries) = std::fs::read_dir(goc) else {
            thieu.push(goc.to_string_lossy().into_owned());
            continue;
        };
        let kho_str = goc.to_string_lossy().into_owned();
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let ten = e.file_name().to_string_lossy().into_owned();
                muc.push(MucKho {
                    ten,
                    kho: kho_str.clone(),
                    duong_dan: p,
                });
            }
        }
    }
    muc.sort_by_key(|a| a.ten.to_lowercase());
    (muc, thieu)
}

fn thu_muc_hop_le(muc: &Path, gocs: &[PathBuf]) -> Result<PathBuf, String> {
    let target = muc
        .canonicalize()
        .map_err(|e| format!("Không tìm thấy thư mục `{}`: {e}", muc.display()))?;
    if !target.is_dir() {
        return Err(format!("Không phải thư mục: `{}`", target.display()));
    }
    for g in gocs {
        if let Ok(gc) = g.canonicalize()
            && target.starts_with(&gc)
            && target != gc
        {
            return Ok(target);
        }
    }
    Err("Thư mục không nằm trong kho hoàn thành đã khai trong cài đặt.".into())
}

fn mo_explorer(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("explorer.exe");
        c.arg(path);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Không mở được Explorer: {e}"))?;
    Ok(())
}

pub fn chay(args: &[&str]) -> Result<Value, String> {
    let stdin = doc_stdin()?;
    let inputs = lay_inputs(&stdin);
    let gocs = goc_kho();

    let mut thong_bao: Option<String> = None;
    let f_tim = match args {
        [] => o_chu(&inputs, "tim").to_string(),
        ["mo"] => {
            let target_str = stdin
                .get("row")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    let s = o_chu(&inputs, "thu_muc");
                    (!s.is_empty()).then_some(s)
                })
                .ok_or("Chưa chọn thư mục cần mở.")?;
            let checked = thu_muc_hop_le(Path::new(target_str), &gocs)?;
            mo_explorer(&checked)?;
            thong_bao = Some(format!("Đã mở thư mục `{}`.", checked.display()));
            o_chu(&inputs, "tim").to_string()
        }
        [tim_arg] => (*tim_arg).to_string(),
        _ => return Err("usage: teams-plugin tab kho [mo]".into()),
    };

    if gocs.is_empty() {
        return Ok(json!({
            "view": "text",
            "text": "Chưa khai thư mục kho hoàn thành trong cài đặt plugin (`kho_hoan_thanh`)."
        }));
    }

    let (ds, thieu) = quet_kho(&gocs);
    let tim_norm = bo_dau(&f_tim);
    let khop: Vec<&MucKho> = ds
        .iter()
        .filter(|m| tim_norm.is_empty() || bo_dau(&m.ten).contains(&tim_norm))
        .collect();
    let tong = khop.len();
    let rows: Vec<Value> = khop
        .iter()
        .take(MAX_HIEN)
        .map(|m| {
            let p = m.duong_dan.to_string_lossy().into_owned();
            json!({
                "id": p,
                "cells": [m.ten, m.kho, p]
            })
        })
        .collect();

    let mut tom_tat = if tong > MAX_HIEN {
        format!(
            "Có {tong} thư mục khớp, đang hiện {MAX_HIEN} thư mục đầu. Hãy nhập mã tìm để thu gọn."
        )
    } else {
        format!("Có {tong} thư mục đơn khớp (bấm dòng để mở trong Explorer · chỉ đọc).")
    };
    if !thieu.is_empty() {
        tom_tat.push_str(&format!(
            "\nKhông đọc được thư mục kho: {}",
            thieu.join(", ")
        ));
    }
    if let Some(tb) = thong_bao {
        tom_tat.push('\n');
        tom_tat.push_str(&tb);
    }

    Ok(json!({
        "view": "sections",
        "sections": [
            {
                "title": "Tìm trong kho hoàn thành",
                "view": "text",
                "text": tom_tat,
                "actions": [
                    {
                        "label": "Tìm",
                        "command": ["teams-plugin.exe", "tab", "kho"],
                        "timeout_s": 30,
                        "inputs": [
                            { "name": "tim", "label": "Tìm mã đơn", "kind": "text", "default": f_tim }
                        ]
                    },
                    {
                        "label": "Làm mới",
                        "command": ["teams-plugin.exe", "tab", "kho"],
                        "timeout_s": 30
                    }
                ]
            },
            {
                "title": "Thư mục đơn",
                "view": "table",
                "columns": ["Mã / Thư mục", "Kho", "Đường dẫn"],
                "rows": rows,
                "row_action": {
                    "command": ["teams-plugin.exe", "tab", "kho", "mo"],
                    "timeout_s": 30
                }
            }
        ]
    }))
}
