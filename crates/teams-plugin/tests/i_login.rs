//! Sign-in tests I-TK-02 and I-TK-03 from specs/plugin-teams-tests.md.

use crate::support;

use base64::Engine;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Stdio};
use support::{FakeServer, Rig, route};

fn server() -> FakeServer {
    FakeServer::start(vec![
        route(
            "POST /tenant/oauth2/v2.0/token",
            "200 OK",
            json!({"access_token": "ACC", "refresh_token": "SECRET-TOKEN-MOI", "expires_in": 3600}),
        ),
        route(
            "GET /v1.0/me",
            "200 OK",
            json!({"id": "id-moi", "displayName": "Người Mới", "mail": "moi@example.com"}),
        ),
    ])
}

fn login(rig: &Rig, sv: &FakeServer, args: &[&str]) -> Child {
    rig.command()
        .arg("login")
        .args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .env("AHW_TEAMS_NO_BROWSER", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// One query parameter of the sign-in URL the executable prints, percent-decoded.
fn param(url: &str, ten: &str) -> String {
    let gia_tri = url
        .split(['?', '&'])
        .find_map(|p| p.strip_prefix(&format!("{ten}=")))
        .unwrap_or_else(|| panic!("no {ten} in {url}"));
    urlencoding::decode(gia_tri).unwrap().to_string()
}

/// Reads the sign-in URL from the first stderr line.
fn auth_url(child: &mut Child) -> String {
    let mut dong = String::new();
    BufReader::new(child.stderr.as_mut().unwrap())
        .read_line(&mut dong)
        .unwrap();
    dong.split_whitespace()
        .find(|w| w.starts_with("http"))
        .unwrap_or_else(|| panic!("no URL in: {dong}"))
        .to_string()
}

/// Plays the browser coming back from Microsoft.
fn redirect(url: &str, query: &str) -> String {
    let dich = param(url, "redirect_uri");
    let cong = dich.rsplit(':').next().unwrap().trim_end_matches('/');
    let mut s = TcpStream::connect(format!("127.0.0.1:{cong}")).unwrap();
    write!(s, "GET /?{query} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut tra = String::new();
    s.read_to_string(&mut tra).unwrap();
    tra
}

#[test]
fn i_tk_02_browser_sign_in_adds_the_account() {
    let (rig, sv) = (Rig::new(), server());
    let mut child = login(&rig, &sv, &["--label", "Moi"]);
    let url = auth_url(&mut child);

    assert!(
        url.starts_with(&format!("{}/tenant/oauth2/v2.0/authorize?", sv.url)),
        "{url}"
    );
    assert_eq!(param(&url, "client_id"), "client");
    assert_eq!(param(&url, "response_type"), "code");
    assert_eq!(param(&url, "code_challenge_method"), "S256");
    assert_eq!(param(&url, "prompt"), "select_account");
    assert!(param(&url, "redirect_uri").starts_with("http://localhost:"));
    assert!(
        param(&url, "scope")
            .split(' ')
            .any(|s| s == "offline_access")
    );

    let trang = redirect(&url, &format!("code=CODE1&state={}", param(&url, "state")));
    assert!(trang.starts_with("HTTP/1.1 200"), "{trang}");
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let moi = rig.accounts()["tai_khoan"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["nhan"] == "Moi")
        .cloned()
        .expect("account Moi");
    assert_eq!(
        moi,
        json!({"nhan": "Moi", "id": "id-moi", "ten": "Người Mới", "email": "moi@example.com"})
    );
    assert_eq!(rig.json(rig.tokens())["id-moi"], "SECRET-TOKEN-MOI");
    for text in [&out.stdout, &out.stderr] {
        assert!(
            !String::from_utf8_lossy(text).contains("SECRET-TOKEN"),
            "token printed"
        );
    }

    let yc = sv.requests();
    let doi_ma = yc
        .iter()
        .find(|r| r.starts_with("POST /tenant/oauth2/v2.0/token"))
        .expect("token request");
    let than = doi_ma.split("\r\n\r\n").nth(1).unwrap();
    assert_eq!(param(than, "grant_type"), "authorization_code");
    assert_eq!(param(than, "code"), "CODE1");
    assert_eq!(param(than, "redirect_uri"), param(&url, "redirect_uri"));
    let thu = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(Sha256::digest(param(than, "code_verifier")));
    assert_eq!(
        thu,
        param(&url, "code_challenge"),
        "verifier matches the challenge sent to Microsoft"
    );
    let me = yc
        .iter()
        .find(|r| r.starts_with("GET /v1.0/me"))
        .expect("/me request");
    assert!(
        me.to_ascii_lowercase()
            .contains("authorization: bearer acc")
    );
}

#[test]
fn i_tk_02_wrong_state_is_refused() {
    let (rig, sv) = (Rig::new(), server());
    let mut child = login(&rig, &sv, &["--label", "Moi"]);
    let url = auth_url(&mut child);
    redirect(&url, "code=CODE1&state=not-the-state");
    assert!(!child.wait_with_output().unwrap().status.success());
    assert_eq!(rig.labels(), ["AI", "Nguoi"]);
    assert!(sv.requests().is_empty(), "the code is never sent");
}

#[test]
fn i_tk_03_label_in_use_is_refused_before_sign_in() {
    let (rig, sv) = (Rig::new(), server());
    let out = login(&rig, &sv, &["--label", "AI"])
        .wait_with_output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let loi = String::from_utf8_lossy(&out.stderr);
    assert!(loi.contains("`AI`"), "{loi}");
    assert!(!loi.contains("http"), "no sign-in URL is offered");
    assert!(sv.requests().is_empty());
    assert_eq!(rig.labels(), ["AI", "Nguoi"]);
}
