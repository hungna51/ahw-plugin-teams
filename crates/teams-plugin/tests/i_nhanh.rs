//! NH-01..NH-20 (`docs/specs/mo-don-nhanh.md`): what the plugin remembers between two runs, what a
//! 60 second look answers (`doi`), and downloads to a path the app names (`tai`). Fake server
//! only; all names, hosts and ids are invented.

use crate::i_cs::{QUYEN, chay, chay_raw, loi, nen, start, tin, tra_loi_phan_ung, truong, yeu_cau};
use crate::support::hanh_dong::{item, raw};
use crate::support::{FakeServer, Rig, Route, route};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const COT: &str = "GET /v1.0/sites/s1/lists/l1/columns";
const NGUOI: &str = "GET /v1.0/sites/s1/lists/uil/items/";
const THANH_VIEN: &str = "GET /v1.0/teams/g1/channels/k1/members";
const DON7: &str = "GET /v1.0/sites/s1/lists/l1/items/7?";
const DELTA: &str = "GET /v1.0/sites/s1/lists/l1/items/delta";
const KENH: &str = "GET /v1.0/teams/g1/channels/k1/messages?";
const NHOM: &str = "GET /v1.0/me/joinedTeams";
const TEP_SP: &str = "GET /sites/A/_api/web/GetFileByServerRelativePath";

fn dem(sv: &FakeServer, dau: &str) -> usize {
    yeu_cau(sv, dau).len()
}

/// Every file under `dir`.
fn cac_tep(dir: &Path) -> Vec<PathBuf> {
    let mut ra = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            ra.extend(cac_tep(&p));
        } else {
            ra.push(p);
        }
    }
    ra
}

#[test]
fn nh_01_the_second_read_asks_only_what_changes() {
    let (rig, sv) = start(nen(vec![]));
    let a = chay(&rig, &sv, "doc", json!({"don": "7"}));
    let truoc: Vec<usize> = [COT, NGUOI, THANH_VIEN, "GET /v1.0/sites/s1/lists?"]
        .map(|d| dem(&sv, d))
        .to_vec();
    assert_eq!(truoc, [1, 2, 1, 1]);
    let b = chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(a, b, "a remembered answer reads the same");
    let sau: Vec<usize> = [COT, NGUOI, THANH_VIEN, "GET /v1.0/sites/s1/lists?"]
        .map(|d| dem(&sv, d))
        .to_vec();
    assert_eq!(sau, truoc);
    assert_eq!((dem(&sv, DON7), dem(&sv, QUYEN)), (2, 2));
    // The list of people to tag shares the same memory.
    chay(&rig, &sv, "chat-thanh-vien", json!({}));
    assert_eq!(dem(&sv, THANH_VIEN), 1);
}

#[test]
fn nh_02_the_right_to_edit_is_never_remembered() {
    let (rig, sv) = start(nen(vec![
        route(
            QUYEN,
            "200 OK",
            json!({"Low": "2147483647", "High": "2147483647"}),
        )
        .once(),
        route(QUYEN, "200 OK", json!({"Low": "1", "High": "0"})),
    ]));
    let a = chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(a["quyen"]["sua"], true);
    let b = chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(b["quyen"]["sua"], false);
    assert_eq!(truong(&b, "TT")["editable"], false);
}

#[test]
fn nh_03_a_save_reads_the_columns_and_the_people_again() {
    let (rig, sv) = start(nen(vec![]));
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    let truoc = (dem(&sv, COT), dem(&sv, DON7));
    chay(&rig, &sv, "luu", json!({"don": "7", "cot": {"TT": "Y"}}));
    assert!(dem(&sv, COT) > truoc.0 && dem(&sv, DON7) > truoc.1);
}

#[test]
fn nh_04_two_accounts_share_nothing() {
    let (rig, sv) = start(nen(vec![]));
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    rig.dat_mac_dinh("Nguoi");
    let r = chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(r["tai_khoan_id"], "id-nguoi");
    assert_eq!((dem(&sv, COT), dem(&sv, THANH_VIEN)), (2, 2));
}

const META_K9: &str = r#"{"v1":[{"conversationId":"c1","channelId":"k9","teamId":"internal-9"}]}"#;

/// Order 7 with its thread in channel k9 of another team than the source's.
fn nhom_khac(them: Vec<Route>) -> Vec<Route> {
    let mut muc = item(7);
    muc["fields"]["teamsConversationMetadata_x"] = json!(META_K9);
    let mut r = vec![route(DON7, "200 OK", muc)];
    r.extend(them);
    r.extend([
        route(
            NHOM,
            "200 OK",
            json!({"value": [{"id": "g1", "displayName": "Nhóm Một"}, {"id": "g2", "displayName": "Nhóm Hai"}, {"id": "g3", "displayName": "Nhóm Ba"}]}),
        ),
        route("GET /v1.0/teams/g1/channels?", "200 OK", json!({"value": [{"id": "k1", "displayName": "Kênh Một"}]})),
        route("GET /v1.0/teams/g2/channels?", "200 OK", json!({"value": [{"id": "k9", "displayName": "Kênh Chín"}]})),
        route("GET /v1.0/teams/g3/channels?", "200 OK", json!({"value": [{"id": "k9", "displayName": "Kênh Chín"}]})),
        route("GET /v1.0/teams/g2/channels/k9/messages/c1/replies", "200 OK", json!({"value": []})),
        route("GET /v1.0/teams/g2/channels/k9/messages/c1", "200 OK", tin("c1", "1", "aad-b", "Trần Thị B", "<p>đơn mới</p>")),
        route("GET /v1.0/teams/g3/channels/k9/messages/c1/replies", "200 OK", json!({"value": []})),
        route("GET /v1.0/teams/g3/channels/k9/messages/c1", "200 OK", tin("c1", "1", "aad-b", "Trần Thị B", "<p>đã dời nhóm</p>")),
    ]);
    nen(r)
}

#[test]
fn nh_05_the_team_of_a_channel_is_looked_up_once() {
    let (rig, sv) = start(nhom_khac(vec![]));
    let r = chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    assert_eq!(r["chuoi"][0]["ten_kenh"], "Nhóm Hai / Kênh Chín");
    assert_eq!(r["chuoi"][0]["tin"][0]["noi_dung"], "đơn mới");
    assert_eq!(dem(&sv, NHOM), 1);
    // One listing per team at most: the names come with it.
    assert!(dem(&sv, "GET /v1.0/teams/g1") <= 1);
    let truoc = sv.requests().len();
    let r2 = chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    assert_eq!(r, r2);
    assert_eq!(dem(&sv, NHOM), 1);
    let sau: Vec<String> = sv.requests().split_off(truoc);
    let doc: Vec<&String> = sau.iter().filter(|q| q.starts_with("GET ")).collect();
    assert_eq!(
        doc.len(),
        3,
        "the order, the first post, the replies: {doc:?}"
    );
}

#[test]
fn nh_06_a_team_remembered_wrong_is_asked_again_once() {
    let khong = || json!({"error": {"code": "NotFound", "message": "gone"}});
    let (rig, sv) = start(nhom_khac(vec![
        // Read once in g2, then the channel is in g3.
        route(
            "GET /v1.0/teams/g2/channels?",
            "200 OK",
            json!({"value": [{"id": "k9", "displayName": "Kênh Chín"}]}),
        )
        .once(),
        route(
            "GET /v1.0/teams/g2/channels?",
            "200 OK",
            json!({"value": []}),
        ),
        route(
            "GET /v1.0/teams/g2/channels/k9/messages/c1/replies",
            "200 OK",
            json!({"value": []}),
        )
        .once(),
        route(
            "GET /v1.0/teams/g2/channels/k9/messages/c1/replies",
            "404 Not Found",
            khong(),
        ),
        route(
            "GET /v1.0/teams/g2/channels/k9/messages/c1",
            "200 OK",
            tin("c1", "1", "aad-b", "Trần Thị B", "<p>đơn mới</p>"),
        )
        .once(),
        route(
            "GET /v1.0/teams/g2/channels/k9/messages/c1",
            "404 Not Found",
            khong(),
        ),
    ]));
    let r = chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    assert_eq!(r["chuoi"][0]["tin"][0]["noi_dung"], "đơn mới");
    let r = chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    assert_eq!(r["chuoi"][0]["tin"][0]["noi_dung"], "đã dời nhóm");
    assert_eq!(dem(&sv, NHOM), 2, "asked again once");
}

#[test]
fn nh_07_what_is_too_old_is_asked_again() {
    let (rig, sv) = start(nhom_khac(vec![]));
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    fn ve_khong(v: &mut Value) {
        match v {
            Value::Object(o) => o.iter_mut().for_each(|(k, x)| {
                if k == "luc" {
                    *x = json!(0)
                } else {
                    ve_khong(x)
                }
            }),
            Value::Array(a) => a.iter_mut().for_each(ve_khong),
            _ => {}
        }
    }
    let nho = cac_tep(&rig.data().join("nho"));
    assert!(!nho.is_empty());
    for t in nho {
        let mut v = rig.json(t.clone());
        ve_khong(&mut v);
        std::fs::write(t, v.to_string()).unwrap();
    }
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    assert_eq!(
        (
            dem(&sv, COT),
            dem(&sv, THANH_VIEN),
            dem(&sv, NHOM),
            dem(&sv, NGUOI)
        ),
        (2, 2, 2, 4)
    );
    // A file that cannot be read counts as nothing remembered.
    for t in cac_tep(&rig.data().join("nho")) {
        std::fs::write(t, "{hỏng").unwrap();
    }
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(dem(&sv, COT), 3);
}

#[test]
fn nh_08_signing_out_forgets_that_account_only() {
    let (rig, sv) = start(nen(vec![]));
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    rig.dat_mac_dinh("Nguoi");
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    let nho = rig.data().join("nho");
    assert!(nho.join("id-ai").is_dir() && nho.join("id-nguoi").is_dir());
    let ra = rig.run(&["tab", "tai-khoan", "dang-xuat", "AI"]);
    assert!(
        ra.status.success(),
        "{}",
        String::from_utf8_lossy(&ra.stderr)
    );
    assert!(!nho.join("id-ai").exists() && nho.join("id-nguoi").is_dir());
}

#[test]
fn nh_09_no_token_reaches_the_disk() {
    let (rig, sv) = start(nen(tra_loi_phan_ung()));
    chay(&rig, &sv, "doc", json!({"don": "7"}));
    chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    for t in cac_tep(&rig.data()) {
        let chu = std::fs::read_to_string(&t).unwrap_or_default();
        assert!(
            !chu.contains("SECRET-TOKEN") && !chu.contains("\"ACC\""),
            "{t:?}"
        );
    }
}

const PNG: &str = "\u{0}PNG-BYTES";

fn chuoi_co_anh() -> Vec<Route> {
    let mut goc = tin(
        "c1",
        "1",
        "aad-b",
        "Trần Thị B",
        "<p>xem ảnh</p><img src=\"https://graph.microsoft.com/v1.0/teams/g1/channels/k1/messages/c1/hostedContents/h1/$value\">",
    );
    goc["attachments"] = json!([{"id": "f1", "contentType": "reference", "contentUrl": "https://contoso.sharepoint.com/bv.dxf", "name": "bv.dxf"}]);
    vec![
        raw(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/hostedContents/h1/$value",
            PNG,
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": []}),
        ),
        route("GET /v1.0/teams/g1/channels/k1/messages/c1", "200 OK", goc),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c2/replies",
            "200 OK",
            json!({"value": []}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c2",
            "200 OK",
            tin("c2", "4", "aad-b", "Trần Thị B", "<p>chuỗi hai</p>"),
        ),
    ]
}

#[test]
fn nh_10_the_text_comes_first_and_the_missing_pictures_are_named() {
    let (rig, sv) = start(nen(chuoi_co_anh()));
    let noi = rig.dir.path().join("don 7").join("anh");
    let vao = json!({"don": "7", "anh": false, "thu_muc_anh": noi.to_string_lossy()});
    let r = chay(&rig, &sv, "chat-doc", vao.clone());
    let t = &r["chuoi"][0]["tin"][0];
    assert_eq!(t["noi_dung"], "xem ảnh");
    assert_eq!(t["anh"], json!([]));
    assert_eq!(
        dem(
            &sv,
            "GET /v1.0/teams/g1/channels/k1/messages/c1/hostedContents"
        ),
        0
    );
    let thieu = &t["anh_thieu"][0];
    assert!(thieu["url"].as_str().unwrap().contains("hostedContents/h1"));
    let dich = PathBuf::from(thieu["dich"].as_str().unwrap());
    assert!(dich.starts_with(&noi), "{dich:?}");

    let ra = chay(
        &rig,
        &sv,
        "tai",
        json!({"viec": [{"loai": "anh", "url": thieu["url"], "dich": thieu["dich"]}]}),
    );
    let tep = PathBuf::from(ra["ket_qua"][0]["duong_dan_may"].as_str().unwrap());
    assert_eq!(std::fs::read(&tep).unwrap(), PNG.as_bytes());

    // The next read finds it on the disk, and asks for nothing more.
    let r = chay(&rig, &sv, "chat-doc", vao);
    let t = &r["chuoi"][0]["tin"][0];
    assert_eq!(t["anh"], json!([tep.to_string_lossy()]));
    assert_eq!(t["anh_thieu"], json!([]));
    assert_eq!(
        dem(
            &sv,
            "GET /v1.0/teams/g1/channels/k1/messages/c1/hostedContents"
        ),
        1
    );
}

#[test]
fn nh_11_the_accounts_are_told_without_the_network() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(&rig, &sv, "dang-dung", json!({}));
    assert_eq!(r["tai_khoan_id"], "id-ai");
    assert_eq!(r["cac_id"], json!(["id-ai", "id-nguoi"]));
    assert!(sv.requests().is_empty());
}

#[test]
fn nh_22_nobody_signed_in_is_an_answer_too() {
    let (rig, sv) = start(nen(vec![]));
    let so = rig.data().join("accounts.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&so).unwrap()).unwrap();
    v["tai_khoan"] = json!([]);
    std::fs::write(&so, v.to_string()).unwrap();
    let r = chay(&rig, &sv, "dang-dung", json!({}));
    assert!(r["tai_khoan_id"].is_null());
    assert_eq!(r["cac_id"], json!([]));
}

fn dong(n: usize, tt: &str) -> Value {
    let mut i = item(n);
    i["fields"]["TT"] = json!(tt);
    i
}

fn bai(id: &str, cuoi: &str) -> Value {
    json!({"id": id, "messageType": "message", "createdDateTime": "2026-12-01T00:00:00Z", "lastModifiedDateTime": cuoi, "replies": []})
}

/// 2026-12-15T00:00:00Z
const MOC: i64 = 1_797_292_800_000;

#[test]
fn nh_12_a_look_names_what_changed_since_the_last_one() {
    let (rig, sv) = start(nen(vec![
        route(DELTA, "200 OK", json!({"value": [dong(7, "X"), dong(8, "Y"), dong(9, "Y")], "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=t1"})).once(),
        route(DELTA, "200 OK", json!({"value": [dong(8, "X"), {"id": "9", "deleted": {"state": "deleted"}}], "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=t2"})).contains("token=t1"),
        route(KENH, "200 OK", json!({"value": [bai("c1", "2026-12-15T00:00:05Z"), bai("c5", "2026-12-14T00:00:00Z")]})),
    ]));
    // The first look reads the whole list, and answers the wanted states and the known orders only.
    let r = chay(
        &rig,
        &sv,
        "doi",
        json!({"trang_thai": ["X"], "can": ["9", "70"], "kenh": {"k1": MOC}}),
    );
    assert_eq!(r["day_du"], true);
    let id = |r: &Value| {
        r["don"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(id(&r), ["7", "9"]);
    assert_eq!(r["xoa"], json!(["70"]), "known, and no longer on the list");
    let d7 = &r["don"][0];
    assert_eq!(
        (
            d7["ma"].clone(),
            d7["trang_thai"].clone(),
            d7["etag"].clone()
        ),
        (json!("AB-7"), json!(["X"]), json!("e7"))
    );
    assert_eq!(d7["chuoi"], json!([{"id": "c1", "kenh": "k1"}]));
    assert_eq!(r["chuoi_moi"], json!([{"id": "c1", "kenh": "k1"}]));
    assert_eq!(r["kenh"], json!({"k1": MOC + 5000}));

    let r = chay(
        &rig,
        &sv,
        "doi",
        json!({"trang_thai": ["X"], "can": ["7", "9"], "delta": r["delta"], "kenh": r["kenh"]}),
    );
    assert_eq!(r["day_du"], false);
    assert_eq!(id(&r), ["8"], "only what changed");
    assert_eq!(r["xoa"], json!(["9"]));
    assert_eq!(r["chuoi_moi"], json!([]));
    assert_eq!(r["kenh"], json!({"k1": MOC + 5000}));
    assert!(r["delta"].as_str().unwrap().contains("token=t2"));
}

#[test]
fn nh_13_a_mark_that_ran_out_reads_the_list_again() {
    let (rig, sv) = start(nen(vec![
        route(DELTA, "410 Gone", json!({})).contains("token=cu"),
        route(
            DELTA,
            "200 OK",
            json!({"value": [dong(7, "X")], "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=t1"}),
        ),
    ]));
    let cu = format!("{}/v1.0/sites/s1/lists/l1/items/delta?token=cu", sv.url);
    let r = chay(
        &rig,
        &sv,
        "doi",
        json!({"trang_thai": ["X"], "can": ["7"], "delta": cu, "kenh": {}}),
    );
    assert_eq!(
        (r["day_du"].clone(), r["xoa"].clone()),
        (json!(true), json!([]))
    );
    // A mark that points elsewhere never gets the token.
    let e = loi(
        &rig,
        &sv,
        "doi",
        json!({"delta": "http://127.0.0.1:1/x", "kenh": {}}),
    );
    assert!(e.contains("`delta`"), "{e}");
}

#[test]
fn nh_14_a_channel_that_fails_keeps_its_mark_and_the_rest_goes_on() {
    let (rig, sv) = start(nen(vec![
        route(
            DELTA,
            "200 OK",
            json!({"value": [dong(7, "X")], "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=t1"}),
        ),
        route(KENH, "500 Internal Server Error", json!({})),
    ]));
    let r = chay(
        &rig,
        &sv,
        "doi",
        json!({"trang_thai": ["X"], "kenh": {"k1": MOC}}),
    );
    assert_eq!(r["don"].as_array().unwrap().len(), 1);
    assert_eq!(r["kenh"], json!({"k1": MOC}));
    assert!(
        r["loi_kenh"]["k1"].as_str().unwrap().contains("Graph 500"),
        "{r}"
    );
    // A channel without a mark only gets one: what is old already was read with its order.
    let (rig, sv) = start(nen(vec![
        route(
            DELTA,
            "200 OK",
            json!({"value": [], "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=t1"}),
        ),
        route(
            KENH,
            "200 OK",
            json!({"value": [bai("c1", "2026-12-15T00:00:05Z")]}),
        ),
    ]));
    let r = chay(&rig, &sv, "doi", json!({"kenh": {"k1": null}}));
    assert_eq!(r["kenh"], json!({"k1": MOC + 5000}));
    assert_eq!(r["chuoi_moi"], json!([]));
}

#[test]
fn nh_15_throttling_says_how_long_to_wait() {
    let (rig, sv) = start(nen(vec![
        route(DELTA, "429 Too Many Requests", json!({})).header("Retry-After", "77"),
    ]));
    let e = loi(&rig, &sv, "doi", json!({"kenh": {}}));
    assert!(e.contains("thử lại sau 77 giây"), "{e}");
    assert_eq!(dem(&sv, DELTA), 1, "not asked again by itself");
}

/// A download of an attachment of order 7.
fn viec(ten: &str, dich: &Path) -> Value {
    json!({"loai": "don", "duong_dan": format!("/sites/A/Lists/B/Attachments/7/{ten}"), "dich": dich.to_string_lossy()})
}

#[test]
fn nh_16_a_download_replaces_the_file_whole_or_not_at_all() {
    let (rig, sv) = start(nen(vec![]));
    let noi = rig.workspace();
    let (a, b) = (noi.join("a.pdf"), noi.join("b.dxf"));
    std::fs::write(&a, "bản cũ").unwrap();
    std::fs::write(&b, "bản cũ").unwrap();
    // b.dxf has a size but its bytes cannot be read.
    let r = chay(
        &rig,
        &sv,
        "tai",
        json!({"viec": [viec("b.dxf", &b), viec("a.pdf", &a)]}),
    );
    let kq = r["ket_qua"].as_array().unwrap();
    assert!(kq[0]["loi"].is_string(), "{r}");
    assert_eq!(
        kq[1]["loi"],
        Value::Null,
        "one failure does not stop the others"
    );
    assert_eq!(std::fs::read(&a).unwrap(), b"PDF-BYTES-OF-A");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "bản cũ");
    let con: Vec<String> = cac_tep(&noi)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(con.len(), 2, "no half file stays: {con:?}");
    // The same version again: nothing is downloaded.
    let dau = kq[1]["dau"].clone();
    assert!(dau.is_string());
    let mut v = viec("a.pdf", &a);
    v["dau"] = dau;
    let truoc = yeu_cau(&sv, TEP_SP)
        .iter()
        .filter(|q| q.contains("$value"))
        .count();
    let r = chay(&rig, &sv, "tai", json!({"viec": [v]}));
    assert_eq!(r["ket_qua"][0]["khong_doi"], true);
    assert_eq!(
        yeu_cau(&sv, TEP_SP)
            .iter()
            .filter(|q| q.contains("$value"))
            .count(),
        truoc
    );
}

#[test]
fn nh_17_a_file_over_the_limit_is_named_not_downloaded() {
    let to = |dai: &str| {
        route(
            TEP_SP,
            "200 OK",
            json!({"Length": dai, "TimeLastModified": "2026-12-01T08:00:00Z"}),
        )
        .contains("a.pdf')?$select")
    };
    // As many bytes as the server declares: a file that comes short is refused (nh_16).
    let noi_dung = raw(TEP_SP, &"x".repeat(104_857_601)).contains("a.pdf')/$value");
    let (rig, sv) = start(nen(vec![noi_dung, to("104857601")]));
    let a = rig.workspace().join("a.pdf");
    let r = chay(
        &rig,
        &sv,
        "tai",
        json!({"toi_da": 104_857_600, "viec": [viec("a.pdf", &a)]}),
    );
    assert_eq!(
        (
            r["ket_qua"][0]["qua_lon"].clone(),
            r["ket_qua"][0]["kich_thuoc"].clone()
        ),
        (json!(true), json!(104_857_601))
    );
    assert!(!a.exists());
    // Without a limit (a click) it is downloaded, also over 25 MB.
    let r = chay(&rig, &sv, "tai", json!({"viec": [viec("a.pdf", &a)]}));
    assert_eq!(r["ket_qua"][0]["loi"], Value::Null, "{r}");
    assert!(a.is_file());
}

#[test]
fn nh_18_a_file_of_a_message() {
    let (rig, sv) = start(nen(vec![
        raw("GET /v1.0/shares/", "DXF-BYTES").contains("/driveItem/content"),
        route(
            "GET /v1.0/shares/",
            "200 OK",
            json!({"name": "bv.dxf", "size": 9, "eTag": "\"x,1\""}),
        ),
    ]));
    let dich = rig.workspace().join("tep-chat").join("bv.dxf");
    let v = json!({"loai": "chat", "url": "https://contoso.sharepoint.com/bv.dxf", "dich": dich.to_string_lossy()});
    let r = chay(&rig, &sv, "tai", json!({"viec": [v]}));
    assert_eq!(std::fs::read(&dich).unwrap(), b"DXF-BYTES");
    let mut v2 = v.clone();
    v2["dau"] = r["ket_qua"][0]["dau"].clone();
    let r = chay(&rig, &sv, "tai", json!({"viec": [v2]}));
    assert_eq!(r["ket_qua"][0]["khong_doi"], true);
    // Gone from the machine meanwhile: the mark alone does not count.
    std::fs::remove_file(&dich).unwrap();
    let mut v3 = v;
    v3["dau"] = r["ket_qua"][0]["dau"].clone();
    chay(&rig, &sv, "tai", json!({"viec": [v3]}));
    assert!(dich.is_file());
}

#[test]
fn nh_19_a_strange_target_is_refused_before_any_request() {
    let (rig, sv) = start(nen(vec![]));
    for dich in ["a.pdf", "../a.pdf", ""] {
        let e = loi(
            &rig,
            &sv,
            "tai",
            json!({"viec": [{"loai": "don", "duong_dan": "/x/a.pdf", "dich": dich}]}),
        );
        assert!(e.contains("`dich`"), "{dich}: {e}");
    }
    let trong = rig.workspace().join("..").join("a.pdf");
    assert!(loi(&rig, &sv, "tai", json!({"viec": [viec("a.pdf", &trong)]})).contains("`dich`"));
    let la = rig.workspace().join("a.pdf");
    assert!(
        loi(
            &rig,
            &sv,
            "tai",
            json!({"viec": [{"loai": "la", "dich": la.to_string_lossy()}]})
        )
        .contains("`loai`")
    );
    assert!(sv.requests().is_empty());
}

#[test]
fn nh_20_every_answer_names_its_account() {
    let (rig, sv) = start(nen(tra_loi_phan_ung()));
    for lenh in ["doc", "tep-ds", "chat-doc"] {
        assert_eq!(
            chay(&rig, &sv, lenh, json!({"don": "7"}))["tai_khoan_id"],
            "id-ai",
            "{lenh}"
        );
    }
    // Each right is asked for once, however many questions wait for it.
    let quyen: Vec<String> = yeu_cau(&sv, "POST /tenant/oauth2").into_iter().collect();
    assert_eq!(quyen.len(), 3 + 1 + 2, "doc 3, tep-ds 1, chat-doc 2");
    // An order that is gone keeps its reason.
    let (rig, sv) = start(nen(vec![route(
        DON7,
        "404 Not Found",
        json!({"error": {"code": "itemNotFound", "message": "x"}}),
    )]));
    let ra = chay_raw(&rig, &sv, "doc", &json!({"don": "7"}), &[]);
    assert!(String::from_utf8_lossy(&ra.stderr).contains("Graph 404"));
    let _: &Rig = &rig;
}

#[test]
fn nh_21_an_order_with_several_states_counts_for_each() {
    let (rig, sv) = start(nen(vec![route(
        DELTA,
        "200 OK",
        json!({"value": [dong(7, ";#Y;#X;#"), dong(8, ";#Y;#")], "@odata.deltaLink": "{URL}/v1.0/sites/s1/lists/l1/items/delta?token=t1"}),
    )]));
    let r = chay(&rig, &sv, "doi", json!({"trang_thai": ["X"], "kenh": {}}));
    let don = r["don"].as_array().unwrap();
    assert_eq!(don.len(), 1);
    assert_eq!(don[0]["trang_thai"], json!(["Y", "X"]));
}
