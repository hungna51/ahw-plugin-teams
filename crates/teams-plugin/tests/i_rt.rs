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
    ds.iter()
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
        (5, 5),
        "the five read actions, as blocks and as tools"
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
fn write_tools_are_absent_until_they_exist() {
    let toml: toml::Table = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugin/plugin.toml"
    ))
    .unwrap()
    .parse()
    .unwrap();
    for t in toml["tool"].as_array().unwrap() {
        assert_eq!(t["level"].as_str(), Some("read"), "{}", t["name"]);
    }
}
