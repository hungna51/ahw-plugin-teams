//! Context-menu actions for order folders in the AHW Files dock (`[[file_menu]]`).
//!
//! Reads `{ "path", "is_dir", "name", "action" }` from stdin and prints
//! `{ "message": "..." }` on stdout on success.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileMenuInput {
    path: PathBuf,
    is_dir: bool,
    name: String,
    action: String,
}

fn parse_input(raw: &str, action_arg: &str) -> Result<FileMenuInput, String> {
    let val: Value =
        serde_json::from_str(raw).map_err(|e| format!("Dữ liệu đầu vào không phải JSON: {e}"))?;
    let path_str = val
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Thiếu đường dẫn thư mục (`path`).".to_owned())?;
    let path = PathBuf::from(path_str);
    let is_dir = val
        .get("is_dir")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| path.is_dir());
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    let action = val
        .get("action")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(action_arg)
        .to_owned();
    Ok(FileMenuInput {
        path,
        is_dir,
        name,
        action,
    })
}

pub fn chay(action: &str) -> Result<Value, String> {
    let mut raw = String::new();
    std::io::stdin()
        .read_to_string(&mut raw)
        .map_err(|e| format!("Không đọc được stdin: {e}"))?;
    let input = parse_input(&raw, action)?;
    if !input.is_dir || !input.path.is_dir() {
        return Err(format!(
            "Chức năng này chỉ áp dụng cho thư mục đơn: {}",
            input.path.display()
        ));
    }
    let message = match action {
        "lam-cap" => chay_ohta_tool("ohta_cap", &input, "Làm CAP")?,
        "xuat-csv" => chay_ohta_tool("ohta_cap_csv", &input, "Xuất CSV")?,
        "gui-check" => tom_tat_gui_teams(&input, "Gửi check")?,
        "gui-hoan-thanh" => tom_tat_gui_teams(&input, "Gửi hoàn thành")?,
        other => return Err(format!("Không rõ hành động menu file `{other}`.")),
    };
    Ok(json!({ "message": message }))
}

/// Finds `ohta-plugin.exe` (or `ohta-plugin`) from env, sibling plugin folders, or PATH.
fn find_ohta_plugin() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("AHW_OHTA_PLUGIN") {
        let p = PathBuf::from(explicit.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    let exe_name = if cfg!(windows) {
        "ohta-plugin.exe"
    } else {
        "ohta-plugin"
    };
    if let Ok(current) = std::env::current_exe()
        && let Some(plugin_dir) = current.parent()
        && let Some(plugins_root) = plugin_dir.parent()
        && let Ok(entries) = std::fs::read_dir(plugins_root)
    {
        for entry in entries.flatten() {
            let candidate = entry.path().join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn chay_ohta_tool(tool: &str, input: &FileMenuInput, label: &str) -> Result<String, String> {
    let Some(exe) = find_ohta_plugin() else {
        return Err(format!(
            "{label}: chưa tìm thấy plugin ahw-ohta-skill (ohta-plugin.exe). Hãy cài plugin Làm đơn OHTA hoặc đặt biến AHW_OHTA_PLUGIN."
        ));
    };
    let mut cmd = Command::new(&exe);
    cmd.args(["tool", tool])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("{label}: không chạy được `{}`: {e}", exe.display()))?;
    let payload = json!({
        "thu_muc_don": input.path.to_string_lossy(),
        "ma_don": input.name,
    });
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.to_string().as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("{label}: lỗi chờ kết quả: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    if !out.status.success() {
        let detail = serde_json::from_str::<Value>(&stdout)
            .ok()
            .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
            .or_else(|| (!stderr.is_empty()).then_some(stderr))
            .unwrap_or_else(|| format!("exit {}", out.status));
        return Err(format!("{label} ({}): {detail}", input.name));
    }
    let summary = serde_json::from_str::<Value>(&stdout)
        .ok()
        .and_then(|v| {
            v.get("result")
                .and_then(|r| r.get("message").or_else(|| r.get("thong_bao")))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| format!("{label} xong cho đơn {}", input.name));
    Ok(summary)
}

fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .count()
}

fn tom_tat_gui_teams(input: &FileMenuInput, label: &str) -> Result<String, String> {
    let files = count_files(&input.path);
    Ok(format!(
        "{label} đơn {} ({files} tệp). Hãy mở tab Đơn để chọn tài khoản và xác nhận gửi.",
        input.name
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_input_extracts_path_name_and_dir_flag() {
        let raw =
            r#"{"path":"D:\\don\\132094","is_dir":true,"name":"132094","action":"gui-check"}"#;
        let parsed = parse_input(raw, "fallback").unwrap();
        assert_eq!(parsed.name, "132094");
        assert!(parsed.is_dir);
        assert_eq!(parsed.action, "gui-check");
    }

    #[test]
    fn parse_input_rejects_missing_path() {
        assert!(parse_input(r#"{"is_dir":true}"#, "gui-check").is_err());
    }
}
