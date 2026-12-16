//! `teams-plugin login`: opens the browser, waits on a loopback port, stores the account.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::dang_nhap::{Pkce, doi_ma, toi, url_dang_nhap};
use teams_graph::tai_khoan::{SoTaiKhoan, TaiKhoan, kho_token, thu_muc_du_lieu};

const CHO_TOI_DA: Duration = Duration::from_secs(300);

fn cho_toi_da() -> Duration {
    #[cfg(debug_assertions)]
    if let Ok(ms) = std::env::var("AHW_TEAMS_LOGIN_TIMEOUT_MS")
        && let Ok(v) = ms.trim().parse::<u64>()
    {
        return Duration::from_millis(v);
    }
    CHO_TOI_DA
}

fn doc_nhan_stdin() -> Result<String, String> {
    let mut raw = String::new();
    std::io::stdin()
        .read_to_string(&mut raw)
        .map_err(|e| e.to_string())?;
    let s = raw.trim().to_string();
    if s.is_empty() {
        return Err("Thiếu nhãn tài khoản trên stdin".into());
    }
    Ok(s)
}

fn doc_nhan_env() -> Result<String, String> {
    let raw = std::env::var("AHW_TEAMS_LOGIN_LABEL").unwrap_or_default();
    let s = raw.trim().to_string();
    if s.is_empty() {
        return Err("Thiếu nhãn tài khoản trong AHW_TEAMS_LOGIN_LABEL".into());
    }
    Ok(s)
}

/// `--label <nhãn>` / `--label-stdin` / `--label-env` adds an account; `--lai*` signs an existing one in again.
pub fn chay(args: &[&str]) -> Result<String, String> {
    let (nhan_owned, lai) = match args {
        ["--label", nhan] => ((*nhan).to_string(), false),
        ["--lai", nhan] => ((*nhan).to_string(), true),
        ["--label-stdin"] => (doc_nhan_stdin()?, false),
        ["--lai-stdin"] => (doc_nhan_stdin()?, true),
        ["--label-env"] => (doc_nhan_env()?, false),
        ["--lai-env"] => (doc_nhan_env()?, true),
        _ => return Err(
            "usage: teams-plugin login --label <nhãn> | --lai <nhãn> | --label-stdin | --lai-stdin | --label-env | --lai-env"
                .into(),
        ),
    };
    let nhan = nhan_owned.as_str();
    let thu_muc = thu_muc_du_lieu()?;
    let mut so = SoTaiKhoan::doc(&thu_muc)?;
    // Checked before the browser opens (spec TK3).
    let id_cu = match (so.tim(nhan), lai) {
        (Ok(_), false) => return Err(format!("Nhãn `{nhan}` đã được dùng")),
        (Ok(t), true) => Some(t.id.clone()),
        (Err(loi), true) => return Err(loi),
        (Err(_), false) => None,
    };
    let cau_hinh = CauHinh::tu_moi_truong()?;

    let nghe = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let redirect = format!(
        "http://localhost:{}",
        nghe.local_addr().map_err(|e| e.to_string())?.port()
    );
    let pkce = Pkce::moi();
    let url = url_dang_nhap(&cau_hinh.ung_dung(), &pkce, &redirect);
    eprintln!("Mở trình duyệt để đăng nhập: {url}");
    mo_trinh_duyet(&url);
    let code = cho_ma(&nghe, &pkce.state)?;

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let (id, ten, email, refresh) = rt.block_on(async {
        let http = teams_graph::reqwest::Client::new();
        let (access, refresh) = doi_ma(
            &http,
            &cau_hinh.ung_dung(),
            &code,
            &pkce.verifier,
            &redirect,
        )
        .await?;
        let (id, ten, email) = toi(&http, &cau_hinh.goc_graph, &access).await?;
        Ok::<_, String>((id, ten, email, refresh))
    })?;

    match id_cu {
        Some(cu) if cu != id => {
            return Err(format!(
                "Nhãn `{nhan}` thuộc tài khoản khác với tài khoản vừa đăng nhập ({email})"
            ));
        }
        Some(_) => {}
        None => {
            if let Some(t) = so.tai_khoan.iter().find(|t| t.id == id) {
                return Err(format!(
                    "Tài khoản {email} đã đăng nhập với nhãn `{}`",
                    t.nhan
                ));
            }
            so.them(TaiKhoan {
                nhan: nhan.to_string(),
                id: id.clone(),
                ten,
                email: email.clone(),
            })?;
        }
    }
    kho_token().ghi(&id, &refresh)?;
    so.ghi(&thu_muc)?;
    Ok(format!("Đã đăng nhập `{nhan}` ({email})"))
}

fn mo_trinh_duyet(url: &str) {
    #[cfg(debug_assertions)]
    if std::env::var_os("AHW_TEAMS_NO_BROWSER").is_some() {
        return;
    }
    // Not `cmd /c start`: cmd would split the URL at every `&`.
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
}

/// Waits for the browser to come back with `?code=...&state=...`.
fn cho_ma(nghe: &TcpListener, state: &str) -> Result<String, String> {
    nghe.set_nonblocking(true).map_err(|e| e.to_string())?;
    let han = Instant::now() + cho_toi_da();
    loop {
        match nghe.accept() {
            Ok((s, _)) => {
                if let Some(kq) = mot_yeu_cau(s, state) {
                    return kq;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() > han {
                    return Err("Hết thời gian chờ đăng nhập trên trình duyệt (5 phút)".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// `None` for a request that is not the redirect (a favicon probe): keep waiting.
fn mot_yeu_cau(mut s: TcpStream, state: &str) -> Option<Result<String, String>> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut dem = [0u8; 8192];
    let n = s.read(&mut dem).unwrap_or(0);
    let yc = String::from_utf8_lossy(&dem[..n]);
    let duong = yc.split_whitespace().nth(1).unwrap_or("");
    let lay = |ten: &str| {
        duong
            .split(['?', '&'])
            .find_map(|p| p.strip_prefix(&format!("{ten}=")))
            .and_then(|v| urlencoding::decode(v).ok())
            .map(|v| v.into_owned())
    };
    let kq = if let Some(loi) = lay("error") {
        Err(format!(
            "Microsoft từ chối đăng nhập: {loi}. {}",
            lay("error_description")
                .unwrap_or_default()
                .replace('+', " ")
        ))
    } else if let Some(code) = lay("code") {
        if lay("state").as_deref() == Some(state) {
            Ok(code)
        } else {
            Err("Phản hồi đăng nhập không khớp phiên này (state sai)".into())
        }
    } else {
        tra_loi(&mut s, "404 Not Found", "");
        return None;
    };
    match &kq {
        Ok(_) => tra_loi(
            &mut s,
            "200 OK",
            "Đã đăng nhập. Bạn có thể đóng tab này và quay lại AHW.",
        ),
        Err(loi) => tra_loi(&mut s, "400 Bad Request", loi),
    }
    Some(kq)
}

fn tra_loi(s: &mut TcpStream, ma: &str, chu: &str) {
    // Plain text: the message may quote text that came from the redirect.
    let _ = write!(
        s,
        "HTTP/1.1 {ma}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{chu}",
        chu.len()
    );
}
