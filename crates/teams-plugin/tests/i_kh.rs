//! Completed-orders warehouse tab tests (`I-GD-07` from `specs/plugin-teams-tests.md`).

use crate::support;

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::process::Stdio;
use support::Rig;

fn run_tab(rig: &Rig, kho_env: &str, args: &[&str], stdin_json: &Value) -> Value {
    let mut cmd = rig.command();
    cmd.args(args)
        .env("AHW_SETTING_KHO_HOAN_THANH", kho_env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_json.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("SECRET-TOKEN"),
        "token leaked in stdout: {stdout}"
    );
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("bad json {e}: {stdout}"))
}

#[test]
fn i_gd_07_warehouse_tab_searches_two_roots_matches_12_and_stays_read_only() {
    let rig = Rig::new();
    let kho1 = rig.dir.path().join("kho1");
    let kho2 = rig.dir.path().join("kho2");
    fs::create_dir_all(&kho1).unwrap();
    fs::create_dir_all(&kho2).unwrap();

    for name in ["AB-10", "AB-120", "CD-15"] {
        let p = kho1.join(name);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("ghi_chu.txt"), name.as_bytes()).unwrap();
    }
    for name in ["EF-12", "GH-99"] {
        let p = kho2.join(name);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("ghi_chu.txt"), name.as_bytes()).unwrap();
    }

    let kho_env = format!("{};{}", kho1.display(), kho2.display());
    let out = run_tab(
        &rig,
        &kho_env,
        &["tab", "kho"],
        &json!({"inputs": {"tim": "12"}}),
    );
    let tbl = out["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .expect("warehouse table");
    let row_cmd = tbl["row_action"]["command"]
        .as_array()
        .expect("row_action command must exist on table");
    let cmd_str: Vec<&str> = row_cmd.iter().filter_map(Value::as_str).collect();
    assert!(
        cmd_str.contains(&"kho") && cmd_str.contains(&"mo"),
        "expected open-folder command in row_action: {cmd_str:?}"
    );

    let rows = tbl["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "only folders containing `12`: {rows:?}");
    let names: Vec<&str> = rows
        .iter()
        .map(|r| r["cells"][0].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"AB-120") && names.contains(&"EF-12"),
        "{names:?}"
    );
    for r in rows {
        let id = r["id"].as_str().expect("row id path for row_action");
        assert!(
            id.contains("12") && std::path::Path::new(id).is_dir(),
            "{id}"
        );
    }

    // Confirm nothing in either warehouse folder was added, altered or removed.
    let count_entries = |dir: &std::path::Path| -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    };
    assert_eq!(count_entries(&kho1), ["AB-10", "AB-120", "CD-15"]);
    assert_eq!(count_entries(&kho2), ["EF-12", "GH-99"]);
    assert_eq!(
        fs::read_to_string(kho1.join("AB-120").join("ghi_chu.txt")).unwrap(),
        "AB-120"
    );
}

fn run_tab_raw(
    rig: &Rig,
    kho_env: &str,
    args: &[&str],
    stdin_json: &Value,
    extra_env: &[(&str, &str)],
) -> std::process::Output {
    let mut cmd = rig.command();
    cmd.args(args)
        .env("AHW_SETTING_KHO_HOAN_THANH", kho_env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin_json.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn i_gd_07b_warehouse_mo_checks_containment_keeps_non_verbatim_path_and_rejects_cli_tim() {
    let rig = Rig::new();
    let kho1 = rig.dir.path().join("kho1");
    let don_dir = kho1.join("AB-120");
    let outside = rig.dir.path().join("outside");
    fs::create_dir_all(&don_dir).unwrap();
    fs::create_dir_all(&outside).unwrap();
    let kho_env = kho1.to_string_lossy().into_owned();
    let log_file = rig.dir.path().join("explorer.log");

    // Positional tim argument must be rejected (stdin-only rule).
    let cli_tim = run_tab_raw(&rig, &kho_env, &["tab", "kho", "12"], &json!({}), &[]);
    assert!(!cli_tim.status.success());

    // Opening a valid order subfolder passes non-verbatim path (no `\\?\`) to Explorer.
    let valid_out = run_tab_raw(
        &rig,
        &kho_env,
        &["tab", "kho", "mo"],
        &json!({"row": don_dir.to_string_lossy()}),
        &[("AHW_TEAMS_EXPLORER_LOG", log_file.to_str().unwrap())],
    );
    assert!(
        valid_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&valid_out.stderr)
    );
    let opened = fs::read_to_string(&log_file).unwrap();
    assert!(
        !opened.starts_with(r"\\?\"),
        "must not pass Windows verbatim prefix to Explorer: {opened}"
    );
    assert_eq!(
        std::path::Path::new(&opened),
        don_dir.as_path(),
        "opened path mismatch"
    );

    // Opening outside folder or root folder itself must be rejected before invoking Explorer.
    let _ = fs::remove_file(&log_file);
    for bad in [outside.as_path(), kho1.as_path()] {
        let out = run_tab_raw(
            &rig,
            &kho_env,
            &["tab", "kho", "mo"],
            &json!({"row": bad.to_string_lossy()}),
            &[("AHW_TEAMS_EXPLORER_LOG", log_file.to_str().unwrap())],
        );
        assert!(
            !out.status.success(),
            "expected containment error for {}",
            bad.display()
        );
        assert!(!log_file.exists(), "must not invoke Explorer on {bad:?}");
    }
}
