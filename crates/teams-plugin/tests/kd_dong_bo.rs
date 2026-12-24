//! KD-09 .. KD-14, KD-20 and the command `kho dong-bo`: sync of the order store against a fake
//! Graph (spec G15 điều 4, 5, 6, 11). Names and codes are made up.

use crate::support;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use support::hanh_dong::{raw, token_ok};
use support::{FakeServer, MemStore, Rig, Route, route};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::graph_client::GraphClient;
use teams_graph::kho::Kho;
use teams_graph::kho_dong_bo::{KetQua, dong_bo};
use teams_graph::nguon::{Nguon, Vai};
use teams_graph::tai_khoan::TaiKhoan;

const COT: &str = r#"{"value":[
  {"name":"Title","displayName":"Mã đơn","text":{}},
  {"name":"NL","displayName":"Người làm","personOrGroup":{}},
  {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}},
  {"name":"CY","displayName":"Chú ý","text":{"allowMultipleLines":true}}
]}"#;
const DELTA: &str = "GET /v1.0/sites/s1/lists/l1/items/delta";

fn nguon(url: &str) -> Nguon {
    Nguon {
        ten: "N1".into(),
        nhom_id: "g1".into(),
        kenh_id: "k1".into(),
        site_id: "s1".into(),
        list_id: "l1".into(),
        list_url: format!("{url}/sites/A/Lists/B"),
        vai: BTreeMap::from([
            (Vai::NguoiLam, "NL".to_string()),
            (Vai::NguoiCheck, "NC".to_string()),
            (Vai::ChuY, "CY".to_string()),
        ]),
    }
}

fn client(sv: &FakeServer) -> GraphClient {
    let cau_hinh = CauHinh {
        tenant_id: "tenant".into(),
        client_id: "client".into(),
        cong_ty: "Cty".into(),
        goc_dang_nhap: sv.url.clone(),
        goc_graph: sv.url.clone(),
    };
    let tk = TaiKhoan {
        nhan: "AI".into(),
        id: "id-ai".into(),
        ten: "AI".into(),
        email: "ai@example.com".into(),
    };
    GraphClient::new(cau_hinh, Box::new(MemStore::with("id-ai", "R1")), tk).unwrap()
}

fn don(id: i64, ma: &str, chu_y: &str) -> Value {
    json!({"id": id.to_string(), "lastModifiedDateTime": "2026-01-01T00:00:00Z",
        "fields": {"Title": ma, "NLLookupId": "15", "CY": chu_y}})
}

fn trang(items: Vec<Value>, tiep: Option<&str>) -> Value {
    match tiep {
        Some(t) => json!({"value": items, "@odata.nextLink": format!("{{URL}}{t}")}),
        None => {
            json!({"value": items, "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=d1"})
        }
    }
}

fn lien_ket(token: &str) -> String {
    format!("/v1.0/sites/s1/lists/l1/items/delta?token={token}")
}

/// Token, columns, the user list and one person; the delta routes go on top.
fn nen() -> Vec<Route> {
    vec![
        token_ok(),
        raw("GET /v1.0/sites/s1/lists/l1/columns", COT),
        route(
            "GET /v1.0/sites/s1/lists/uil/items/15",
            "200 OK",
            json!({"id": "15", "fields": {"Title": "Nguyễn Văn A"}}),
        ),
        route(
            "GET /v1.0/sites/s1/lists?",
            "200 OK",
            json!({"value": [{"id": "l1", "webUrl": "{URL}/sites/A/Lists/B"}, {"id": "uil", "webUrl": "{URL}/sites/A/_catalogs/users"}]}),
        ),
    ]
}

fn sv(mut tren: Vec<Route>) -> FakeServer {
    tren.extend(nen());
    FakeServer::start(tren)
}

fn so_lan(sv: &FakeServer, chua: &str) -> usize {
    sv.requests()
        .iter()
        .filter(|r| r.starts_with(DELTA) && r.lines().next().unwrap().contains(chua))
        .count()
}

async fn chay(sv: &FakeServer, thu_muc: &std::path::Path) -> Result<KetQua, String> {
    dong_bo(
        &client(sv),
        thu_muc,
        &nguon(&sv.url),
        "AI",
        Duration::from_secs(30),
    )
    .await
}

fn kho(thu_muc: &std::path::Path, url: &str) -> Kho {
    let n = nguon(url);
    Kho::mo(thu_muc, &n.list_id, &n.ten, "AI", &n.vai).unwrap()
}

/// Full read over three pages: `$select` limited to the four fields, all rows stored,
/// the delta link saved, state `san_sang`.
#[tokio::test]
async fn kd_09_full_sync_reads_all_pages() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(DELTA, "200 OK", trang(vec![don(5, "Z-5", "")], None)).contains("token=p3"),
        route(
            DELTA,
            "200 OK",
            trang(
                vec![don(3, "Z-3", "lưu ý"), don(4, "Z-4", "")],
                Some(&lien_ket("p3")),
            ),
        )
        .contains("token=p2"),
        route(
            DELTA,
            "200 OK",
            trang(
                vec![don(1, "Z-1", ""), don(2, "Z-2", "")],
                Some(&lien_ket("p2")),
            ),
        ),
    ]);
    let kq = chay(&s, d.path()).await.unwrap();
    assert_eq!(
        (kq.so_don, kq.con_nua, kq.dang_lap, kq.cu),
        (5, false, false, false)
    );
    assert!(kq.cap_nhat.is_some());
    let mut k = kho(d.path(), &s.url);
    let b = k.lay(3).unwrap().unwrap();
    assert_eq!(
        (b.ma.as_str(), b.nguoi_lam.as_str()),
        ("Z-3", "Nguyễn Văn A")
    );
    assert_eq!(b.chu_y, "lưu ý");
    let kh = k.khoa().to_owned();
    let (delta, tt) = k.meta_khoa(&kh).unwrap().unwrap();
    assert_eq!(tt, "san_sang");
    assert!(delta.unwrap().ends_with("token=d1"));
    let dau = s
        .requests()
        .into_iter()
        .find(|r| r.starts_with(DELTA))
        .unwrap();
    let dong = dau.lines().next().unwrap();
    assert!(
        dong.contains("$select=Title,NL,NLLookupId,NC,NCLookupId,CY"),
        "{dong}"
    );
}

/// KD-20 (core): a round cut after page 1 keeps page 1; the next round continues from page 2
/// and never asks for the first page again.
#[tokio::test]
async fn kd_09_interrupted_sync_resumes_from_last_batch() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(DELTA, "500 Internal Server Error", json!({}))
            .contains("token=p2")
            .once(),
        route(DELTA, "200 OK", trang(vec![don(3, "Z-3", "")], None)).contains("token=p2"),
        route(
            DELTA,
            "200 OK",
            trang(
                vec![don(1, "Z-1", ""), don(2, "Z-2", "")],
                Some(&lien_ket("p2")),
            ),
        ),
    ]);
    let kq = chay(&s, d.path()).await.unwrap();
    assert!(kq.cu && kq.dang_lap, "{kq:?}");
    assert_eq!(kq.so_don, 2, "page 1 is kept");
    let kq = chay(&s, d.path()).await.unwrap();
    assert_eq!((kq.so_don, kq.dang_lap, kq.cu), (3, false, false));
    assert_eq!(so_lan(&s, "$expand"), 1, "the first page is read once");
}

/// KD-10: changed row replaces, new row is added, removed row goes, new link is saved.
#[tokio::test]
async fn kd_10_delta_upserts_and_removes() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(
            DELTA,
            "200 OK",
            json!({"value": [don(2, "Z-2b", "mới"), don(9, "Z-9", ""), {"id": "1", "@removed": {"reason": "deleted"}}],
                "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=d2"}),
        )
        .contains("token=d1"),
        route(
            DELTA,
            "200 OK",
            trang(vec![don(1, "Z-1", ""), don(2, "Z-2", "")], None),
        ),
    ]);
    chay(&s, d.path()).await.unwrap();
    let kq = chay(&s, d.path()).await.unwrap();
    assert_eq!((kq.so_don, kq.dang_lap), (2, false));
    let mut k = kho(d.path(), &s.url);
    assert!(k.lay(1).unwrap().is_none());
    assert_eq!(k.lay(2).unwrap().unwrap().ma, "Z-2b");
    assert_eq!(k.lay(9).unwrap().unwrap().ma, "Z-9");
    let kh = k.khoa().to_owned();
    let (delta, _) = k.meta_khoa(&kh).unwrap().unwrap();
    assert!(delta.unwrap().ends_with("token=d2"));
}

/// KD-11: 410 starts a full read into a shadow copy; the old rows stay until it completes.
#[tokio::test]
async fn kd_11_gone_resyncs_and_keeps_old_rows_meanwhile() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(
            DELTA,
            "410 Gone",
            json!({"error": {"code": "resyncRequired"}}),
        )
        .contains("token=d1"),
        // The resync's second page fails once: the round stops half way.
        route(DELTA, "500 Internal Server Error", json!({}))
            .contains("token=p2")
            .once(),
        route(DELTA, "200 OK", trang(vec![don(8, "Z-8", "")], None)).contains("token=p2"),
        route(
            DELTA,
            "200 OK",
            trang(vec![don(1, "Z-1", ""), don(2, "Z-2", "")], None),
        )
        .contains("$expand")
        .once(),
        route(
            DELTA,
            "200 OK",
            trang(vec![don(7, "Z-7", "")], Some(&lien_ket("p2"))),
        )
        .contains("$expand")
        .once(),
    ]);
    chay(&s, d.path()).await.unwrap();
    let kq = chay(&s, d.path()).await.unwrap();
    assert!(kq.cu && !kq.dang_lap, "old copy still serves: {kq:?}");
    assert_eq!(kq.so_don, 2);
    let mut k = kho(d.path(), &s.url);
    assert!(k.lay(1).unwrap().is_some(), "old rows stay searchable");
    assert!(k.lay(7).unwrap().is_none(), "shadow rows are not live yet");
    let kq = chay(&s, d.path()).await.unwrap();
    assert_eq!((kq.so_don, kq.dang_lap, kq.cu), (2, false, false));
    let mut k = kho(d.path(), &s.url);
    assert!(
        k.lay(1).unwrap().is_none() && k.lay(7).unwrap().is_some() && k.lay(8).unwrap().is_some()
    );
}

/// KD-12: server fault keeps the store and says `cu`; 401, 403 ask for sign-in; 404 reports.
/// None of them deletes the store.
#[tokio::test]
async fn kd_12_errors_keep_the_store() {
    let d = tempfile::tempdir().unwrap();
    let ok = trang(vec![don(1, "Z-1", ""), don(2, "Z-2", "")], None);
    let s = sv(vec![
        route(DELTA, "200 OK", ok.clone())
            .contains("$expand")
            .once(),
        route(DELTA, "503 Service Unavailable", json!({}))
            .contains("token=d1")
            .once(),
        route(DELTA, "401 Unauthorized", json!({}))
            .contains("token=d1")
            .once(),
        route(DELTA, "403 Forbidden", json!({}))
            .contains("token=d1")
            .once(),
        route(DELTA, "404 Not Found", json!({}))
            .contains("token=d1")
            .once(),
    ]);
    chay(&s, d.path()).await.unwrap();
    let kq = chay(&s, d.path()).await.unwrap();
    assert!(kq.cu && kq.so_don == 2 && !kq.dang_lap, "{kq:?}");
    for cho_doi in ["đăng nhập lại", "đăng nhập lại", "Không thấy danh sách"] {
        let loi = chay(&s, d.path()).await.unwrap_err();
        assert!(loi.contains(cho_doi), "{loi}");
    }
    assert_eq!(kho(d.path(), &s.url).trang_thai().unwrap().so_don, 2);
}

/// KD-13: a round holding the store makes a second one leave at once, without any request.
#[tokio::test]
async fn kd_13_second_round_exits_at_once() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![route(
        DELTA,
        "200 OK",
        trang(vec![don(1, "Z-1", "")], None),
    )]);
    let k = kho(d.path(), &s.url);
    let giu = rusqlite::Connection::open(d.path().join(format!("kho-{}.lock", k.khoa()))).unwrap();
    giu.execute_batch("BEGIN IMMEDIATE").unwrap();
    let kq = chay(&s, d.path()).await.unwrap();
    assert!(kq.dang_chay_khac && kq.so_don == 0, "{kq:?}");
    assert_eq!(so_lan(&s, ""), 0);
    giu.execute_batch("COMMIT").unwrap();
    assert_eq!(chay(&s, d.path()).await.unwrap().so_don, 1);
}

/// KD-14: no time left means `con_nua`, nothing lost; the next round carries on.
#[tokio::test]
async fn kd_14_time_budget_returns_con_nua() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![route(
        DELTA,
        "200 OK",
        trang(vec![don(1, "Z-1", "")], None),
    )]);
    let kq = dong_bo(&client(&s), d.path(), &nguon(&s.url), "AI", Duration::ZERO)
        .await
        .unwrap();
    assert!(kq.con_nua && kq.dang_lap && kq.so_don == 0, "{kq:?}");
    let kq = chay(&s, d.path()).await.unwrap();
    assert!(!kq.con_nua && kq.so_don == 1);
}

/// `kho dong-bo` as a process: the JSON has the four fields of spec điều 11.
#[test]
fn kho_dong_bo_command_prints_the_contract() {
    let rig = Rig::new();
    let s = sv(vec![route(
        DELTA,
        "200 OK",
        trang(vec![don(1, "Z-1", ""), don(2, "Z-2", "")], None),
    )]);
    rig.seed_sources(&s.url);
    let ra = rig
        .command()
        .args(["kho", "dong-bo", "N1"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &s.url)
        .env("AHW_TEAMS_GRAPH_URL", &s.url)
        .output()
        .unwrap();
    let out: Value = serde_json::from_slice(&ra.stdout).unwrap();
    assert_eq!(
        out["so_don"],
        2,
        "{out} {}",
        String::from_utf8_lossy(&ra.stderr)
    );
    assert_eq!(out["con_nua"], false);
    assert_eq!(out["dang_lap"], false);
    assert!(out["cap_nhat"].is_string());
}

/// KD-14: a page that is still in flight when the budget ends is dropped unsaved.
#[tokio::test]
async fn kd_14_slow_page_is_dropped_at_the_budget() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(DELTA, "200 OK", trang(vec![don(1, "Z-1", "")], None))
            .header("X-Delay-Ms", "3000")
            .once(),
        route(DELTA, "200 OK", trang(vec![don(1, "Z-1", "")], None)),
    ]);
    let t = Instant::now();
    let kq = dong_bo(
        &client(&s),
        d.path(),
        &nguon(&s.url),
        "AI",
        Duration::from_millis(400),
    )
    .await
    .unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(2800),
        "{:?}",
        t.elapsed()
    );
    assert!(
        kq.con_nua && kq.dang_lap && kq.so_don == 0 && !kq.cu,
        "{kq:?}"
    );
    assert_eq!(chay(&s, d.path()).await.unwrap().so_don, 1);
}

/// Stale shadow: changing the role columns drops a half-built shadow.
#[tokio::test]
async fn kd_11_shadow_dies_with_a_rebuild() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(DELTA, "410 Gone", json!({})).contains("token=d1"),
        route(DELTA, "200 OK", trang(vec![don(1, "Z-1", "")], None))
            .contains("$expand")
            .once(),
        route(
            DELTA,
            "200 OK",
            trang(vec![don(7, "Z-7", "")], Some(&lien_ket("p2"))),
        )
        .contains("$expand")
        .once(),
        route(DELTA, "500 Internal Server Error", json!({})).contains("token=p2"),
    ]);
    chay(&s, d.path()).await.unwrap();
    assert!(chay(&s, d.path()).await.unwrap().cu);
    let mut k = kho(d.path(), &s.url);
    let bong = format!("{}#", k.khoa());
    assert!(k.meta_khoa(&bong).unwrap().is_some());
    assert!(k.meta_bong().unwrap().is_some());
    let mut vai = nguon(&s.url).vai;
    vai.remove(&Vai::ChuY);
    let mut k = Kho::mo(d.path(), "l1", "N1", "AI", &vai).unwrap();
    assert!(
        k.meta_khoa(&bong).unwrap().is_none(),
        "stale shadow is gone"
    );
}

/// Errors that are not offline/throttle/5xx reach the caller; they are not `cu`.
#[tokio::test]
async fn kd_12_other_errors_are_reported() {
    let d = tempfile::tempdir().unwrap();
    let s = sv(vec![
        route(DELTA, "200 OK", trang(vec![don(1, "Z-1", "")], None))
            .contains("$expand")
            .once(),
        route(
            DELTA,
            "400 Bad Request",
            json!({"error": {"message": "bad"}}),
        )
        .contains("token=d1"),
    ]);
    chay(&s, d.path()).await.unwrap();
    let loi = chay(&s, d.path()).await.unwrap_err();
    assert!(loi.contains("400"), "{loi}");
    assert_eq!(kho(d.path(), &s.url).trang_thai().unwrap().so_don, 1);
}

/// A person whose name has a comma stays one person.
#[tokio::test]
async fn kd_09_name_with_a_comma_stays_whole() {
    let d = tempfile::tempdir().unwrap();
    let mut it = don(1, "Z-1", "");
    it["fields"]["NCLookupId"] = json!(["16", "15"]);
    let s = sv(vec![
        route(
            "GET /v1.0/sites/s1/lists/uil/items/16",
            "200 OK",
            json!({"id": "16", "fields": {"Title": "Lê, Thị B"}}),
        ),
        route(DELTA, "200 OK", trang(vec![it], None)),
    ]);
    chay(&s, d.path()).await.unwrap();
    let mut k = kho(d.path(), &s.url);
    let b = k.lay(1).unwrap().unwrap();
    assert_eq!(b.nguoi_check, "Lê, Thị B\nNguyễn Văn A");
}
