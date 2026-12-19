//! Shared rig for the I- tests: a temp data folder, a file token store and a fake Microsoft server.
#![allow(dead_code)]

pub mod hanh_dong;
pub mod nghe;

use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use teams_graph::tai_khoan::TokenStore;

pub const TOKEN_AI: &str = "SECRET-TOKEN-AI-7f3a";
pub const TOKEN_NGUOI: &str = "SECRET-TOKEN-NGUOI-91bc";

pub struct Rig {
    pub dir: tempfile::TempDir,
}

impl Rig {
    /// Two signed-in accounts, `AI` (default for both roles) and `Nguoi`.
    pub fn new() -> Self {
        let rig = Self {
            dir: tempfile::tempdir().unwrap(),
        };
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

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    pub fn tokens(&self) -> PathBuf {
        self.dir.path().join("tokens.json")
    }

    /// The executable with the rig's folders; add arguments and more environment, then run.
    pub fn command(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_teams-plugin"));
        // The tab starts no background sync in tests unless a test removes this.
        c.env("AHW_TEAMS_KHONG_NEN", "1")
            .env("AHW_TEAMS_DATA", self.data())
            .env("AHW_TEAMS_TOKEN_STORE", self.tokens())
            .env("LOCALAPPDATA", self.dir.path().join("local"));
        c
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }

    pub fn json(&self, path: PathBuf) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Makes `nhan` the account of the workflow, which the tabs use (G14 item 2).
    pub fn dat_mac_dinh(&self, nhan: &str) {
        let tep = self.data().join("accounts.json");
        let mut so = self.json(tep.clone());
        so["mac_dinh_workflow"] = json!(nhan);
        fs::write(tep, so.to_string()).unwrap();
    }

    pub fn accounts(&self) -> Value {
        self.json(self.data().join("accounts.json"))
    }

    /// Sources `N1` (all five roles) and `N2` (no difficulty role) on the fake server `url`.
    pub fn seed_sources(&self, url: &str) {
        let vai = json!({"trang_thai": "TT", "han": "HAN", "nguoi_lam": "NL", "nguoi_check": "NC", "do_kho": "DK"});
        let mut vai2 = vai.clone();
        vai2.as_object_mut().unwrap().remove("do_kho");
        let nguon = |ten: &str, vai: &Value| json!({"ten": ten, "nhom_id": "g1", "kenh_id": "k1", "site_id": "s1", "list_id": "l1", "list_url": format!("{url}/sites/A/Lists/B"), "vai": vai});
        fs::write(
            self.data().join("sources.json"),
            json!({"nguon": [nguon("N1", &vai), nguon("N2", &vai2)]}).to_string(),
        )
        .unwrap();
    }

    /// The job workspace a block runs in.
    pub fn workspace(&self) -> PathBuf {
        let ws = self.dir.path().join("ws");
        fs::create_dir_all(&ws).unwrap();
        ws
    }

    pub fn labels(&self) -> Vec<String> {
        self.accounts()["tai_khoan"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["nhan"].as_str().unwrap().to_string())
            .collect()
    }
}

/// One answer of the fake server: the first route whose `METHOD /path-prefix` matches wins.
/// `{URL}` in a body becomes the server's own address.
pub struct Route {
    pub khop: &'static str,
    pub status: &'static str,
    pub body: String,
    pub headers: String,
    /// Answers one request only, then the next matching route takes over.
    pub once: bool,
    /// When set, the request (line, headers or body) must also contain this text.
    pub chua: Option<String>,
}

impl Route {
    pub fn once(mut self) -> Self {
        self.once = true;
        self
    }

    pub fn contains(mut self, chua: &str) -> Self {
        self.chua = Some(chua.to_string());
        self
    }

    pub fn header(mut self, ten: &str, gia_tri: &str) -> Self {
        self.headers += &format!("{ten}: {gia_tri}\r\n");
        self
    }
}

pub fn route(khop: &'static str, status: &'static str, body: Value) -> Route {
    Route {
        khop,
        status,
        body: body.to_string(),
        headers: String::new(),
        once: false,
        chua: None,
    }
}

/// Stands in for login.microsoftonline.com and graph.microsoft.com. Records every request.
pub struct FakeServer {
    pub url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl FakeServer {
    pub fn start(mut routes: Vec<Route>) -> Self {
        let nghe = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", nghe.local_addr().unwrap());
        for r in &mut routes {
            r.body = r.body.replace("{URL}", &url);
        }
        let requests = Arc::new(Mutex::new(Vec::new()));
        let ghi = requests.clone();
        // The thread ends with the test process.
        std::thread::spawn(move || {
            for s in nghe.incoming() {
                let Ok(mut s) = s else { continue };
                let yc = read_request(&mut s);
                let dong_dau = yc.lines().next().unwrap_or("").to_string();
                ghi.lock().unwrap().push(yc.clone());
                let (status, headers, body) = match routes.iter().position(|r| {
                    dong_dau.starts_with(r.khop)
                        && r.chua.as_ref().is_none_or(|c| yc.contains(c.as_str()))
                }) {
                    Some(i) if routes[i].once => {
                        let r = routes.remove(i);
                        (r.status, r.headers, r.body)
                    }
                    Some(i) => (
                        routes[i].status,
                        routes[i].headers.clone(),
                        routes[i].body.clone(),
                    ),
                    None => (
                        "404 Not Found",
                        String::new(),
                        r#"{"error":{"code":"NotFound","message":"no route in the fake server"}}"#
                            .to_string(),
                    ),
                };
                // A route header `X-Delay-Ms: n` makes the fake server slow (and is not sent).
                let (headers, wait) = match headers.split_once("X-Delay-Ms: ") {
                    Some((a, b)) => {
                        let (n, rest) = b.split_once("\r\n").unwrap_or((b, ""));
                        (format!("{a}{rest}"), n.parse().unwrap_or(0))
                    }
                    None => (headers, 0),
                };
                std::thread::sleep(std::time::Duration::from_millis(wait));
                let _ = write!(
                    s,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self { url, requests }
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

/// Token store for tests that call the library in-process.
#[derive(Default)]
pub struct MemStore(pub Mutex<HashMap<String, String>>);

impl MemStore {
    pub fn with(id: &str, token: &str) -> Self {
        let kho = Self::default();
        kho.ghi(id, token).unwrap();
        kho
    }
}

impl TokenStore for MemStore {
    fn doc(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn ghi(&self, id: &str, token: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(id.into(), token.into());
        Ok(())
    }
    fn xoa(&self, id: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

fn read_request(s: &mut impl Read) -> String {
    let mut yc = Vec::new();
    let mut dem = [0u8; 8192];
    loop {
        let n = s.read(&mut dem).unwrap_or(0);
        yc.extend_from_slice(&dem[..n]);
        let chu = String::from_utf8_lossy(&yc);
        if let Some(dau) = chu.find("\r\n\r\n") {
            let dai: usize = chu
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse().unwrap_or(0))
                })
                .unwrap_or(0);
            if yc.len() >= dau + 4 + dai {
                break;
            }
        }
        if n == 0 {
            break;
        }
    }
    String::from_utf8_lossy(&yc).to_string()
}
