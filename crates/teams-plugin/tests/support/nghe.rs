//! Rig for the `listen` tests: the process with piped stdin and stdout, on a fast clock.

use super::hanh_dong::{COT, raw, token_ok};
use super::{FakeServer, Rig, Route, route};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// One "second" of the listener's cycles lasts this long in the tests.
pub const GIAY_MS: u64 = 20;

pub fn giay(n: u64) -> Duration {
    Duration::from_millis(GIAY_MS * n)
}

pub struct Nghe {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Arc<Mutex<Vec<Value>>>,
    stderr: Arc<Mutex<String>>,
}

impl Nghe {
    /// Starts `teams-plugin listen`; `graph` is where it sends Graph requests.
    pub fn start_at(rig: &Rig, login: &str, graph: &str, giay_ms: u64) -> Self {
        let mut c = rig.command();
        c.arg("listen")
            .env("AHW_SETTING_TENANT_ID", "tenant")
            .env("AHW_SETTING_CLIENT_ID", "client")
            .env("AHW_TEAMS_LOGIN_URL", login)
            .env("AHW_TEAMS_GRAPH_URL", graph)
            .env("AHW_TEAMS_GIAY_MS", giay_ms.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c.spawn().unwrap();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let (ghi, ra) = (lines.clone(), child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for l in BufReader::new(ra).lines().map_while(Result::ok) {
                assert!(!l.contains("SECRET-TOKEN"), "token printed by listen");
                ghi.lock()
                    .unwrap()
                    .push(serde_json::from_str(&l).expect("listen prints JSON lines"));
            }
        });
        let stderr = Arc::new(Mutex::new(String::new()));
        let (ghi, mut loi) = (stderr.clone(), child.stderr.take().unwrap());
        std::thread::spawn(move || {
            let mut dem = [0u8; 4096];
            while let Ok(n) = loi.read(&mut dem) {
                if n == 0 {
                    break;
                }
                ghi.lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&dem[..n]));
            }
        });
        Self {
            stdin: child.stdin.take(),
            child,
            lines,
            stderr,
        }
    }

    pub fn start(rig: &Rig, sv: &FakeServer) -> Self {
        Self::start_at(rig, &sv.url, &sv.url, GIAY_MS)
    }

    pub fn send(&mut self, dong: Value) {
        let vao = self.stdin.as_mut().expect("stdin is open");
        writeln!(vao, "{dong}").and_then(|()| vao.flush()).unwrap();
    }

    /// `blocks`, then `ready`, as AHW sends them at a start with no parked job.
    pub fn blocks(&mut self, khoi: Value) {
        self.send(json!({ "blocks": khoi }));
        self.send(json!({ "ready": true }));
    }

    pub fn lines(&self) -> Vec<Value> {
        self.lines.lock().unwrap().clone()
    }

    /// The lines of type `loai` printed so far, without the wrapper.
    pub fn of(&self, loai: &str) -> Vec<Value> {
        self.lines()
            .iter()
            .filter_map(|l| l.get(loai).cloned())
            .collect()
    }

    pub fn stderr(&self) -> String {
        assert!(
            !self.stderr.lock().unwrap().contains("SECRET-TOKEN"),
            "token in stderr"
        );
        self.stderr.lock().unwrap().clone()
    }

    pub fn alive(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// Closes stdin and waits for the process; `true` when it left with code 0.
    pub fn stop(mut self) -> bool {
        self.stdin = None;
        self.child.wait().unwrap().success()
    }

    /// Waits for the process to end by itself; its exit code.
    pub fn exit_code(&mut self) -> Option<i32> {
        let het = Instant::now() + Duration::from_secs(10);
        while Instant::now() < het {
            if let Some(ma) = self.child.try_wait().unwrap() {
                return ma.code();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("listen did not exit: {}", self.stderr());
    }
}

impl Drop for Nghe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn wait_until(what: &str, mut xong: impl FnMut() -> bool) {
    let het = Instant::now() + Duration::from_secs(10);
    while !xong() {
        assert!(Instant::now() < het, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How many requests the server got whose first line starts with `dau`.
pub fn count(sv: &FakeServer, dau: &str) -> usize {
    sv.requests().iter().filter(|r| r.starts_with(dau)).count()
}

pub const DELTA: &str = "GET /v1.0/sites/s1/lists/l1/items/delta";

/// An order of the list: status `tt`, difficulty `dk`.
pub fn don(id: u32, tt: &str, dk: u32) -> Value {
    json!({"id": id.to_string(), "eTag": format!("e{id}"), "webUrl": "", "fields": {"Title": format!("AB-{id}"), "TT": tt, "DK": dk}})
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The answers of consecutive delta rounds: round 0 is the whole list, round `n` is asked with
/// the link round `n - 1` gave. After the last round every round is empty.
pub fn delta_rounds(luot: Vec<Vec<Value>>) -> Vec<Route> {
    let so = luot.len();
    let link = |n: usize| format!("{{URL}}/v1.0/sites/s1/lists/l1/items/delta?token=t{n}");
    let mut routes = vec![route(
        leak(format!("{DELTA}?token=t{so}")),
        "200 OK",
        json!({"value": [], "@odata.deltaLink": link(so)}),
    )];
    for (n, don) in luot.into_iter().enumerate().rev() {
        let khop = if n == 0 {
            DELTA.to_string()
        } else {
            format!("{DELTA}?token=t{n}")
        };
        let than = json!({"value": don, "@odata.deltaLink": link(n + 1)});
        // The whole-list route also matches every link, so it goes last.
        if n == 0 {
            routes.push(route(leak(khop), "200 OK", than));
        } else {
            routes.insert(0, route(leak(khop), "200 OK", than));
        }
    }
    routes
}

/// Token, columns and the site lists: what every delta round with orders needs besides itself.
pub fn nen() -> Vec<Route> {
    vec![
        token_ok(),
        raw("GET /v1.0/sites/s1/lists/l1/columns", COT),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}]}),
        ),
    ]
}

pub fn server(mut routes: Vec<Route>) -> (Rig, FakeServer) {
    let mut tat_ca = nen();
    tat_ca.append(&mut routes);
    let (rig, sv) = (Rig::new(), FakeServer::start(tat_ca));
    rig.seed_sources(&sv.url);
    (rig, sv)
}

/// An input block `n1` on source `N1`: status A or B, difficulty 1, a 15-second cycle.
pub fn khoi_nguon() -> Value {
    json!([{ "id": "n1", "kind": "teams_don_moi", "config": {
        "nguon": "N1", "tai_khoan": "", "tu_nhan": true, "trang_thai": "A, B", "nguoi_lam": "",
        "nguoi_check": "", "do_kho": "1", "chu_ky_giay": 15 } }])
}
