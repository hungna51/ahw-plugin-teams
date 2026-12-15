//! Account tests I-TK-04, 05, 06, 08, 10 from specs/plugin-teams-tests.md.
//! They run the real executable against a file-backed token store in a temp folder.

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TOKEN_AI: &str = "SECRET-TOKEN-AI-7f3a";
const TOKEN_NGUOI: &str = "SECRET-TOKEN-NGUOI-91bc";

struct Rig {
    dir: tempfile::TempDir,
}

impl Rig {
    /// Two signed-in accounts, `AI` (default for both roles) and `Nguoi`.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let rig = Self { dir };
        fs::create_dir_all(rig.data()).unwrap();
        let so = json!({
            "tai_khoan": [
                {"nhan": "AI", "id": "id-ai", "ten": "Tài khoản AI", "email": "ai@example.com"},
                {"nhan": "Nguoi", "id": "id-nguoi", "ten": "Nguyễn Văn A", "email": "a@example.com"},
            ],
            "mac_dinh_workflow": "AI",
            "mac_dinh_ai": "AI",
        });
        fs::write(rig.data().join("accounts.json"), so.to_string()).unwrap();
        fs::write(
            rig.tokens(),
            json!({"id-ai": TOKEN_AI, "id-nguoi": TOKEN_NGUOI}).to_string(),
        )
        .unwrap();
        rig
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn tokens(&self) -> PathBuf {
        self.dir.path().join("tokens.json")
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_teams-plugin"))
            .args(args)
            .env("AHW_TEAMS_DATA", self.data())
            .env("AHW_TEAMS_TOKEN_STORE", self.tokens())
            .env("LOCALAPPDATA", self.dir.path().join("local"))
            .output()
            .unwrap()
    }

    fn json(&self, path: PathBuf) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    fn labels(&self) -> Vec<String> {
        self.json(self.data().join("accounts.json"))["tai_khoan"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["nhan"].as_str().unwrap().to_string())
            .collect()
    }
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
    let so = rig.json(rig.data().join("accounts.json"));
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
