//! B1 of G13 (BM-60 to BM-71): reading the SharePoint form format and column colours,
//! against a fake SharePoint. All names and values are invented.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use teams_graph::bieu_mau::{
    MoTaBieuMau, TRUNG_TINH, bieu_mau_tai, html_ra_chu, quen_bieu_mau_tai,
};
use teams_graph::cau_hinh::CauHinh;
use teams_graph::graph_client::GraphClient;
use teams_graph::nguon::Nguon;
use teams_graph::tai_khoan::{TaiKhoan, TokenStore};

const LIST: &str = "list-b1";

struct Kho(Mutex<HashMap<String, String>>);
impl TokenStore for Kho {
    fn doc(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn ghi(&self, id: &str, t: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(id.into(), t.into());
        Ok(())
    }
    fn xoa(&self, id: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

/// Answers by `METHOD /path` prefix, first match wins; records every request line.
struct May {
    url: String,
    dong: Arc<Mutex<Vec<String>>>,
}

impl May {
    fn chay(routes: Vec<(&'static str, Value)>) -> Self {
        let nghe = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", nghe.local_addr().unwrap());
        let dong = Arc::new(Mutex::new(Vec::new()));
        let ghi = dong.clone();
        std::thread::spawn(move || {
            for s in nghe.incoming() {
                let Ok(mut s) = s else { continue };
                let mut yc = Vec::new();
                let mut dem = [0u8; 8192];
                loop {
                    let n = s.read(&mut dem).unwrap_or(0);
                    yc.extend_from_slice(&dem[..n]);
                    let chu = String::from_utf8_lossy(&yc).to_string();
                    if let Some(i) = chu.find("\r\n\r\n") {
                        let dai: usize = chu
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if yc.len() >= i + 4 + dai {
                            break;
                        }
                    }
                    if n == 0 {
                        break;
                    }
                }
                let chu = String::from_utf8_lossy(&yc).to_string();
                let dau = chu.lines().next().unwrap_or("").to_string();
                ghi.lock().unwrap().push(dau.clone());
                let (st, body) = routes
                    .iter()
                    .find(|(k, _)| dau.starts_with(k))
                    .map_or(("404 Not Found", "{}".to_string()), |(_, b)| {
                        ("200 OK", b.to_string())
                    });
                let _ = write!(
                    s,
                    "HTTP/1.1 {st}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self { url, dong }
    }

    fn so_lan(&self, chua: &str) -> usize {
        self.dong
            .lock()
            .unwrap()
            .iter()
            .filter(|d| d.contains(chua))
            .count()
    }
}

fn client(url: &str) -> GraphClient {
    let ch = CauHinh {
        tenant_id: "tenant".into(),
        client_id: "client".into(),
        cong_ty: String::new(),
        goc_dang_nhap: url.into(),
        goc_graph: url.into(),
    };
    let tk = TaiKhoan {
        nhan: "AI".into(),
        id: "id-ai".into(),
        ten: "AI".into(),
        email: "ai@example.com".into(),
    };
    let kho = Kho(Mutex::new(HashMap::from([("id-ai".into(), "R1".into())])));
    GraphClient::new(ch, Box::new(kho), tk).unwrap()
}

fn nguon(url: &str) -> Nguon {
    Nguon {
        ten: "N1".into(),
        nhom_id: "g1".into(),
        kenh_id: "k1".into(),
        site_id: "s1".into(),
        list_id: LIST.into(),
        list_url: format!("{url}/sites/A/Lists/Don"),
        vai: Default::default(),
    }
}

fn cot(ten: &str, nhan: &str, kieu: &str) -> Value {
    json!({"InternalName": ten, "Title": nhan, "TypeAsString": kieu, "ReadOnlyField": false,
           "CustomFormatter": null, "Required": false, "RichText": false, "DisplayFormat": 0})
}

fn pill(cot: &str, cap: &[(&str, &str)], con_lai: &str) -> String {
    let mut chuoi = json!(format!("sp-css-backgroundColor-Bg{con_lai}"));
    for (gia_tri, mau) in cap.iter().rev() {
        chuoi = json!({"operator": ":", "operands": [
            {"operator": "==", "operands": [format!("[${cot}]"), gia_tri]},
            format!("sp-css-backgroundColor-Bg{mau} sp-css-borderColor-{mau}Font"), chuoi]});
    }
    json!({"elmType": "div", "txtContent": "@currentField",
           "attributes": {"class": chuoi}, "templateId": "BgColorChoicePill"})
    .to_string()
}

fn cac_cot() -> Vec<Value> {
    let mut v = vec![
        cot("Title", "Title", "Text"),
        cot("Mo_ta", "Mô tả", "Note"),
        cot("So_luong", "Số lượng", "Number"),
        cot("Han", "Hạn", "DateTime"),
        cot("Gio", "Giờ hẹn", "DateTime"),
        cot("Trang_thai", "Trạng thái", "Choice"),
        cot("Nhan", "Nhãn", "MultiChoice"),
        cot("Nguoi", "Người", "User"),
        cot("Nhieu", "Nhiều người", "UserMulti"),
        cot("Lien_ket", "Liên kết", "URL"),
        cot("Ghi_chu", "Ghi chú", "Note"),
        cot("Ma", "Mã", "Text"),
        cot("Id", "ID", "Counter"),
    ];
    v[3]["DisplayFormat"] = json!(0);
    v[4]["DisplayFormat"] = json!(1);
    v[0]["Required"] = json!(true);
    v[10]["RichText"] = json!(true);
    v[12]["ReadOnlyField"] = json!(true);
    v[5]["CustomFormatter"] = json!(pill(
        "Trang_thai",
        &[
            ("Mới", "Lavender"),
            ("Xong", "MintGreen"),
            ("Lạ", "NoSuchName")
        ],
        "Gray"
    ));
    // MultiChoice: forEach over the values, `[$__INTERNAL__]` in the chain.
    let chuoi = pill("__INTERNAL__", &[("A", "Coral")], "Gold");
    let c: Value = serde_json::from_str(&chuoi).unwrap();
    v[6]["CustomFormatter"] = json!(
        json!({"elmType": "div", "forEach": "__INTERNAL__ in @currentField",
               "children": [c]})
        .to_string()
    );
    v[7]["CustomFormatter"] =
        json!(json!({"elmType": "div", "style": {"background-color": "#aabbcc"}}).to_string());
    v
}

fn formatter(dau: &Value, than: &Value) -> Value {
    json!({"value": [{"Name": "Item", "ClientFormCustomFormatter": json!({
        "headerJSONFormatter": dau.to_string(),
        "bodyJSONFormatter": than.to_string(),
        "footerJSONFormatter": "{}"}).to_string()}]})
}

fn dau_mau() -> Value {
    json!({"elmType": "div", "style": {"background-color": "#112233"}, "children": [
        {"elmType": "img", "attributes": {"src": "https://example.invalid/logo.png"}},
        {"elmType": "div", "children": [
            {"elmType": "div", "txtContent": "Phiếu việc", "style": {"font-size": "12px"}},
            {"elmType": "div", "txtContent": "='No. ' + [$Title]", "style": {"font-size": "20px"}}]}]})
}

fn than_mau() -> Value {
    json!({"sections": [
        {"displayname": "Chung", "fields": ["Title", "Trạng thái", "Không có cột này"]},
        {"displayname": "Thêm", "fields": ["Hạn", "Nhãn"]}]})
}

fn dung_may(ct: Value) -> May {
    May::chay(vec![
        (
            "POST /tenant/oauth2/v2.0/token",
            json!({"access_token": "ACC", "refresh_token": "R2", "expires_in": 3600,
                   "scope": "https://127.0.0.1/AllSites.Read"}),
        ),
        (
            "GET /sites/A/_api/web/lists(guid'list-b1')/contenttypes",
            ct,
        ),
        (
            "GET /sites/A/_api/web/lists(guid'list-b1')/fields",
            json!({"value": cac_cot()}),
        ),
    ])
}

async fn doc(ct: Value) -> MoTaBieuMau {
    let may = dung_may(ct);
    let thu_muc = tempfile::tempdir().unwrap();
    bieu_mau_tai(
        &client(&may.url),
        &nguon(&may.url),
        thu_muc.path(),
        SystemTime::UNIX_EPOCH,
    )
    .await
    .unwrap()
}

fn nhom(m: &MoTaBieuMau) -> Vec<(String, Vec<String>)> {
    m.nhom
        .iter()
        .map(|n| (n.tieu_de.clone(), n.cot.clone()))
        .collect()
}

#[tokio::test]
async fn bm_60_sections_and_order_follow_the_body_with_internal_names() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    assert_eq!(
        nhom(&m),
        [
            (
                "Chung".to_string(),
                vec!["Title".into(), "Trang_thai".into()]
            ),
            ("Thêm".to_string(), vec!["Han".into(), "Nhan".into()]),
        ]
    );
}

#[tokio::test]
async fn bm_61_unknown_display_name_is_dropped_without_error() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    assert!(m.nhom[0].cot.iter().all(|c| c != "Không có cột này"));
    assert_eq!(m.nhom[0].cot.len(), 2);
}

#[tokio::test]
async fn bm_62_no_format_gives_one_group_of_the_editable_columns_in_rest_order() {
    let m = doc(json!({"value": [{"Name": "Item", "ClientFormCustomFormatter": null}]})).await;
    assert_eq!(m.nhom.len(), 1);
    assert_eq!(
        m.nhom[0].cot,
        [
            "Title",
            "Mo_ta",
            "So_luong",
            "Han",
            "Gio",
            "Trang_thai",
            "Nhan",
            "Nguoi",
            "Nhieu",
            "Lien_ket",
            "Ghi_chu",
            "Ma"
        ]
    );
    assert!(m.dau.is_none());
}

#[tokio::test]
async fn bm_63_header_colour_subtitle_and_title_expression() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    let d = m.dau_cua(
        &|c| {
            if c == "Title" {
                "A-17".into()
            } else {
                String::new()
            }
        },
        "7",
    );
    assert_eq!(d.color, "#112233");
    assert_eq!(d.subtitle, "Phiếu việc");
    assert_eq!(d.title, "No. A-17");
}

#[tokio::test]
async fn bm_64_empty_columns_odd_expressions_and_title_fallbacks() {
    let dau = json!({"elmType": "div", "children": [
        {"elmType": "div", "txtContent": "=if([$Ma] == '', 'a', 'b')"},
        {"elmType": "div", "txtContent": "='Mã ' + [$Ma]"}]});
    let m = doc(formatter(&dau, &than_mau())).await;
    let trong = |_: &str| String::new();
    let d = m.dau_cua(&trong, "7");
    assert_eq!(d.subtitle, "", "an `if` expression is dropped");
    assert_eq!(d.title, "Mã ", "an empty column becomes an empty string");
    // `title` empty: Title, then the item key.
    let dau = json!({"elmType": "div", "children": [
        {"elmType": "div", "txtContent": "x"},
        {"elmType": "div", "txtContent": "=[$Ma]"}]});
    let m = doc(formatter(&dau, &than_mau())).await;
    assert_eq!(
        m.dau_cua(
            &|c| if c == "Title" {
                "T1".into()
            } else {
                String::new()
            },
            "7"
        )
        .title,
        "T1"
    );
    assert_eq!(m.dau_cua(&trong, "7").title, "7");
}

#[tokio::test]
async fn bm_65_choice_and_multichoice_colours_from_the_pill_template() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    let tt = m.cot("Trang_thai").unwrap();
    assert_eq!(tt.mau_lua_chon("Mới"), "#C9B6E4");
    assert_eq!(tt.mau_lua_chon("Xong"), "#A8E6CF");
    let nh = m.cot("Nhan").unwrap();
    assert_eq!(nh.mau_lua_chon("A"), "#FF8C7A");
}

#[tokio::test]
async fn bm_66_unknown_class_or_no_formatter_is_neutral() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    assert_eq!(m.cot("Trang_thai").unwrap().mau_lua_chon("Lạ"), TRUNG_TINH);
    assert_eq!(
        m.cot("Trang_thai").unwrap().mau_lua_chon("Khác"),
        TRUNG_TINH
    );
    assert_eq!(m.cot("Ma").unwrap().mau_lua_chon("x"), TRUNG_TINH);
}

#[tokio::test]
async fn bm_67_person_colour_from_the_root_background() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    assert_eq!(
        m.cot("Nguoi").unwrap().mau_nguoi.as_deref(),
        Some("#aabbcc")
    );
    assert_eq!(m.cot("Nhieu").unwrap().mau_nguoi, None);
}

#[tokio::test]
async fn bm_68_column_types_become_cell_kinds() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    let kieu = |c: &str| m.cot(c).unwrap().kieu.clone();
    assert_eq!(kieu("Title"), "text");
    assert_eq!(kieu("Mo_ta"), "multiline");
    assert_eq!(kieu("So_luong"), "number");
    assert_eq!(kieu("Han"), "date");
    assert_eq!(kieu("Gio"), "datetime");
    assert_eq!(kieu("Trang_thai"), "choice");
    assert_eq!(kieu("Nhan"), "multichoice");
    assert_eq!(kieu("Nguoi"), "person");
    assert_eq!(kieu("Nhieu"), "person");
    assert_eq!(kieu("Lien_ket"), "link");
    assert!(m.cot("Title").unwrap().bat_buoc);
    assert!(m.cot("Id").unwrap().chi_doc);
}

#[tokio::test]
async fn bm_69_rich_text_becomes_plain_text_and_read_only() {
    let m = doc(formatter(&dau_mau(), &than_mau())).await;
    let g = m.cot("Ghi_chu").unwrap();
    assert!(g.rich_text && g.chi_doc);
    assert!(!m.cot("Mo_ta").unwrap().chi_doc);
    assert_eq!(
        html_ra_chu(
            "<div><p>Một &amp; hai</p><p>Ba&nbsp;&lt;b&gt;<br>bốn &#39;x&#39; &#x41;</p></div>"
        ),
        "Một & hai\nBa <b>\nbốn 'x' A"
    );
}

async fn dem_lan(thu_muc: &Path, gc: &GraphClient, n: &Nguon, luc: Duration) -> MoTaBieuMau {
    bieu_mau_tai(gc, n, thu_muc, SystemTime::UNIX_EPOCH + luc)
        .await
        .unwrap()
}

#[tokio::test]
async fn bm_70_second_read_in_ten_minutes_uses_the_memory_then_reads_again() {
    let may = dung_may(formatter(&dau_mau(), &than_mau()));
    let (gc, n) = (client(&may.url), nguon(&may.url));
    let thu_muc = tempfile::tempdir().unwrap();
    let a = dem_lan(thu_muc.path(), &gc, &n, Duration::from_secs(1000)).await;
    let b = dem_lan(thu_muc.path(), &gc, &n, Duration::from_secs(1000 + 599)).await;
    assert_eq!(a, b);
    assert_eq!(may.so_lan("/contenttypes"), 1);
    assert_eq!(may.so_lan("/fields"), 1);
    dem_lan(thu_muc.path(), &gc, &n, Duration::from_secs(1000 + 601)).await;
    assert_eq!(may.so_lan("/contenttypes"), 2);
}

#[tokio::test]
async fn bm_71_forgetting_a_list_makes_the_next_read_call_rest_again() {
    let may = dung_may(formatter(&dau_mau(), &than_mau()));
    let (gc, n) = (client(&may.url), nguon(&may.url));
    let thu_muc = tempfile::tempdir().unwrap();
    let t = Duration::from_secs(5);
    dem_lan(thu_muc.path(), &gc, &n, t).await;
    quen_bieu_mau_tai(thu_muc.path(), LIST);
    dem_lan(thu_muc.path(), &gc, &n, t).await;
    assert_eq!(may.so_lan("/contenttypes"), 2);
}
