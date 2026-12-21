//! CS-01..CS-12 (`specs/g16-b7-tests.md`): the commands of the order window,
//! `teams-plugin tab cua-so-don <lenh>`. Fake server only; all names, hosts and ids are invented.

mod support;

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Output, Stdio};
use support::hanh_dong::{COT, META, raw, routes, token_ok};
use support::{FakeServer, Rig, Route, route};

const FIELDS: &str = "GET /sites/A/_api/web/lists(guid'l1')/fields";
const CONTENTTYPES: &str = "GET /sites/A/_api/web/lists(guid'l1')/contenttypes";
const QUYEN: &str = "GET /sites/A/_api/web/lists(guid'l1')/items(7)/effectiveBasePermissions";
const META2: &str = r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"internal-1"},{"conversationId":"c2","channelId":"k1","teamId":"internal-1"}]}"#;

fn rest_cot() -> Vec<Route> {
    let f = |n: &str, t: &str, extra: Value| {
        let mut v = json!({"InternalName": n, "Title": n, "TypeAsString": t, "Hidden": false});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    vec![
        route(CONTENTTYPES, "200 OK", json!({"value": []})),
        route(
            FIELDS,
            "200 OK",
            json!({"value": [
                f("Title", "Text", json!({"Title": "Mã đơn"})),
                f("TT", "Choice", json!({"Title": "Trạng thái", "Choices": ["X", "Y"]})),
                f("DK", "Number", json!({"Title": "Độ khó"})),
                f("HAN", "DateTime", json!({"Title": "Hạn", "DisplayFormat": 0})),
                f("NL", "User", json!({"Title": "Người làm"})),
                f("NC", "UserMulti", json!({"Title": "Người check", "AllowMultipleValues": true})),
            ]}),
        ),
    ]
}

fn tin(id: &str, gio: &str, id_nguoi: &str, ai: &str, html: &str) -> Value {
    json!({"id": id, "messageType": "message", "createdDateTime": format!("2026-12-15T0{gio}:00:00Z"),
        "from": {"user": {"id": id_nguoi, "displayName": ai}},
        "body": {"contentType": "html", "content": html}, "attachments": [], "reactions": []})
}

/// Order 7 with two threads in the Teams column, plus the write side the window needs.
fn nen(them: Vec<Route>) -> Vec<Route> {
    let mut r = them;
    let mut muc7 = support::hanh_dong::item(7);
    muc7["fields"]["teamsConversationMetadata_x"] = json!(META2);
    muc7["fields"]["CHUOI2"] = json!(META);
    r.push(route(
        "GET /v1.0/sites/s1/lists/l1/items/7?",
        "200 OK",
        muc7,
    ));
    // A calculated column, which the window must refuse to write.
    let cot = COT.replace(
        r#"{"name":"teamsConversationMetadata""#,
        r#"{"name":"CAL","displayName":"Tính","calculated":{}},{"name":"teamsConversationMetadata""#,
    );
    r.push(raw("GET /v1.0/sites/s1/lists/l1/columns", &cot));
    r.extend(rest_cot());
    r.extend([
        route(QUYEN, "200 OK", json!({"Low": "2147483647", "High": "2147483647"})),
        route(
            "GET /v1.0/teams/g1/channels/k1/members",
            "200 OK",
            json!({"value": [
                {"displayName": "Nguyễn Văn A", "userId": "id-nguoi", "email": "a@example.com"},
                {"displayName": "Trần Thị B", "userId": "aad-b", "email": "b@example.com"},
            ]}),
        ),
        route("POST /sites/A/_api/web/ensureuser", "200 OK", json!({"Id": 16})).contains("b@example.com"),
        route("PATCH /v1.0/sites/s1/lists/l1/items/", "200 OK", json!({})),
        route(
            "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add",
            "200 OK",
            json!({"FileName": "moi.txt", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/moi.txt"}),
        ),
        route("DELETE /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/getByFileName", "200 OK", json!({})),
        route("GET /v1.0/teams/g1/channels/k1/filesFolder", "200 OK", json!({"id": "folder1", "parentReference": {"driveId": "d1"}})),
        route("POST /v1.0/drives/d1/items/folder1:/", "200 OK", json!({"uploadUrl": "{URL}/upload/u1"})).contains("createUploadSession"),
        route("PUT /upload/u1", "202 Accepted", json!({})).once(),
        route("PUT /upload/u1", "201 Created", json!({"name": "lon.bin", "webUrl": "https://contoso.sharepoint.com/x/lon.bin", "eTag": "\"{00000000-0000-0000-0000-00000000000B},1\""})),
        route("PUT /v1.0/drives/d1/items/folder1:/", "201 Created", json!({"name": "bv.dxf", "webUrl": "https://contoso.sharepoint.com/x/bv.dxf", "eTag": "\"{00000000-0000-0000-0000-00000000000A},1\""})),
        route("POST /v1.0/teams/g1/channels/k1/messages/c1/replies", "201 Created", json!({"id": "r1"})),
        route("POST /v1.0/teams/g1/channels/k1/messages/c2/replies", "201 Created", json!({"id": "r2"})),
        route("POST /v1.0/teams/g1/channels/k1/messages/c1/setReaction", "204 No Content", json!({})),
        route("POST /v1.0/teams/g1/channels/k1/messages/c1/replies/m3/setReaction", "204 No Content", json!({})),
        route("POST /v1.0/teams/g1/channels/k1/messages/c1/replies/m3/unsetReaction", "204 No Content", json!({})),
    ]);
    r.extend(routes(token_ok()));
    r
}

fn start(r: Vec<Route>) -> (Rig, FakeServer) {
    support::hanh_dong::rig(r)
}

fn chay_raw(rig: &Rig, sv: &FakeServer, lenh: &str, stdin: &Value, env: &[(&str, &str)]) -> Output {
    let mut child = rig
        .command()
        .envs(env.iter().copied())
        .args(["tab", "cua-so-don", lenh, "N1"])
        .env("AHW_SETTING_TENANT_ID", "tenant")
        .env("AHW_SETTING_CLIENT_ID", "client")
        .env("AHW_TEAMS_LOGIN_URL", &sv.url)
        .env("AHW_TEAMS_GRAPH_URL", &sv.url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let (o, e) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        !o.contains("SECRET-TOKEN") && !e.contains("SECRET-TOKEN"),
        "token leaked"
    );
    out
}

fn chay(rig: &Rig, sv: &FakeServer, lenh: &str, stdin: Value) -> Value {
    let out = chay_raw(rig, sv, lenh, &stdin, &[]);
    assert!(
        out.status.success(),
        "{lenh}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn loi(rig: &Rig, sv: &FakeServer, lenh: &str, stdin: Value) -> String {
    let out = chay_raw(rig, sv, lenh, &stdin, &[]);
    assert!(!out.status.success(), "{lenh} should fail");
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn yeu_cau(sv: &FakeServer, dau: &str) -> Vec<String> {
    sv.requests()
        .into_iter()
        .filter(|r| r.starts_with(dau))
        .collect()
}

fn than(yc: &str) -> Value {
    serde_json::from_str(yc.split("\r\n\r\n").nth(1).unwrap_or("")).unwrap_or(Value::Null)
}

fn truong<'a>(r: &'a Value, ten: &str) -> &'a Value {
    r["form"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["fields"].as_array().unwrap())
        .find(|f| f["name"] == ten)
        .unwrap_or_else(|| panic!("no field {ten} in {r}"))
}

#[test]
fn cs_01_doc_gives_values_types_and_permission() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(r["don"]["ma"], "AB-7");
    assert_eq!(r["don"]["etag"], "e7");
    assert_eq!(r["quyen"]["sua"], true);
    let tt = truong(&r, "TT");
    assert_eq!(
        (
            tt["kind"].clone(),
            tt["value"].clone(),
            tt["editable"].clone()
        ),
        (json!("choice"), json!("X"), json!(true))
    );
    assert_eq!(truong(&r, "DK")["kind"], "number");
    assert_eq!(truong(&r, "HAN")["kind"], "date");
    assert_eq!(truong(&r, "NL")["kind"], "person");
    assert!(
        truong(&r, "NL")["choices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["value"] == "Trần Thị B")
    );
    // The column definitions follow the contract of the Orders tab.
    let cot = r["cot"].as_array().unwrap();
    let d = |t: &str| cot.iter().find(|c| c["ten"] == t).unwrap();
    assert_eq!(d("TT")["kieu"], "choice");
    assert_eq!(d("TT")["lua_chon"][1]["gia_tri"], "Y");
    assert_eq!(
        (d("NC")["kieu"].clone(), d("NC")["nhieu"].clone()),
        (json!("person"), json!(true))
    );
    assert!(
        r["form"].get("header").is_none(),
        "the banner and the red bar are gone"
    );
}

#[test]
fn cs_02_doc_without_the_right_is_read_only() {
    let (rig, sv) = start(nen(vec![route(
        QUYEN,
        "200 OK",
        json!({"Low": "1", "High": "0"}),
    )]));
    let r = chay(&rig, &sv, "doc", json!({"don": "7"}));
    assert_eq!(r["quyen"]["sua"], false);
    for g in r["form"]["groups"].as_array().unwrap() {
        for f in g["fields"].as_array().unwrap() {
            assert_eq!(f["editable"], false, "{f}");
        }
    }
    // Saving is refused before any write.
    let e = loi(&rig, &sv, "luu", json!({"don": "7", "cot": {"TT": "Y"}}));
    assert!(e.contains("quyền"), "{e}");
    assert!(yeu_cau(&sv, "PATCH ").is_empty());
}

#[test]
fn cs_03_luu_writes_only_the_changed_fields() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(
        &rig,
        &sv,
        "luu",
        json!({"don": "7", "cot": {"TT": "Y", "NL": "Trần Thị B"}}),
    );
    assert_eq!(r["da_sua"].as_array().unwrap().len(), 2);
    let p = yeu_cau(&sv, "PATCH /v1.0/sites/s1/lists/l1/items/7/fields");
    assert_eq!(p.len(), 1);
    let b = than(&p[0]);
    assert_eq!(b["TT"], "Y");
    assert_eq!(b["NLLookupId"], "16");
    for khac in ["HAN", "DK", "NCLookupId", "Title"] {
        assert!(b.get(khac).is_none(), "{khac} must not be written: {b}");
    }
    assert!(loi(&rig, &sv, "luu", json!({"don": "7", "cot": {}})).contains("Không có ô nào"));
}

#[test]
fn cs_04_tep_ds_has_name_size_and_time() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(&rig, &sv, "tep-ds", json!({"don": "7"}));
    let t = r["tep"].as_array().unwrap();
    assert_eq!(t.len(), 2);
    assert_eq!(
        (t[0]["ten"].clone(), t[0]["kich_thuoc"].clone()),
        (json!("a.pdf"), json!(14))
    );
    assert_eq!(t[1]["kich_thuoc"], 2048);
    assert_eq!(t[1]["thoi_gian"], "2026-12-02T08:00:00Z");
}

#[test]
fn cs_05_tep_them_sends_small_and_big_files_and_refuses_over_25_mb() {
    let (rig, sv) = start(nen(vec![]));
    let w = rig.workspace();
    std::fs::write(w.join("moi.txt"), "NOI-DUNG").unwrap();
    std::fs::write(w.join("rong.txt"), "").unwrap();
    let lon = std::fs::File::create(w.join("lon.bin")).unwrap();
    lon.set_len(25 * 1024 * 1024 + 1).unwrap();
    let p = |t: &str| w.join(t).to_string_lossy().to_string();
    let r = chay(
        &rig,
        &sv,
        "tep-them",
        json!({"don": "7", "tep": [p("moi.txt"), p("rong.txt"), p("lon.bin")]}),
    );
    assert_eq!(r["da_dinh"].as_array().unwrap().len(), 1);
    let bo = r["bo_qua"].as_array().unwrap();
    assert_eq!(bo.len(), 2);
    assert!(
        bo.iter()
            .any(|b| b["ly_do"] == "lon.bin lớn hơn 25 MB nên không đính kèm được")
    );
    assert_eq!(
        yeu_cau(
            &sv,
            "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add"
        )
        .len(),
        1
    );

    // 5 MB: still one call to SharePoint (its attachment API has no upload session).
    let (rig, sv) = start(nen(vec![]));
    let cinq = rig.workspace().join("nam.bin");
    std::fs::write(&cinq, vec![7u8; 5 * 1024 * 1024]).unwrap();
    let r = chay(
        &rig,
        &sv,
        "tep-them",
        json!({"don": "7", "tep": [cinq.to_string_lossy()]}),
    );
    assert_eq!(r["da_dinh"][0]["kich_thuoc"], 5 * 1024 * 1024);
    assert!(r["bo_qua"].as_array().unwrap().is_empty());
}

#[test]
fn cs_06_tep_xoa_deletes_by_name() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(&rig, &sv, "tep-xoa", json!({"don": "7", "ten": "a.pdf"}));
    assert_eq!(r["da_xoa"], "a.pdf");
    assert_eq!(yeu_cau(&sv, "DELETE /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/getByFileName('a.pdf')").len(), 1);
    assert!(loi(&rig, &sv, "tep-xoa", json!({"don": "7"})).contains("`ten`"));
}

fn tra_loi_phan_ung() -> Vec<Route> {
    let mut m2 = tin(
        "m2",
        "2",
        "id-ai",
        "Tài khoản AI",
        "<p>đã nhận <at id=\"0\">Trần Thị B</at></p><attachment id=\"z\"></attachment>",
    );
    m2["reactions"] = json!([
        {"reactionType": "like", "user": {"user": {"id": "id-ai", "displayName": "Tài khoản AI"}}},
        {"reactionType": "like", "user": {"user": {"id": "aad-b", "displayName": "Trần Thị B"}}},
        {"reactionType": "heart", "user": {"user": {"id": "aad-b", "displayName": "Trần Thị B"}}},
    ]);
    vec![
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": [m2, tin("m3", "3", "aad-b", "Trần Thị B", "<p>ok</p>")]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "200 OK",
            tin("c1", "1", "aad-b", "Trần Thị B", "<p>đơn mới</p>"),
        ),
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
fn cs_07_chat_doc_reads_two_threads_with_reactions() {
    let (rig, sv) = start(nen(tra_loi_phan_ung()));
    let r = chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    assert_eq!(
        r["bo_cam_xuc"],
        json!(["like", "heart", "laugh", "surprised", "sad", "angry"])
    );
    let ds = r["chuoi"].as_array().unwrap();
    assert_eq!(
        ds.iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["c1", "c2"]
    );
    let tin = ds[0]["tin"].as_array().unwrap();
    let m2 = tin.iter().find(|t| t["id"] == "m2").unwrap();
    assert_eq!(m2["la_toi"], true);
    assert_eq!(m2["nhac"], json!(["Trần Thị B"]));
    let like = &m2["cam_xuc"][0];
    assert_eq!(
        (
            like["loai"].clone(),
            like["so"].clone(),
            like["cua_toi"].clone()
        ),
        (json!("like"), json!(2), json!(true))
    );
    assert_eq!(m2["cam_xuc"][1]["cua_toi"], false);
    assert_eq!(
        tin.iter().find(|t| t["id"] == "m3").unwrap()["la_toi"],
        false
    );
    assert_eq!(ds[1]["tin"][0]["noi_dung"], "chuỗi hai");
}

#[test]
fn cs_07_chat_doc_keeps_replies_when_root_returns_404() {
    let routes = vec![
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1/replies",
            "200 OK",
            json!({"value": [tin("m2", "2", "aad-b", "Trần Thị B", "<p>vẫn còn</p>")]}),
        ),
        route(
            "GET /v1.0/teams/g1/channels/k1/messages/c1",
            "404 Not Found",
            json!({"error": {"code": "NotFound", "message": "UnknownError"}}),
        ),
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
    ];
    let (rig, sv) = start(nen(routes));
    let r = chay(&rig, &sv, "chat-doc", json!({"don": "7"}));
    let ds = r["chuoi"].as_array().unwrap();
    assert_eq!(ds.len(), 2);
    assert_eq!(ds[0]["tin"].as_array().unwrap().len(), 1);
    assert_eq!(ds[0]["tin"][0]["noi_dung"], "vẫn còn");
    assert_eq!(ds[1]["tin"][0]["noi_dung"], "chuỗi hai");
}

#[test]
fn cs_08_thread_columns_come_from_the_setting() {
    let (rig, sv) = start(nen(tra_loi_phan_ung()));
    let out = chay_raw(
        &rig,
        &sv,
        "chat-doc",
        &json!({"don": "7"}),
        &[("AHW_SETTING_COT_CHUOI", "CHUOI2")],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    let ds = r["chuoi"].as_array().unwrap();
    assert_eq!(ds.len(), 1);
    assert_eq!(
        (ds[0]["id"].clone(), ds[0]["cot"].clone()),
        (json!("c1"), json!("CHUOI2"))
    );
}

#[test]
fn cs_09_chat_gui_mentions_files_and_limits() {
    let (rig, sv) = start(nen(tra_loi_phan_ung()));
    let w = rig.workspace();
    let tep = |t: &str, dai: usize| {
        std::fs::write(w.join(t), vec![1u8; dai]).unwrap();
        w.join(t).to_string_lossy().to_string()
    };
    // To the second thread, with a mention.
    let r = chay(
        &rig,
        &sv,
        "chat-gui",
        json!({"don": "7", "chuoi": "c2", "noi_dung": "xin chào", "tag": ["Trần Thị B"]}),
    );
    assert_eq!(r["chuoi"], "c2");
    let p = yeu_cau(&sv, "POST /v1.0/teams/g1/channels/k1/messages/c2/replies");
    assert_eq!(p.len(), 1);
    let b = than(&p[0]);
    assert!(
        b["body"]["content"]
            .as_str()
            .unwrap()
            .contains("<at id=\"0\">Trần Thị B</at>")
    );
    assert_eq!(b["mentions"][0]["mentioned"]["user"]["id"], "aad-b");

    // Files only; and a 4 MB + 1 byte file goes through an upload session in two chunks.
    let f = tep("bv.dxf", 100);
    let lon = tep("lon.bin", 4 * 1024 * 1024 + 1);
    chay(&rig, &sv, "chat-gui", json!({"don": "7", "tep": [f, lon]}));
    let phien = yeu_cau(&sv, "PUT /upload/u1");
    assert_eq!(phien.len(), 2);
    assert!(
        phien[0]
            .to_ascii_lowercase()
            .contains("content-range: bytes 0-3276799/4194305")
    );
    assert!(
        phien[1]
            .to_ascii_lowercase()
            .contains("content-range: bytes 3276800-4194304/4194305")
    );
    assert!(
        phien
            .iter()
            .all(|x| !x.to_ascii_lowercase().contains("authorization:")),
        "an upload URL takes no token"
    );
    let p = yeu_cau(&sv, "POST /v1.0/teams/g1/channels/k1/messages/c1/replies");
    assert_eq!(p.len(), 1, "the first thread when none is named");
    assert_eq!(than(&p[0])["attachments"].as_array().unwrap().len(), 2);

    // Over the limits: nothing is sent.
    let antes = sv.requests().len();
    let tre = tep("tre.bin", 25 * 1024 * 1024 + 1);
    assert!(
        loi(&rig, &sv, "chat-gui", json!({"don": "7", "tep": [tre]}))
            .contains("lớn hơn 25 MB nên không đính kèm được")
    );
    let muoi_mot: Vec<String> = (0..11).map(|i| tep(&format!("t{i}.txt"), 1)).collect();
    assert!(loi(&rig, &sv, "chat-gui", json!({"don": "7", "tep": muoi_mot})).contains("tối đa 10"));
    assert_eq!(sv.requests().len(), antes);
    assert!(
        loi(
            &rig,
            &sv,
            "chat-gui",
            json!({"don": "7", "chuoi": "khong-co", "noi_dung": "x"})
        )
        .contains("khong-co")
    );
}

#[test]
fn cs_10_reactions_set_and_unset() {
    let (rig, sv) = start(nen(tra_loi_phan_ung()));
    chay(
        &rig,
        &sv,
        "chat-cam-xuc",
        json!({"don": "7", "chuoi": "c1", "tin": "c1", "loai": "like"}),
    );
    let p = yeu_cau(
        &sv,
        "POST /v1.0/teams/g1/channels/k1/messages/c1/setReaction",
    );
    assert_eq!(than(&p[0]), json!({"reactionType": "👍"}));
    chay(
        &rig,
        &sv,
        "chat-cam-xuc",
        json!({"don": "7", "chuoi": "c1", "tin": "m3", "loai": "heart"}),
    );
    assert_eq!(
        yeu_cau(
            &sv,
            "POST /v1.0/teams/g1/channels/k1/messages/c1/replies/m3/setReaction"
        )
        .len(),
        1
    );
    chay(
        &rig,
        &sv,
        "chat-cam-xuc",
        json!({"don": "7", "chuoi": "c1", "tin": "m3", "loai": "😀", "bat": false}),
    );
    assert_eq!(
        yeu_cau(
            &sv,
            "POST /v1.0/teams/g1/channels/k1/messages/c1/replies/m3/unsetReaction"
        )
        .len(),
        1
    );
    let e = loi(
        &rig,
        &sv,
        "chat-cam-xuc",
        json!({"don": "7", "chuoi": "c1", "tin": "m3", "loai": "😀"}),
    );
    assert!(e.contains("like, heart"), "{e}");
}

#[test]
fn cs_11_members_for_the_mention_list() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(&rig, &sv, "chat-thanh-vien", json!({}));
    assert_eq!(r["thanh_vien"].as_array().unwrap().len(), 2);
    let r = chay(&rig, &sv, "chat-thanh-vien", json!({"loc": "tran"}));
    assert_eq!(r["thanh_vien"][0]["ten"], "Trần Thị B");
    assert_eq!(r["thanh_vien"][0]["id"], "aad-b");
}

#[test]
fn cs_12_a_wrong_request_sends_nothing() {
    let (rig, sv) = start(nen(vec![]));
    assert!(loi(&rig, &sv, "doc", json!({})).contains("`don`"));
    assert!(loi(&rig, &sv, "khong-co", json!({"don": "7"})).contains("không có"));
    assert!(
        loi(
            &rig,
            &sv,
            "tep-them",
            json!({"don": "7", "tep": ["/khong/co/tep.txt"]})
        )
        .contains("Không đọc được")
    );
    assert!(sv.requests().is_empty());
}

#[test]
fn cs_13_luu_refuses_a_column_that_is_not_writable() {
    let (rig, sv) = start(nen(vec![]));
    let e = loi(&rig, &sv, "luu", json!({"don": "7", "cot": {"CAL": "x"}}));
    assert!(e.contains("không sửa"), "{e}");
    assert!(yeu_cau(&sv, "PATCH ").is_empty());
}

#[test]
fn cs_14_a_failing_session_is_retried_then_deleted_and_hides_its_url() {
    let upload = [
        route("PUT /upload/u1", "202 Accepted", json!({})).once(),
        route("PUT /upload/u1", "500 Internal Server Error", json!({})),
        route("DELETE /upload/u1", "204 No Content", json!({})),
    ];
    let (rig, sv) = start(nen(upload.into()));
    let lon = rig.workspace().join("lon.bin");
    std::fs::write(&lon, vec![1u8; 4 * 1024 * 1024 + 1]).unwrap();
    let e = loi(
        &rig,
        &sv,
        "chat-gui",
        json!({"don": "7", "tep": [lon.to_string_lossy()]}),
    );
    assert!(e.contains("Graph 500"), "{e}");
    assert_eq!(
        yeu_cau(&sv, "PUT /upload/u1").len(),
        4,
        "1 good chunk + 3 tries"
    );
    let del = yeu_cau(&sv, "DELETE /upload/u1");
    assert_eq!(del.len(), 1);
    assert!(!del[0].to_ascii_lowercase().contains("authorization:"));
    assert!(yeu_cau(&sv, "POST /v1.0/teams/g1/channels/k1/messages").is_empty());

    // A dead upload host: the error must not carry the (pre-authorized) address.
    let muc = [route(
        "POST /v1.0/drives/d1/items/folder1:/",
        "200 OK",
        json!({"uploadUrl": "http://127.0.0.1:1/BI-MAT-ABC"}),
    )
    .contains("createUploadSession")];
    let (rig, sv) = start(nen(muc.into()));
    let lon = rig.workspace().join("lon.bin");
    std::fs::write(&lon, vec![1u8; 4 * 1024 * 1024 + 1]).unwrap();
    let e = loi(
        &rig,
        &sv,
        "chat-gui",
        json!({"don": "7", "tep": [lon.to_string_lossy()]}),
    );
    assert!(
        e.contains("Lỗi kết nối") && !e.contains("BI-MAT-ABC"),
        "{e}"
    );
}

#[test]
fn cs_15_writes_fail_closed_on_the_permission() {
    let (rig, sv) = start(nen(vec![route(
        QUYEN,
        "500 Internal Server Error",
        json!({}),
    )]));
    std::fs::write(rig.workspace().join("moi.txt"), "X").unwrap();
    let tep = rig
        .workspace()
        .join("moi.txt")
        .to_string_lossy()
        .to_string();
    for (lenh, vao) in [
        ("luu", json!({"don": "7", "cot": {"TT": "Y"}})),
        ("tep-them", json!({"don": "7", "tep": [tep.clone()]})),
        ("tep-xoa", json!({"don": "7", "ten": "a.pdf"})),
    ] {
        let e = loi(&rig, &sv, lenh, vao);
        assert!(e.contains("Không đọc được quyền"), "{lenh}: {e}");
    }
    let (rig, sv) = start(nen(vec![route(QUYEN, "200 OK", json!({"Low": "1"}))]));
    for (lenh, vao) in [
        ("tep-them", json!({"don": "7", "tep": [tep]})),
        ("tep-xoa", json!({"don": "7", "ten": "a.pdf"})),
    ] {
        assert!(loi(&rig, &sv, lenh, vao).contains("không có quyền"));
    }
    for dau in ["PATCH ", "POST /sites", "DELETE "] {
        assert!(yeu_cau(&sv, dau).is_empty(), "{dau}");
    }
}

#[test]
fn cs_16_tep_mo_stays_in_the_folder_and_refuses_big_files() {
    let ds = route(
        "GET /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles",
        "200 OK",
        json!({"value": [
            {"FileName": "../x.pdf", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/x.pdf"},
            {"FileName": "big.bin", "ServerRelativeUrl": "/sites/A/Lists/B/Attachments/7/big.bin"},
        ]}),
    );
    let x = support::hanh_dong::raw(
        "GET /sites/A/_api/web/GetFileByServerRelativePath",
        "X-BYTES",
    )
    .contains("x.pdf')/$value");
    let x_info = route(
        "GET /sites/A/_api/web/GetFileByServerRelativePath",
        "200 OK",
        json!({"Length": "7", "TimeLastModified": "2026-12-01T08:00:00Z"}),
    )
    .contains("x.pdf");
    let big = route(
        "GET /sites/A/_api/web/GetFileByServerRelativePath",
        "200 OK",
        json!({"Length": "26214401", "TimeLastModified": "2026-12-01T08:00:00Z"}),
    )
    .contains("big.bin");
    let (rig, sv) = start(nen(vec![ds, x, x_info, big]));
    let tai = rig.dir.path().join("tai");
    let env = [("AHW_SETTING_THU_MUC_TAI", tai.to_str().unwrap())];
    let mo = |duong: &str| {
        chay_raw(
            &rig,
            &sv,
            "tep-mo",
            &json!({"don": "7", "duong_dan": duong}),
            &env,
        )
    };
    let out = mo("/sites/A/Lists/B/Attachments/7/x.pdf");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(std::fs::read(tai.join("x.pdf")).unwrap(), b"X-BYTES");
    assert!(!rig.dir.path().join("x.pdf").exists());
    assert!(
        r["duong_dan_may"]
            .as_str()
            .unwrap()
            .replace('\\', "/")
            .contains("/tai/x.pdf")
    );
    // The same name and size again: no second download.
    let r: Value =
        serde_json::from_slice(&mo("/sites/A/Lists/B/Attachments/7/x.pdf").stdout).unwrap();
    assert!(r["thong_bao"].as_str().unwrap().contains("đã có"), "{r}");
    assert_eq!(
        yeu_cau(&sv, "GET /sites/A/_api/web/GetFileByServerRelativePath")
            .iter()
            .filter(|q| q.contains("$value"))
            .count(),
        1
    );
    // Over 25 MB, not on the order, no key.
    let e =
        String::from_utf8_lossy(&mo("/sites/A/Lists/B/Attachments/7/big.bin").stderr).to_string();
    assert!(e.contains("lớn hơn 25 MB"), "{e}");
    assert!(String::from_utf8_lossy(&mo("/khac/y.pdf").stderr).contains("Không tìm thấy"));
    assert!(String::from_utf8_lossy(&mo("").stderr).contains("`duong_dan`"));
}

#[test]
fn cs_17_strict_arguments() {
    let (rig, sv) = start(nen(vec![]));
    let e = loi(
        &rig,
        &sv,
        "chat-cam-xuc",
        json!({"don": "7", "tin": "c1", "loai": "like", "bat": "false"}),
    );
    assert!(e.contains("`bat`"), "{e}");
    let e = loi(
        &rig,
        &sv,
        "chat-cam-xuc",
        json!({"don": "7", "tin": "c1", "loai": "like"}),
    );
    assert!(e.contains("`chuoi`"), "{e}");
    let e = loi(&rig, &sv, "chat-thanh-vien", json!({"toi_da": "5"}));
    assert!(e.contains("`toi_da`"), "{e}");
    assert!(loi(&rig, &sv, "chat-thanh-vien", json!({"toi_da": 0})).contains("`toi_da`"));
}

#[test]
fn cs_18_a_partial_attach_names_the_files_already_on_the_order() {
    let hai = [
        route(
            "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add",
            "200 OK",
            json!({"FileName": "mot.txt", "ServerRelativeUrl": "/x/mot.txt"}),
        )
        .contains("mot.txt")
        .once(),
        route(
            "POST /sites/A/_api/web/lists(guid'l1')/items(7)/AttachmentFiles/add",
            "500 Internal Server Error",
            json!({}),
        )
        .contains("hai.txt"),
    ];
    let (rig, sv) = start(nen(hai.into()));
    let w = rig.workspace();
    std::fs::write(w.join("mot.txt"), "1").unwrap();
    std::fs::write(w.join("hai.txt"), "2").unwrap();
    let p = |t: &str| w.join(t).to_string_lossy().to_string();
    let e = loi(
        &rig,
        &sv,
        "tep-them",
        json!({"don": "7", "tep": [p("mot.txt"), p("hai.txt")]}),
    );
    assert!(e.contains("đã đính trước đó: mot.txt"), "{e}");
}

#[test]
fn cs_19_a_new_thread_goes_to_the_first_configured_column() {
    let mut muc = support::hanh_dong::item(7);
    muc["fields"]["CHUOI2"] = json!("");
    let mut r = vec![route("GET /v1.0/sites/s1/lists/l1/items/7?", "200 OK", muc)];
    r.push(route(
        "POST /v1.0/teams/g1/channels/k1/messages",
        "201 Created",
        json!({"id": "c9"}),
    ));
    r.push(route(
        "GET /v1.0/teams/g1?",
        "200 OK",
        json!({"internalId": "internal-1"}),
    ));
    let (rig, sv) = start(nen(r));
    let out = chay_raw(
        &rig,
        &sv,
        "chat-gui",
        &json!({"don": "7", "noi_dung": "đầu tiên"}),
        &[("AHW_SETTING_COT_CHUOI", "CHUOI2")],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let p = yeu_cau(&sv, "PATCH /v1.0/sites/s1/lists/l1/items/7/fields");
    let b = than(&p[0]);
    assert!(b["CHUOI2"].as_str().unwrap().contains("c9"), "{b}");
    assert_eq!(b.as_object().unwrap().len(), 1);
}

#[test]
fn cs_20_doc_declares_the_ai_tab_with_the_job_frame() {
    let (rig, sv) = start(nen(vec![]));
    let r = chay(&rig, &sv, "doc", json!({"don": "7"}));
    // The order code, the Title column, is the `ma_don` the workflow runs with.
    assert_eq!(
        r["tab"],
        json!([{ "ten": "ai", "nhan": "AI", "khung": "job", "sau": "chat", "ma_don": "AB-7" }])
    );
}
