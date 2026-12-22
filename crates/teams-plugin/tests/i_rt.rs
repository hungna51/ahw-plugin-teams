//! `plugin/plugin.toml` against the executable: every declared command must be one the executable knows.
//! (I-RT-01 proper, AHW loading the manifest, runs in step 9 with a real AHW.)

use std::process::{Command, Stdio};

fn commands(muc: &str) -> Vec<Vec<String>> {
    let tep = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugin/plugin.toml");
    let toml: toml::Table = std::fs::read_to_string(tep).unwrap().parse().unwrap();
    let ds = toml
        .get(muc)
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    // The input block and the wait block run no command: the listener serves them.
    ds.iter()
        .filter(|b| b.get("command").is_some())
        .map(|b| {
            b["command"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().to_string())
                .collect()
        })
        .collect()
}

#[test]
fn every_block_and_tool_command_is_known_to_the_executable() {
    let (khoi, cong_cu) = (commands("block"), commands("tool"));
    assert_eq!(
        (khoi.len(), cong_cu.len()),
        (8, 9),
        "eight actions as blocks; as tools those plus liet-ke-kenh, which only reads"
    );
    for c in khoi.iter().chain(&cong_cu) {
        assert_eq!(c[0], "teams-plugin.exe");
        // An empty data folder: a known action fails on the missing source, an unknown one on its name.
        let dir = tempfile::tempdir().unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_teams-plugin"))
            .args(&c[1..])
            .env("AHW_TEAMS_DATA", dir.path())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let loi = String::from_utf8_lossy(&out.stderr).to_string()
            + &String::from_utf8_lossy(&out.stdout);
        assert!(loi.contains("Chưa khai nguồn nào"), "{c:?}: {loi}");
    }
}

#[test]
fn the_manifest_declares_the_listener_and_its_two_blocks() {
    let tep = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugin/plugin.toml");
    let toml: toml::Table = std::fs::read_to_string(tep).unwrap().parse().unwrap();
    let nghe: Vec<&str> = toml["listen"]["command"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(nghe, ["teams-plugin.exe", "listen"]);
    let khoi = toml["block"].as_array().unwrap();
    let tim = |kind: &str| {
        khoi.iter()
            .find(|b| b["kind"].as_str() == Some(kind))
            .unwrap_or_else(|| panic!("no {kind}"))
    };
    let nguon = tim("teams_don_moi");
    assert_eq!(nguon["source"].as_bool(), Some(true));
    assert!(nguon.get("inputs").is_none() && nguon.get("command").is_none());
    let cho = tim("teams_cho_phan_hoi");
    assert_eq!(cho["wait"].as_bool(), Some(true));
    assert!(cho.get("command").is_none());
    // AHW keeps these config names for itself; a plugin that declares one does not load.
    for b in [nguon, cho] {
        for khoa in b["config"].as_table().unwrap().keys() {
            let danh_rieng = [
                "command",
                "timeout_s",
                "env",
                "retry",
                "concurrency",
                "max_in_flight",
            ];
            assert!(!danh_rieng.contains(&khoa.as_str()), "{khoa}");
        }
    }
    // The listener ends by itself, with code 0, when its stdin closes.
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_teams-plugin"))
        .arg("listen")
        .env("AHW_TEAMS_DATA", dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn action_blocks_declare_source_and_account_config() {
    let tep = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugin/plugin.toml");
    let toml: toml::Table = std::fs::read_to_string(tep).unwrap().parse().unwrap();
    let hanh_dong: Vec<&toml::Value> = toml["block"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b.get("command").is_some())
        .collect();
    assert_eq!(hanh_dong.len(), 8);
    for b in hanh_dong {
        let kind = b["kind"].as_str().unwrap();
        let cfg = b
            .get("config")
            .and_then(|v| v.as_table())
            .unwrap_or_else(|| panic!("{kind} must declare config"));
        let mut keys: Vec<&str> = cfg.keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["nguon", "tai_khoan"], "{kind}");
        assert_eq!(cfg["nguon"].as_str(), Some(""), "{kind}.nguon");
        assert_eq!(cfg["tai_khoan"].as_str(), Some(""), "{kind}.tai_khoan");
    }
}
