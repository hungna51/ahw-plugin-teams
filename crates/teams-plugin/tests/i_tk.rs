//! Account tests I-TK-04, 05, 06, 08, 10 from specs/plugin-teams-tests.md.
//! They run the real executable against a file-backed token store in a temp folder.

use crate::support;

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use support::{Rig, TOKEN_AI};

fn run_tab(rig: &Rig, args: &[&str], stdin_json: &Value) -> std::process::Output {
    let mut cmd = rig.command();
    cmd.args(args)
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
    for text in [&out.stdout, &out.stderr] {
        let s = String::from_utf8_lossy(text);
        assert!(!s.contains("SECRET-TOKEN"), "token leaked: {s}");
    }
    out
}

fn tab_json(rig: &Rig, args: &[&str], stdin_json: &Value) -> Value {
    let out = run_tab(rig, args, stdin_json);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("bad json {e}: {s}"))
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, out)
        } else {
            out.push(p)
        }
    }
}

#[test]
fn i_tk_04_sign_out_one_account_keeps_the_other() {
    let rig = Rig::new();
    let out = rig.run(&["tab", "tai-khoan", "dang-xuat", "Nguoi"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tokens = rig.json(rig.tokens());
    assert!(tokens.get("id-nguoi").is_none());
    assert_eq!(tokens["id-ai"], TOKEN_AI);
    assert_eq!(rig.labels(), ["AI"]);
}

#[test]
fn i_tk_05_token_never_leaves_the_store() {
    let rig = Rig::new();
    let commands: [&[&str]; 6] = [
        &["tab", "tai-khoan", "mac-dinh", "workflow", "Nguoi"],
        &["tab", "tai-khoan", "mac-dinh", "workflow", "Khong"],
        &["tab", "tai-khoan", "dang-xuat", "Khong"],
        &["tab", "tai-khoan", "dang-xuat", "Nguoi"],
        &["tab", "tai-khoan", "khong-co-lenh"],
        &["tab", "tai-khoan", "dang-xuat-tat-ca"],
    ];
    for c in commands {
        let out = rig.run(c);
        for text in [&out.stdout, &out.stderr] {
            let text = String::from_utf8_lossy(text);
            assert!(
                !text.contains("SECRET-TOKEN"),
                "{c:?} printed a token: {text}"
            );
        }
    }
    let stdin_cmds: [(&[&str], Value); 5] = [
        (
            &["tab", "tai-khoan", "them"],
            json!({"inputs": {"nhan": "AI"}}),
        ),
        (
            &["tab", "tai-khoan", "them"],
            json!({"inputs": {"nhan": "Moi"}}),
        ),
        (
            &["tab", "tai-khoan", "doi-nhan"],
            json!({"inputs": {"cu": "Nguoi", "moi": "Hung", "xac_nhan": "Chưa xác nhận"}}),
        ),
        (
            &["tab", "tai-khoan", "doi-nhan"],
            json!({"inputs": {"cu": "Nguoi", "moi": "Hung", "xac_nhan": "Đồng ý đổi"}}),
        ),
        (
            &["tab", "tai-khoan", "dang-nhap-lai"],
            json!({"inputs": {"nhan": "AI"}}),
        ),
    ];
    for (c, stdin_val) in stdin_cmds {
        run_tab(&rig, c, &stdin_val);
    }
    let mut files = Vec::new();
    files_under(rig.dir.path(), &mut files);
    for f in files.iter().filter(|f| **f != rig.tokens()) {
        assert!(
            !fs::read_to_string(f)
                .unwrap_or_default()
                .contains("SECRET-TOKEN"),
            "token found in {f:?}"
        );
    }
}

#[test]
fn i_tk_06_ohta_teams_token_file_is_left_alone() {
    let rig = Rig::new();
    let cu = rig.dir.path().join("local").join("OHTA_TOOL").join("teams");
    fs::create_dir_all(&cu).unwrap();
    let token_bin = cu.join("token.bin");
    fs::write(&token_bin, b"other app's token").unwrap();
    let truoc = fs::metadata(&token_bin).unwrap().modified().unwrap();

    rig.run(&["tab", "tai-khoan", "mac-dinh", "ai", "Nguoi"]);
    rig.run(&["tab", "tai-khoan", "dang-xuat-tat-ca"]);

    assert_eq!(fs::read(&token_bin).unwrap(), b"other app's token");
    assert_eq!(fs::metadata(&token_bin).unwrap().modified().unwrap(), truoc);
}

#[test]
fn i_tk_08_sign_out_all() {
    let rig = Rig::new();
    let out = rig.run(&["tab", "tai-khoan", "dang-xuat-tat-ca"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(rig.json(rig.tokens()), json!({}));
    assert!(rig.labels().is_empty());
}

#[test]
fn i_tk_10_signing_out_the_default_account_clears_the_default() {
    let rig = Rig::new();
    assert!(
        rig.run(&["tab", "tai-khoan", "mac-dinh", "workflow", "Nguoi"])
            .status
            .success()
    );
    assert!(
        rig.run(&["tab", "tai-khoan", "dang-xuat", "AI"])
            .status
            .success()
    );
    let so = rig.accounts();
    assert_eq!(
        so["mac_dinh_ai"],
        Value::Null,
        "AI was the default AI account"
    );
    assert_eq!(
        so["mac_dinh_workflow"], "Nguoi",
        "the other default is kept"
    );
}

#[test]
fn i_tk_01_accounts_tab_lists_two_accounts_with_valid_and_broken_token_status() {
    let rig = Rig::new();
    let mut tokens = rig.json(rig.tokens());
    tokens.as_object_mut().unwrap().remove("id-nguoi");
    fs::write(rig.tokens(), tokens.to_string()).unwrap();

    let screen = tab_json(&rig, &["tab", "tai-khoan"], &json!({}));
    let tbl = screen["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .expect("accounts table");
    let rows = tbl["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{rows:?}");
    let row_ai = rows.iter().find(|r| r[0] == "AI").expect("AI row");
    let row_ng = rows.iter().find(|r| r[0] == "Nguoi").expect("Nguoi row");
    assert_eq!(row_ai[1], "Tài khoản AI");
    assert_eq!(row_ng[1], "Nguyễn Văn A");
    assert_eq!(row_ai[2], "ai@example.com");
    assert_eq!(row_ng[2], "a@example.com");
    assert!(
        row_ai[3]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("đăng nhập")
            && !row_ai[3].as_str().unwrap().to_lowercase().contains("lại"),
        "expected signed-in status for AI: {row_ai:?}"
    );
    assert!(
        row_ng[3].as_str().unwrap().contains("lại"),
        "expected re-sign-in status for Nguoi: {row_ng:?}"
    );
}

#[test]
fn i_tk_07_default_selectors_have_label_choices_save_valid_and_reject_unknown_label() {
    let rig = Rig::new();
    let screen = tab_json(&rig, &["tab", "tai-khoan"], &json!({}));
    let actions: Vec<&Value> = screen["sections"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["actions"].as_array())
        .flatten()
        .collect();
    let wf_act = actions
        .iter()
        .find(|a| a["label"].as_str().unwrap().contains("workflow"))
        .expect("workflow default action");
    let ai_act = actions
        .iter()
        .find(|a| a["label"].as_str().unwrap().contains("AI"))
        .expect("AI default action");
    for act in [wf_act, ai_act] {
        let choices: Vec<&str> = act["inputs"][0]["choices"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(choices, ["AI", "Nguoi"], "{choices:?}");
    }

    let ok = run_tab(
        &rig,
        &["tab", "tai-khoan", "mac-dinh", "workflow"],
        &json!({"inputs": {"nhan": "Nguoi"}}),
    );
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(rig.accounts()["mac_dinh_workflow"], "Nguoi");

    let bad = run_tab(
        &rig,
        &["tab", "tai-khoan", "mac-dinh", "workflow"],
        &json!({"inputs": {"nhan": "KhongCo"}}),
    );
    assert!(!bad.status.success());
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(
        err.contains("AI") && err.contains("Nguoi"),
        "WF1 must list available labels: {err}"
    );
}

#[test]
fn i_tk_09_rename_label_warns_before_confirm_and_switches_after_confirm() {
    let rig = Rig::new();
    let warn_screen = tab_json(
        &rig,
        &["tab", "tai-khoan", "doi-nhan"],
        &json!({"inputs": {"cu": "Nguoi", "moi": "Hung", "xac_nhan": "Chưa xác nhận"}}),
    );
    let warn_text = warn_screen.to_string();
    assert!(
        warn_text.contains("lỗi")
            || warn_text.contains("cảnh báo")
            || warn_text.contains("Cảnh báo"),
        "expected warning when not confirmed: {warn_text}"
    );
    assert_eq!(rig.labels(), ["AI", "Nguoi"], "must not rename unconfirmed");

    let ok_screen = tab_json(
        &rig,
        &["tab", "tai-khoan", "doi-nhan"],
        &json!({"inputs": {"cu": "Nguoi", "moi": "Hung", "xac_nhan": "Đồng ý đổi"}}),
    );
    assert!(ok_screen.to_string().contains("Hung"));
    assert_eq!(rig.labels(), ["AI", "Hung"]);

    let old_err = run_tab(
        &rig,
        &["tab", "tai-khoan", "mac-dinh", "workflow", "Nguoi"],
        &json!({}),
    );
    assert!(!old_err.status.success());
    let err = String::from_utf8_lossy(&old_err.stderr);
    assert!(
        err.contains("Hung") && err.contains("Nguoi"),
        "WF1 after rename must name old & new labels: {err}"
    );

    let use_new = run_tab(
        &rig,
        &["tab", "tai-khoan", "mac-dinh", "workflow"],
        &json!({"inputs": {"nhan": "Hung"}}),
    );
    assert!(
        use_new.status.success(),
        "{}",
        String::from_utf8_lossy(&use_new.stderr)
    );
    assert_eq!(rig.accounts()["mac_dinh_workflow"], "Hung");
}

/// Tests that call the exchange in their own process have the real `LOCALAPPDATA`, so a refusal of
/// a fake server must not reach the log the PO reads.
#[test]
fn i_tk_01a_a_fake_server_refusal_is_not_logged() {
    let sv = support::FakeServer::start(vec![support::route(
        "POST /tenant/oauth2/v2.0/token",
        "400 Bad Request",
        json!({"error": "invalid_grant", "error_description": "revoked"}),
    )]);
    let rig = Rig::new();
    let dir = rig.data().parent().unwrap().join("local/ahw-plugin-teams");
    fs::create_dir_all(&dir).unwrap();
    let out = rig
        .command()
        .args(["tab", "tai-khoan"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!sv.requests().is_empty(), "{out:?}");
    assert!(!dir.join("dang-nhap-loi.log").exists());
}

#[test]
fn i_tk_01b_revoked_refresh_token_shows_relogin_status_and_action() {
    let sv = support::FakeServer::start(vec![support::route(
        "POST /tenant/oauth2/v2.0/token",
        "400 Bad Request",
        json!({"error": "invalid_grant", "error_description": "revoked"}),
    )]);
    let rig = Rig::new();
    let mut cmd = rig.command();
    cmd.args(["tab", "tai-khoan"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"{}").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let screen: Value = serde_json::from_slice(&out.stdout).unwrap();
    let tbl = screen["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["view"] == "table")
        .unwrap();
    for row in tbl["rows"].as_array().unwrap() {
        assert!(
            row[3].as_str().unwrap().contains("Cần đăng nhập lại"),
            "revoked token must not stay signed-in: {row:?}"
        );
    }
    let actions = tbl["actions"].as_array().unwrap();
    assert!(
        actions.iter().any(|a| a["label"] == "Đăng nhập lại"),
        "expected relogin action: {actions:?}"
    );
}

#[test]
fn i_tk_03_them_validates_config_duplicates_and_returns_without_pipe_hang() {
    let rig = Rig::new();
    let dup = run_tab(
        &rig,
        &["tab", "tai-khoan", "them"],
        &json!({"inputs": {"nhan": "AI"}}),
    );
    assert!(!dup.status.success());
    assert!(String::from_utf8_lossy(&dup.stderr).contains("đã được dùng"));

    let no_cfg = run_tab(
        &rig,
        &["tab", "tai-khoan", "them"],
        &json!({"inputs": {"nhan": "Moi"}}),
    );
    assert!(!no_cfg.status.success());
    assert!(String::from_utf8_lossy(&no_cfg.stderr).contains("tenant_id"));

    let sv_auth = support::FakeServer::start(vec![support::route(
        "POST /tenant/oauth2/v2.0/token",
        "200 OK",
        json!({"access_token": "ACC", "refresh_token": "R2", "expires_in": 3600}),
    )]);
    // The sign-in gives up after this long. A command held by its pipes answers only then; one
    // that is merely slow (it starts PowerShell: 10 s seen on a busy CI machine) answers sooner.
    let sign_in = std::time::Duration::from_secs(20);
    let started = std::time::Instant::now();
    let mut cmd = rig.command();
    cmd.args(["tab", "tai-khoan", "them"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv_auth.url)
        .env("AHW_TEAMS_NO_BROWSER", "1")
        .env(
            "AHW_TEAMS_LOGIN_TIMEOUT_MS",
            sign_in.as_millis().to_string(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"inputs":{"nhan":"Moi"}}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let elapsed = started.elapsed();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        elapsed < sign_in,
        "them blocked on login pipe inheritance ({elapsed:?})"
    );
    let screen: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(screen.to_string().contains("Đã mở trình duyệt"));
}

#[test]
fn i_tk_ai_the_ai_account_is_told_without_any_network() {
    let rig = Rig::new();
    let out = tab_json(&rig, &["tab", "tai-khoan", "ai"], &json!({}));
    assert_eq!(out, json!({"tai_khoan": "AI", "mot_lan": true}));
}
