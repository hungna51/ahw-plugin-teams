//! G13 B2, BM-80 to BM-95: the order detail screen as a `form`, with the fake server.
//! The table is `docs/specs/G13-bieu-mau-chi-tiet/tests.md` of the AHW repo. All names, hosts
//! and ids here are invented.

use crate::support;

use serde_json::{Value, json};
use std::process::{Command, Stdio};
use support::{FakeServer, Rig, Route, route};

const CONTENTTYPES: &str = "GET /sites/A/_api/web/lists(guid'l1')/contenttypes";
const FIELDS: &str = "GET /sites/A/_api/web/lists(guid'l1')/fields";
/// Every right: all the bits of the `Low` word.
const DU_QUYEN: u64 = 4_294_967_295;
const PATCH: &str = "PATCH /v1.0/sites/s1/lists/l1/items/7/fields";
const ITEM: &str = "GET /v1.0/sites/s1/lists/l1/items/7?";
const A_PDF: &str = "/sites/A/Lists/B/Attachments/7/a.pdf";

const COT_GRAPH: &str = r#"{"value":[
  {"name":"Title","displayName":"Mã đơn","text":{}},
  {"name":"TT","displayName":"Trạng thái","choice":{"choices":["X","Y"]}},
  {"name":"DK","displayName":"Độ khó","number":{}},
  {"name":"HAN","displayName":"Hạn","dateTime":{"format":"dateOnly"}},
  {"name":"NL","displayName":"Người làm","personOrGroup":{}},
  {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}},
  {"name":"GHI","displayName":"Ghi chú","text":{"allowMultipleLines":true}},
  {"name":"NHAN","displayName":"Nhãn","choice":{"choices":["a","b","c"],"allowMultiple":true}},
  {"name":"GIO","displayName":"Giờ giao","dateTime":{"format":"dateTime"}},
  {"name":"teamsConversationMetadata","displayName":"teamsConversationMetadata","hidden":true,"text":{}}
]}"#;

/// Order 7 as the list holds it; times carry no zone, so the test does not depend on one.
fn muc_7() -> Value {
    let mut m = support::hanh_dong::item(7);
    let f = &mut m["fields"];
    f["HAN"] = json!("2026-12-20T00:00:00");
    f["GHI"] = json!("dòng 1\ndòng 2");
    f["NHAN"] = json!(["a", "b"]);
    f["GIO"] = json!("2026-12-20T09:30:00");
    m
}

/// The color of a pill, as SharePoint's own pill format writes it: a chain of conditions.
fn dinh_dang_mau(cot: &str, cap: &[(&str, &str)]) -> String {
    let mut chuoi = json!("");
    for (gia_tri, mau) in cap.iter().rev() {
        chuoi = json!({"operator": ":", "operands": [
            {"operator": "==", "operands": [format!("[${cot}]"), gia_tri]},
            format!("sp-css-backgroundColor-Bg{mau} sp-field-borderAllRegular"),
            chuoi,
        ]});
    }
    json!({"templateId": "BgColorChoicePill", "elmType": "div",
           "attributes": {"class": chuoi}})
    .to_string()
}

fn cot_rest(ten: &str, nhan: &str, loai: &str, them: Value) -> Value {
    let mut c = json!({"InternalName": ten, "Title": nhan, "TypeAsString": loai,
                       "ReadOnlyField": false, "Required": false, "RichText": false});
    for (k, v) in them.as_object().unwrap() {
        c[k] = v.clone();
    }
    c
}

fn cac_cot_rest() -> Value {
    json!({"value": [
        cot_rest("Title", "Mã đơn", "Text", json!({"Required": true})),
        cot_rest("TT", "Trạng thái", "Choice", json!({
            "CustomFormatter": dinh_dang_mau("TT", &[("X", "Green"), ("Y", "Red")])})),
        cot_rest("DK", "Độ khó", "Number", json!({})),
        cot_rest("HAN", "Hạn", "DateTime", json!({"DisplayFormat": 0})),
        cot_rest("NL", "Người làm", "User", json!({"CustomFormatter": json!(
            {"style": {"background-color": "#a1b2c3"}}).to_string()})),
        cot_rest("NC", "Người check", "UserMulti", json!({})),
        cot_rest("GHI", "Ghi chú", "Note", json!({})),
        cot_rest("NHAN", "Nhãn", "MultiChoice", json!({})),
        cot_rest("GIO", "Giờ giao", "DateTime", json!({"DisplayFormat": 1})),
        cot_rest("TH", "Thợ phụ", "Text", json!({"ReadOnlyField": true})),
    ]})
}

fn loai_noi_dung() -> Value {
    let dau = json!({"elmType": "div", "style": {"background-color": "#0b6a0b"}, "children": [
        {"elmType": "div", "txtContent": "Đơn hàng"},
        {"elmType": "div", "txtContent": "='No. ' + [$Title]"},
    ]});
    let than = json!({"sections": [
        {"displayname": "Chung", "fields": ["Mã đơn", "Trạng thái", "Độ khó", "Hạn", "Thợ phụ"]},
        {"displayname": "Người", "fields": ["Người làm", "Người check", "Ghi chú", "Nhãn", "Giờ giao"]},
    ]});
    json!({"value": [{"Name": "Item", "ClientFormCustomFormatter": json!({
        "headerJSONFormatter": dau.to_string(),
        "bodyJSONFormatter": than.to_string(),
        "footerJSONFormatter": "{}",
    }).to_string()}]})
}

/// What the account may do with item 7: the `Low` word of its base permissions.
fn quyen(low: u64) -> Route {
    route(
        "GET /sites/A/_api/web/lists(guid'l1')/items(7)/effectiveBasePermissions",
        "200 OK",
        json!({"High": 2147483647, "Low": low}),
    )
}

fn tuy_chinh(quyen: Route) -> Vec<Route> {
    vec![
        route(
            "GET /v1.0/teams/g1/channels/k1/members",
            "200 OK",
            json!({"value": [
                {"displayName": "Nguyễn Văn A", "userId": "u1", "email": "n1@example.com"},
                {"displayName": "Trần Thị B", "userId": "u2", "email": "n2@example.com"}
            ]}),
        ),
        support::hanh_dong::raw("GET /v1.0/sites/s1/lists/l1/columns", COT_GRAPH),
        route(ITEM, "200 OK", muc_7()),
        route(CONTENTTYPES, "200 OK", loai_noi_dung()),
        route(FIELDS, "200 OK", cac_cot_rest()),
        quyen,
    ]
}

/// The routes of the detail screen: the shared fixture with ours in front of it.
fn bm_routes(quyen: Route) -> Vec<Route> {
    let mut rs = support::hanh_dong::routes(support::hanh_dong::token_ok());
    rs.splice(1..1, tuy_chinh(quyen));
    rs
}

fn ghi_them(rs: &mut Vec<Route>, them: Vec<Route>) {
    rs.splice(1..1, them);
}

fn dung(rs: Vec<Route>) -> (Rig, FakeServer) {
    support::hanh_dong::rig(rs)
}

fn chay(
    rig: &Rig,
    url: &str,
    args: &[&str],
    stdin: &Value,
    env: &[(&str, &str)],
) -> std::process::Output {
    use std::io::Write;
    let mut c: Command = rig.command();
    c.args(args)
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", url)
        .env("AHW_TEAMS_GRAPH_URL", url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let mut con = c.spawn().unwrap();
    con.stdin
        .take()
        .unwrap()
        .write_all(stdin.to_string().as_bytes())
        .unwrap();
    con.wait_with_output().unwrap()
}

fn chay_ok(rig: &Rig, url: &str, args: &[&str], stdin: &Value, env: &[(&str, &str)]) -> Value {
    let out = chay(rig, url, args, stdin, env);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("SECRET-TOKEN"), "token in stdout");
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("bad json {e}: {stdout}"))
}

fn mo_chi_tiet(rig: &Rig, url: &str) -> Value {
    chay_ok(
        rig,
        url,
        &["tab", "chi-tiet", "N1", "AI"],
        &json!({"row": "7"}),
        &[],
    )
}

fn form(man_hinh: &Value) -> &Value {
    &man_hinh["sections"][0]
}

fn cac_o(man_hinh: &Value) -> Vec<&Value> {
    form(man_hinh)["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["fields"].as_array().unwrap())
        .collect()
}

fn o<'a>(man_hinh: &'a Value, ten: &str) -> &'a Value {
    cac_o(man_hinh)
        .into_iter()
        .find(|f| f["name"] == ten)
        .unwrap_or_else(|| panic!("no field `{ten}` in {}", form(man_hinh)))
}

/// The command of a button (without the program), from the screen or its frames.
fn lenh_cua<'a>(man_hinh: &'a Value, nhan: &str) -> Vec<&'a str> {
    let mut hd: Vec<&Value> = man_hinh["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    for s in man_hinh["sections"].as_array().into_iter().flatten() {
        hd.extend(s["actions"].as_array().into_iter().flatten());
    }
    let a = hd
        .into_iter()
        .find(|a| a["label"] == nhan)
        .unwrap_or_else(|| panic!("no button `{nhan}`"));
    dau_lenh(&a["command"])
}

fn dau_lenh(c: &Value) -> Vec<&str> {
    c.as_array()
        .unwrap()
        .iter()
        .skip(1)
        .filter_map(Value::as_str)
        .collect()
}

fn dem(sv: &FakeServer, dau: &str) -> usize {
    sv.requests().iter().filter(|r| r.starts_with(dau)).count()
}

#[test]
fn bm_80_the_first_frame_is_the_form_and_files_and_thread_stay_below() {
    let (rig, sv) = dung(bm_routes(quyen(DU_QUYEN)));
    let m = mo_chi_tiet(&rig, &sv.url);
    let cac: Vec<(&str, &str)> = m["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["view"].as_str().unwrap(),
                s["title"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(cac[0].0, "form", "{cac:?}");
    assert!(
        cac.iter()
            .any(|(v, t)| *v == "table" && *t == "Tệp đính kèm"),
        "{cac:?}"
    );
    let thread = cac
        .iter()
        .position(|(v, _)| *v == "thread")
        .expect("thread frame");
    assert!(thread > 0 && cac.len() <= 12, "{cac:?}");
}

#[test]
fn bm_81_fields_follow_the_form_format_in_order_kind_and_value() {
    let (rig, sv) = dung(bm_routes(quyen(DU_QUYEN)));
    let m = mo_chi_tiet(&rig, &sv.url);
    let f = form(&m);
    assert_eq!(f["header"]["title"], "No. AB-7");
    assert_eq!(f["header"]["subtitle"], "Đơn hàng");
    assert_eq!(f["header"]["color"], "#0b6a0b");
    let tieu_de: Vec<&str> = f["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["title"].as_str().unwrap())
        .collect();
    assert_eq!(tieu_de, ["Chung", "Người"]);
    let theo: Vec<(&str, &str)> = cac_o(&m)
        .iter()
        .map(|x| (x["name"].as_str().unwrap(), x["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        theo,
        [
            ("Title", "text"),
            ("TT", "choice"),
            ("DK", "number"),
            ("HAN", "date"),
            ("TH", "text"),
            ("NL", "person"),
            ("NC", "person"),
            ("GHI", "multiline"),
            ("NHAN", "multichoice"),
            ("GIO", "datetime"),
            ("__tep", "files"),
        ]
    );
    assert_eq!(o(&m, "Title")["label"], "Mã đơn");
    assert_eq!(o(&m, "Title")["value"], "AB-7");
    assert_eq!(o(&m, "TT")["value"], "X");
    assert_eq!(o(&m, "DK")["value"], 1);
    assert_eq!(o(&m, "HAN")["value"], "2026-12-20");
    assert_eq!(o(&m, "NL")["value"], json!(["Nguyễn Văn A"]));
    assert_eq!(o(&m, "NC")["value"], json!(["Nguyễn Văn A", "Trần Thị B"]));
    assert_eq!(o(&m, "GHI")["value"], "dòng 1\ndòng 2");
    assert_eq!(o(&m, "NHAN")["value"], json!(["a", "b"]));
    assert_eq!(o(&m, "GIO")["value"], "2026-12-20T09:30");
    let tep = o(&m, "__tep");
    assert_eq!(
        tep["value"],
        json!([{"name": "a.pdf", "value": A_PDF}, {"name": "b.dxf", "value": "/sites/A/Lists/B/Attachments/7/b.dxf"}])
    );
}

#[test]
fn bm_82_choices_carry_the_colour_of_the_column_format() {
    let (rig, sv) = dung(bm_routes(quyen(DU_QUYEN)));
    let m = mo_chi_tiet(&rig, &sv.url);
    let mau = |ten: &str| -> Vec<(String, String)> {
        o(&m, ten)["choices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["value"].as_str().unwrap().into(),
                    c["color"].as_str().unwrap().into(),
                )
            })
            .collect()
    };
    let doi = |a: &[(&str, &str)]| -> Vec<(String, String)> {
        a.iter()
            .map(|(x, y)| (x.to_string(), y.to_string()))
            .collect()
    };
    assert_eq!(mau("TT"), doi(&[("X", "#8AD28A"), ("Y", "#EF7B7B")]));
    // No colour format: the neutral colour, for every choice.
    let tr = "#E1DFDD";
    assert_eq!(mau("NHAN"), doi(&[("a", tr), ("b", tr), ("c", tr)]));
}

#[test]
fn bm_83_an_account_that_may_edit_gets_editable_fields_except_read_only_columns() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let m = mo_chi_tiet(&rig, &sv.url);
    for ten in ["Title", "TT", "DK", "HAN", "NL", "NC", "GHI", "NHAN", "GIO"] {
        assert_eq!(o(&m, ten)["editable"], true, "{ten}");
    }
    assert_eq!(o(&m, "TH")["editable"], false);
    assert_eq!(o(&m, "__tep")["editable"], false);
    assert_eq!(form(&m)["save"]["command"][0], "teams-plugin.exe");
}

#[test]
fn bm_84_no_right_or_an_unreadable_right_makes_every_field_read_only_with_a_reason() {
    // View-only: the edit bit (4) is off.
    let (rig, sv) = dung(bm_routes(quyen(1)));
    let m = mo_chi_tiet(&rig, &sv.url);
    assert!(
        cac_o(&m).iter().all(|x| x["editable"] == false),
        "{}",
        form(&m)
    );
    assert!(m.to_string().contains("không có quyền sửa"), "{m}");

    // The right cannot be read: same, and the reason says so.
    let mut rs = bm_routes(quyen(4));
    ghi_them(
        &mut rs,
        vec![route(
            "GET /sites/A/_api/web/lists(guid'l1')/items(7)/effectiveBasePermissions",
            "403 Forbidden",
            json!({"error": {"message": "khong doc duoc"}}),
        )],
    );
    let (rig, sv) = dung(rs);
    let m = mo_chi_tiet(&rig, &sv.url);
    assert!(
        cac_o(&m).iter().all(|x| x["editable"] == false),
        "{}",
        form(&m)
    );
    assert!(m.to_string().contains("Không đọc được quyền sửa"), "{m}");
}

#[test]
fn bm_85_person_choices_are_the_channel_members_as_for_tag_a_person() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let m = mo_chi_tiet(&rig, &sv.url);
    let ten = |tu: &Value| -> Vec<String> {
        tu["choices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["value"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ten(o(&m, "NL")), ["Nguyễn Văn A", "Trần Thị B"]);
    let tag = m["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["actions"].as_array().into_iter().flatten())
        .find(|a| a["label"] == "Gửi tin")
        .unwrap()["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "tag")
        .unwrap()
        .to_string();
    for ai in ten(o(&m, "NL")) {
        assert!(tag.contains(&ai), "{ai} is not in {tag}");
    }
    // The colour of the person column's format is the colour of its cards.
    assert_eq!(o(&m, "NL")["choices"][0]["color"], "#a1b2c3");
}

#[test]
fn bm_86_a_required_column_is_a_required_field() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let m = mo_chi_tiet(&rig, &sv.url);
    assert_eq!(o(&m, "Title")["required"], true);
    assert_eq!(o(&m, "TT")["required"], false);
}

#[test]
fn bm_87_the_header_link_opens_the_item_on_the_list() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let m = mo_chi_tiet(&rig, &sv.url);
    assert_eq!(
        form(&m)["header"]["link"],
        format!("{}/sites/A/Lists/B/DispForm.aspx?ID=7", sv.url)
    );
}

fn luu_routes() -> Vec<Route> {
    let mut rs = bm_routes(quyen(4));
    ghi_them(
        &mut rs,
        vec![
            route(PATCH, "200 OK", json!({"TT": "Y"})),
            route(
                "POST /sites/A/_api/web/ensureuser",
                "200 OK",
                json!({"Id": 16}),
            )
            .contains("n2@example.com"),
        ],
    );
    rs
}

fn lenh_luu(m: &Value) -> Vec<&str> {
    dau_lenh(&form(m)["save"]["command"])
}

fn thanh_ghi(sv: &FakeServer) -> Vec<String> {
    sv.requests()
        .into_iter()
        .filter(|r| r.starts_with(PATCH))
        .collect()
}

#[test]
fn bm_88_save_sends_only_the_columns_in_inputs_and_names_the_account() {
    let (rig, sv) = dung(luu_routes());
    let m = mo_chi_tiet(&rig, &sv.url);
    let lenh = lenh_luu(&m);
    assert_eq!(&lenh[..2], ["tab", "chi-tiet"]);
    assert!(lenh.contains(&"luu") && lenh.contains(&"7"), "{lenh:?}");
    let kq = chay_ok(
        &rig,
        &sv.url,
        &lenh,
        &json!({"inputs": {
            "TT": "Y", "NHAN": ["b", "c"], "NL": ["Trần Thị B"], "GIO": "2026-12-21T10:00"}}),
        &[],
    );
    let ghi = thanh_ghi(&sv);
    assert_eq!(ghi.len(), 1, "{ghi:?}");
    let g = &ghi[0];
    assert!(g.contains("\"TT\":\"Y\""), "{g}");
    assert!(g.contains("\"NHAN\":[\"b\",\"c\"]"), "{g}");
    assert!(g.contains("\"NLLookupId\":\"16\""), "{g}");
    assert!(g.contains("\"GIO\":\"2026-12-2"), "{g}");
    for khong in [
        "\"DK\"",
        "\"HAN\"",
        "\"GHI\"",
        "\"Title\"",
        "\"NCLookupId\"",
    ] {
        assert!(!g.contains(khong), "{khong} was not in inputs: {g}");
    }
    assert!(kq.to_string().contains("tài khoản `AI`"), "{kq}");
    assert_eq!(form(&kq)["groups"][0]["title"], "Chung");
}

#[test]
fn bm_89_a_null_value_empties_the_column() {
    let (rig, sv) = dung(luu_routes());
    let m = mo_chi_tiet(&rig, &sv.url);
    chay_ok(
        &rig,
        &sv.url,
        &lenh_luu(&m),
        &json!({"inputs": {"GHI": null, "NHAN": null, "NL": null, "DK": null}}),
        &[],
    );
    let g = &thanh_ghi(&sv)[0];
    assert!(g.contains("\"GHI\":null"), "{g}");
    assert!(g.contains("\"DK\":null"), "{g}");
    assert!(g.contains("\"NHAN\":[]"), "{g}");
    assert!(g.contains("\"NLLookupId\":null"), "{g}");
}

#[test]
fn bm_90_after_save_the_screen_is_read_again_from_sharepoint_without_the_cache() {
    // The first run fills the format cache.
    let (rig, sv1) = dung(bm_routes(quyen(4)));
    let m1 = mo_chi_tiet(&rig, &sv1.url);
    assert_eq!(dem(&sv1, CONTENTTYPES), 1);

    let mut moi = muc_7();
    moi["fields"]["TT"] = json!("Y");
    let mut rs = luu_routes();
    // The write reads the item once (old); the screen after it reads the new one.
    ghi_them(
        &mut rs,
        vec![
            route(ITEM, "200 OK", muc_7()).once(),
            route(ITEM, "200 OK", moi),
        ],
    );
    let sv2 = FakeServer::start(rs);
    rig.seed_sources(&sv2.url);
    let m = chay_ok(
        &rig,
        &sv2.url,
        &lenh_luu(&m1),
        &json!({"inputs": {"TT": "Y"}}),
        &[],
    );
    assert_eq!(
        o(&m, "TT")["value"],
        "Y",
        "the screen is the item read after the write"
    );
    let rq = sv2.requests();
    let ghi = rq.iter().position(|r| r.starts_with(PATCH)).expect("PATCH");
    let sau = |dau: &str| rq.iter().skip(ghi).any(|r| r.starts_with(dau));
    assert!(sau(ITEM), "the item is read again");
    assert!(sau(CONTENTTYPES), "format read again, not from the cache");
    assert!(sau(FIELDS));
}

#[test]
fn bm_91_sharepoint_refusing_the_save_exits_with_its_message_and_writes_nothing_else() {
    let mut rs = luu_routes();
    ghi_them(
        &mut rs,
        vec![route(
            PATCH,
            "400 Bad Request",
            json!({"error": {"code": "-1", "message": {"value": "Giá trị không hợp lệ cho Độ khó"}}}),
        )],
    );
    let (rig, sv) = dung(rs);
    let m = mo_chi_tiet(&rig, &sv.url);
    let kq = chay(
        &rig,
        &sv.url,
        &lenh_luu(&m),
        &json!({"inputs": {"DK": 5}}),
        &[],
    );
    assert!(!kq.status.success());
    let loi = String::from_utf8_lossy(&kq.stderr);
    assert!(
        loi.contains("Giá trị không hợp lệ cho Độ khó") || loi.contains("400"),
        "{loi}"
    );
    let khac: Vec<String> = sv
        .requests()
        .into_iter()
        .filter(|r| {
            ["POST ", "PUT ", "DELETE ", "PATCH "]
                .iter()
                .any(|v| r.starts_with(v))
                && !r.starts_with("POST /tenant/oauth2")
        })
        .collect();
    assert_eq!(khac.len(), 1, "only the refused PATCH: {khac:?}");
    assert!(khac[0].starts_with(PATCH));
}

fn bytes_tai(sv: &FakeServer) -> usize {
    sv.requests()
        .iter()
        .filter(|r| r.contains("$value"))
        .count()
}

#[test]
fn bm_92_open_file_downloads_once_and_returns_the_path() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let tai = rig.dir.path().join("tai");
    let env = [("AHW_SETTING_THU_MUC_TAI", tai.to_str().unwrap())];
    let m = mo_chi_tiet(&rig, &sv.url);
    let mo = dau_lenh(&o(&m, "__tep")["open"]["command"]).to_vec();
    assert!(mo.contains(&"mo-tep") && mo.contains(&"7"), "{mo:?}");
    let stdin = json!({"file": A_PDF});

    let kq = chay_ok(&rig, &sv.url, &mo, &stdin, &env);
    let da_tai = tai.join("a.pdf");
    assert_eq!(std::fs::read(&da_tai).unwrap(), b"PDF-BYTES-OF-A");
    let dich = da_tai.to_string_lossy().replace('\\', "\\\\");
    assert!(kq.to_string().contains(&dich), "{kq}");
    // The path is also a file of a message, which the app opens in the Files pane.
    let tep_tin = kq["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["messages"].as_array().into_iter().flatten())
        .flat_map(|t| t["files"].as_array().into_iter().flatten())
        .find(|f| f["name"] == "a.pdf" && f["path"].is_string())
        .expect("a file with a path");
    assert_eq!(tep_tin["path"].as_str().unwrap(), da_tai.to_str().unwrap());
    assert_eq!(bytes_tai(&sv), 1);

    // Second time: the file is there, nothing is downloaded again.
    let kq2 = chay_ok(&rig, &sv.url, &mo, &stdin, &env);
    assert!(kq2.to_string().contains(&dich), "{kq2}");
    assert_eq!(bytes_tai(&sv), 1, "bytes downloaded once");
    assert!(!tai.join("a (1).pdf").exists());
}

#[test]
fn bm_93_old_info_frame_and_columns_table_are_gone_and_the_edit_button_stays() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let m = mo_chi_tiet(&rig, &sv.url);
    let tieu_de: Vec<&str> = m["sections"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["title"].as_str())
        .collect();
    assert!(!tieu_de.contains(&"Thông tin & Sửa đơn"), "{tieu_de:?}");
    assert!(!tieu_de.contains(&"Cột của đơn"), "{tieu_de:?}");
    assert!(lenh_cua(&m, "Sửa đơn").contains(&"sua"));
    assert!(lenh_cua(&m, "Làm mới").contains(&"lam-moi"));
    assert!(lenh_cua(&m, "Đổi tài khoản").contains(&"doi-tk"));
}

#[test]
fn bm_94_refresh_reads_the_format_again_but_a_plain_open_uses_the_cache() {
    let (rig, sv) = dung(bm_routes(quyen(4)));
    let m = mo_chi_tiet(&rig, &sv.url);
    mo_chi_tiet(&rig, &sv.url);
    let ct = CONTENTTYPES;
    assert_eq!(dem(&sv, ct), 1, "second open used the cache");
    let lm = lenh_cua(&m, "Làm mới");
    chay_ok(&rig, &sv.url, &lm, &json!({}), &[]);
    assert_eq!(dem(&sv, ct), 2, "refresh reads the format again");
    assert_eq!(dem(&sv, FIELDS), 2);
}

#[test]
fn bm_95_the_repo_scan_finds_nothing_private() {
    let goc = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(kq) = Command::new("node")
        .args(["tools/scan-private.mjs"])
        .current_dir(&goc)
        .output()
    else {
        eprintln!("node is not installed: the scan is run by the CI step");
        return;
    };
    assert!(
        kq.status.success(),
        "{}{}",
        String::from_utf8_lossy(&kq.stdout),
        String::from_utf8_lossy(&kq.stderr)
    );
}
