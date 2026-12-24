//! Token refresh against a one-shot fake token endpoint, and the real-store chunking probe.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use teams_graph::tai_khoan::{KhoKeyring, LoiToken, TokenStore, UngDung, doi_token};

#[derive(Default)]
struct KhoNho(RefCell<HashMap<String, String>>);

impl TokenStore for KhoNho {
    fn doc(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.0.borrow().get(id).cloned())
    }
    fn ghi(&self, id: &str, token: &str) -> Result<(), String> {
        self.0.borrow_mut().insert(id.into(), token.into());
        Ok(())
    }
    fn xoa(&self, id: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(id);
        Ok(())
    }
}

/// Answers one HTTP request with `status` and `body`; returns the base URL and the request text.
fn may_chu(status: &'static str, body: &'static str) -> (String, std::thread::JoinHandle<String>) {
    let nghe = TcpListener::bind("127.0.0.1:0").unwrap();
    let goc = format!("http://{}", nghe.local_addr().unwrap());
    let luong = std::thread::spawn(move || {
        let (mut s, _) = nghe.accept().unwrap();
        let mut yc = Vec::new();
        let mut dem = [0u8; 4096];
        // Headers, then as many body bytes as Content-Length says.
        loop {
            let n = s.read(&mut dem).unwrap();
            yc.extend_from_slice(&dem[..n]);
            let chu = String::from_utf8_lossy(&yc).to_string();
            if let Some(dau) = chu.find("\r\n\r\n") {
                let dai: usize = chu
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap())
                    })
                    .unwrap_or(0);
                if yc.len() >= dau + 4 + dai || n == 0 {
                    break;
                }
            }
        }
        write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        String::from_utf8_lossy(&yc).to_string()
    });
    (goc, luong)
}

async fn doi(goc: &str, kho: &KhoNho) -> Result<String, LoiToken> {
    let ung_dung = UngDung {
        goc,
        tenant_id: "tenant",
        client_id: "client",
    };
    doi_token(
        &reqwest::Client::new(),
        &ung_dung,
        "offline_access",
        kho,
        "id-ai",
    )
    .await
    .map(|t| t.access)
}

#[tokio::test]
async fn refresh_returns_access_token_and_stores_the_new_refresh_token() {
    let (goc, luong) = may_chu(
        "200 OK",
        r#"{"access_token":"ACC","refresh_token":"NEW","expires_in":3600}"#,
    );
    let kho = KhoNho::default();
    kho.ghi("id-ai", "OLD").unwrap();
    assert_eq!(doi(&goc, &kho).await, Ok("ACC".to_string()));
    assert_eq!(kho.doc("id-ai").unwrap().as_deref(), Some("NEW"));
    let yc = luong.join().unwrap();
    assert!(yc.starts_with("POST /tenant/oauth2/v2.0/token "), "{yc}");
    assert!(
        yc.contains("grant_type=refresh_token")
            && yc.contains("refresh_token=OLD")
            && yc.contains("client_id=client")
    );
}

#[tokio::test]
async fn rejected_refresh_token_means_sign_in_again() {
    let (goc, _luong) = may_chu(
        "400 Bad Request",
        r#"{"error":"invalid_grant","error_description":"expired"}"#,
    );
    let kho = KhoNho::default();
    kho.ghi("id-ai", "OLD").unwrap();
    assert_eq!(doi(&goc, &kho).await, Err(LoiToken::CanDangNhapLai));
    assert_eq!(
        kho.doc("id-ai").unwrap().as_deref(),
        Some("OLD"),
        "the stored token is not touched"
    );
}

#[tokio::test]
async fn no_stored_token_means_sign_in_again() {
    assert_eq!(
        doi("http://127.0.0.1:1", &KhoNho::default()).await,
        Err(LoiToken::CanDangNhapLai)
    );
}

#[test]
#[ignore = "touches the real credential store"]
fn keyring_store_round_trips_a_long_token_and_cleans_up() {
    let kho = KhoKeyring;
    let id = "probe-account";
    let dai: String = (0..5000)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    kho.ghi(id, &dai).unwrap();
    assert_eq!(kho.doc(id).unwrap().as_deref(), Some(dai.as_str()));
    kho.ghi(id, "short").unwrap();
    assert_eq!(
        kho.doc(id).unwrap().as_deref(),
        Some("short"),
        "pieces of the longer token are gone"
    );
    kho.xoa(id).unwrap();
    assert_eq!(kho.doc(id).unwrap(), None);
    for hau_to in ["n", "0", "1", "4"] {
        let muc = keyring::Entry::new("ahw-plugin-teams", &format!("{id}.{hau_to}")).unwrap();
        assert!(muc.get_password().is_err(), "piece {hau_to} left behind");
    }
}

/// Names (without the service) of the real store's entries for one account.
fn muc_dang_co(id: &str) -> Vec<String> {
    let ra = std::process::Command::new("cmdkey")
        .arg("/list")
        .output()
        .unwrap();
    String::from_utf8_lossy(&ra.stdout)
        .lines()
        .filter_map(|d| {
            d.split_once("target=")?
                .1
                .trim()
                .strip_suffix(".ahw-plugin-teams")
        })
        .filter(|ten| ten.starts_with(&format!("{id}.")))
        .map(str::to_string)
        .collect()
}

#[test]
#[ignore = "touches the real credential store"]
fn a_token_with_a_lost_piece_means_sign_in_again() {
    let kho = KhoKeyring;
    let id = "probe-lost-piece";
    kho.ghi(id, &"x".repeat(1700)).unwrap();
    let manh_dau = muc_dang_co(id)
        .into_iter()
        .find(|t| t.ends_with(".0"))
        .unwrap();
    keyring::Entry::new("ahw-plugin-teams", &manh_dau)
        .unwrap()
        .delete_credential()
        .unwrap();
    let doc = kho.doc(id);
    kho.ghi(id, "new sign-in").unwrap();
    let doc_lai = kho.doc(id);
    kho.xoa(id).unwrap();
    assert_eq!(doc, Ok(None));
    assert_eq!(doc_lai, Ok(Some("new sign-in".into())));
    assert_eq!(muc_dang_co(id), Vec::<String>::new());
}

#[test]
#[ignore = "touches the real credential store"]
fn writers_racing_leave_one_whole_token_and_no_old_pieces() {
    let id = "probe-race";
    let token = |c: usize| char::from(b'a' + c as u8).to_string().repeat(1700);
    std::thread::scope(|s| {
        for c in 0..4 {
            s.spawn(move || {
                for _ in 0..5 {
                    KhoKeyring.ghi(id, &token(c)).unwrap();
                    let t = KhoKeyring.doc(id).unwrap().unwrap();
                    assert!((0..4).any(|c| t == token(c)), "mixed token");
                }
            });
        }
    });
    let con = muc_dang_co(id);
    for ten in &con {
        let _ = keyring::Entry::new("ahw-plugin-teams", ten)
            .unwrap()
            .delete_credential();
    }
    assert_eq!(con.len(), 3, "`.n` and two pieces, got {con:?}");
}

#[tokio::test]
async fn no_network_is_said_without_the_address() {
    let kho = KhoNho::default();
    kho.ghi("id-ai", "r1").unwrap();
    // Nothing listens there any more.
    let cong = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let Err(LoiToken::MatMang(s)) = doi(&format!("http://{cong}"), &kho).await else {
        panic!("a dead server is no network");
    };
    assert!(
        s.starts_with("Không kết nối được máy chủ đăng nhập Microsoft"),
        "{s}"
    );
    assert!(!s.contains("127.0.0.1") && !s.contains("oauth2"), "{s}");
}
