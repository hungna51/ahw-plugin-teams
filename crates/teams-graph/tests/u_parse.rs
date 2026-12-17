//! Unit tests U-01..U-08 from specs/plugin-teams-tests.md. No network.

use chrono::{Local, TimeZone, Utc};
use serde_json::{Value, json};
use teams_graph::chat::{doc_hoi_thoai, doc_tin, tag_html, tao_dinh_kem_the_adaptive};
use teams_graph::delta::{doc_delta, lien_ket};
use teams_graph::edit_order::{GiaTriSua, body_sua_don};
use teams_graph::loc::BoLoc;
use teams_graph::models::{CotChinh, CotList, DonTeams, NguoiTag};
use teams_graph::parse_graph::{doc_cot, doc_don};

const COT: &str = r#"{"value":[
  {"name":"Title","displayName":"Mã đơn","text":{}},
  {"name":"TT","displayName":"Trạng thái","choice":{"choices":["A","B"]}},
  {"name":"DK","displayName":"Độ khó","number":{}},
  {"name":"HAN","displayName":"Hạn","dateTime":{"format":"dateOnly"}},
  {"name":"NL","displayName":"Người làm","personOrGroup":{}},
  {"name":"NC","displayName":"Người check","personOrGroup":{"allowMultipleSelection":true}},
  {"name":"An","displayName":"Ẩn","hidden":true,"text":{}}
]}"#;

fn vai() -> CotChinh {
    CotChinh {
        han: Some("HAN".into()),
        trang_thai: Some("TT".into()),
        do_kho: Some("DK".into()),
        trien_khai: Some("NL".into()),
        check: Some("NC".into()),
    }
}

fn ten(id: &str) -> String {
    match id {
        "15" => "Nguyễn Văn A".into(),
        "16" => "Trần Thị B".into(),
        _ => format!("#{id}"),
    }
}

fn don(fields: Value) -> DonTeams {
    let trang = json!({"value":[{"id":"7","eTag":"e1","webUrl":"","fields":fields}]}).to_string();
    doc_don(&trang, &doc_cot(COT), &vai(), &ten).remove(0)
}

#[test]
fn u01_list_columns_and_rows() {
    let cots = doc_cot(COT);
    assert_eq!(cots.len(), 6, "hidden column is skipped");
    assert_eq!(cots[1].lua_chon, ["A", "B"]);

    let d = don(json!({"Title":"AB-1","TT":"A","DK":2,"HAN":"2026-12-20T00:00:00Z"}));
    assert_eq!(
        (d.id.as_str(), d.etag.as_str(), d.title.as_str()),
        ("7", "e1", "AB-1")
    );
    assert_eq!((d.trang_thai.as_str(), d.do_kho.as_str()), ("A", "2"));
    assert!(d.han.is_some());
    assert_eq!(d.gia_tri_cot("Trạng thái"), "A");
    assert_eq!(d.gia_tri_cot("Mã đơn"), "AB-1");
}

#[test]
fn u02_person_columns_single_and_multi() {
    let d = don(json!({"Title":"AB-1","NLLookupId":"15","NCLookupId":["15",16]}));
    assert_eq!(d.trien_khai, "Nguyễn Văn A");
    assert_eq!(d.check, "Nguyễn Văn A, Trần Thị B");
}

#[test]
fn u03_delta_pages() {
    let p1 = json!({"value":[{"id":"1"},{"id":"2"}],"@odata.nextLink":"https://next"}).to_string();
    let p2 = json!({"value":[{"id":"2","deleted":{"state":"deleted"}},{"id":"3"}],"@odata.deltaLink":"https://delta"}).to_string();
    let (doi, xoa) = doc_delta(&[p1.clone(), p2.clone()]);
    assert_eq!(doi, ["1", "3"]);
    assert_eq!(xoa, ["2"]);
    assert_eq!(lien_ket(&p1), (Some("https://next".into()), None));
    assert_eq!(lien_ket(&p2), (None, Some("https://delta".into())));
}

#[test]
fn u04_mentions() {
    let tags = [
        NguoiTag {
            id: "u3".into(),
            ten: "Nguyễn Văn A".into(),
        },
        NguoiTag {
            id: "u4".into(),
            ten: "Trần Thị B".into(),
        },
    ];
    let (html, mentions) = tag_html("xem @Nguyễn Văn A nhé", &tags);
    assert!(html.contains(r#"<at id="0">Nguyễn Văn A</at>"#));
    assert_eq!(mentions.len(), 1, "only people named in the text");
    assert_eq!(mentions[0]["mentioned"]["user"]["id"], "u3");
}

#[test]
fn u05_message_with_image_file_and_card() {
    let img =
        "https://graph.microsoft.com/v1.0/teams/t/channels/c/messages/1/hostedContents/h1/$value";
    let tin = json!({
        "id": "1",
        "messageType": "message",
        "createdDateTime": "2026-12-15T01:00:00Z",
        "from": {"user": {"displayName": "Trần Thị B"}},
        "body": {"contentType": "html", "content": format!(r#"<p>chào</p><img src="{img}">"#)},
        "attachments": [
            {"id": "f1", "contentType": "reference", "contentUrl": "https://h/bv.dxf", "name": "bv.dxf"},
            tao_dinh_kem_the_adaptive("AB-1", "", "the-1"),
        ],
    });
    let t = doc_tin(&tin.to_string()).remove(0);
    assert_eq!(t.nguoi, "Trần Thị B");
    assert!(t.chu.contains("chào"));
    assert_eq!(t.anh, [img]);
    assert_eq!((t.tep.len(), t.tep[0].ten.as_str()), (1, "bv.dxf"));
    assert_eq!(t.the, ["📋 Về: AB-1"]);
}

#[test]
fn u06_patch_body_per_role() {
    let cots = doc_cot(COT);
    let cot = |ten: &str| cots.iter().find(|c| c.ten == ten).unwrap();
    let ngay = Local.with_ymd_and_hms(2026, 12, 20, 15, 30, 0).unwrap();
    let nua_dem = Local.with_ymd_and_hms(2026, 12, 20, 0, 0, 0).unwrap();
    let sua = [
        (cot("TT"), GiaTriSua::Chu("B".into())),
        (cot("DK"), GiaTriSua::So(Some(3.0))),
        (cot("HAN"), GiaTriSua::Ngay(Some(ngay))),
        (cot("NL"), GiaTriSua::Nguoi(vec!["15".into()])),
        (cot("NC"), GiaTriSua::Nguoi(vec!["15".into(), "16".into()])),
    ];
    let refs: Vec<(&CotList, &GiaTriSua)> = sua.iter().map(|(c, v)| (*c, v)).collect();
    let v: Value = serde_json::from_str(&body_sua_don(&refs)).unwrap();
    assert_eq!(v["TT"], "B");
    assert_eq!(v["DK"], 3.0);
    assert_eq!(
        v["HAN"],
        nua_dem
            .with_timezone(&Utc)
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string(),
        "date-only column drops the time"
    );
    assert_eq!(v["NLLookupId"], "15");
    assert_eq!(v["NCLookupId"], json!(["15", "16"]));
    assert_eq!(v["NCLookupId@odata.type"], "Collection(Edm.String)");
}

#[test]
fn u07_thread_of_an_order() {
    let ds = doc_hoi_thoai(r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"t1"}]}"#);
    assert_eq!(ds.len(), 1);
    assert_eq!(
        (
            ds[0].conv_id.as_str(),
            ds[0].channel_id.as_str(),
            ds[0].team_internal_id.as_str()
        ),
        ("c1", "k1", "t1")
    );
    assert!(doc_hoi_thoai("").is_empty());

    let d = don(
        json!({"Title":"AB-1","teamsConversationMetadata_x":r#"{"v1":[{"conversationId":"c1","channelId":"k1","teamId":"t1"}]}"#}),
    );
    assert_eq!(doc_hoi_thoai(&d.hoi_thoai_meta).len(), 1);
}

#[test]
fn u08_filter_by_role() {
    let d = don(json!({"Title":"AB-1","TT":"A","DK":1,"NLLookupId":"15","NCLookupId":["15","16"]}));
    let loc = |f: fn(&mut BoLoc)| {
        let mut b = BoLoc::default();
        f(&mut b);
        b.khop(&d)
    };
    assert!(BoLoc::default().trong());
    assert!(loc(|_| {}), "no role set: no filtering");
    assert!(loc(|b| b.trang_thai = vec!["A".into(), "B".into()]));
    assert!(!loc(|b| b.trang_thai = vec!["B".into()]));
    assert!(
        loc(|b| b.nguoi_check = vec!["Trần Thị B".into()]),
        "any value of a multi-value cell"
    );
    assert!(
        loc(|b| b.nguoi_lam = vec!["nguyen van a".into()]),
        "case and accents do not matter"
    );
    assert!(
        loc(|b| {
            b.trang_thai = vec!["A".into()];
            b.do_kho = vec!["1".into()];
        }),
        "every set role must match"
    );
    assert!(!loc(|b| {
        b.trang_thai = vec!["A".into()];
        b.do_kho = vec!["2".into()];
    }));
}

#[test]
fn a_lists_tab_url_gives_host_site_and_list() {
    use teams_graph::don::list_tu_url;
    let t = |h: &str, p: &str, l: &str| Some((h.to_owned(), p.to_owned(), l.to_owned()));
    assert_eq!(
        list_tu_url("https://contoso.example/sites/VN/Lists/Don%202026/AllItems.aspx"),
        t("contoso.example", "/sites/VN", "Don 2026")
    );
    assert_eq!(
        list_tu_url("https://contoso.example/teams/A/Sub/Lists/X"),
        t("contoso.example", "/teams/A/Sub", "X")
    );
    assert_eq!(
        list_tu_url("https://contoso.example/sites/A/Shared Documents/x"),
        None
    );
    assert_eq!(list_tu_url("http://contoso.example/sites/A/Lists/Y"), None);
}

/// A Lists tab keeps its list in `contentUrl`, inside the `fileBrowser` JSON, absolute or
/// relative to the host; other tabs give nothing.
#[test]
fn a_lists_tab_configuration_gives_the_list_url() {
    use teams_graph::don::url_list_cua_tab;
    let fb = |list: &str| {
        let j = json!({"sdk": "8.0", "entry": {"sharePoint": {"byPath": {
            "list": list, "web": "https://contoso.example/sites/VN"
        }}}});
        json!({
            "websiteUrl": null,
            "contentUrl": format!(
                "https://contoso.example/sites/VN/_layouts/15/FileBrowser.aspx?app=teamsPage&fileBrowser={}",
                urlencoding::encode(&j.to_string())
            )
        })
    };
    assert_eq!(
        url_list_cua_tab(&fb("/sites/VN/Lists/Don2026")).as_deref(),
        Some("https://contoso.example/sites/VN/Lists/Don2026")
    );
    assert_eq!(
        url_list_cua_tab(&fb("https://contoso.example/sites/OFT/Lists/List")).as_deref(),
        Some("https://contoso.example/sites/OFT/Lists/List")
    );
    let files = json!({"contentUrl": "https://{teamSiteDomain}{teamSitePath}/_layouts/15/filebrowser.aspx?fileBrowser=%7B%7D"});
    assert_eq!(url_list_cua_tab(&files), None);
    assert_eq!(
        url_list_cua_tab(&json!({"websiteUrl": "https://onenote.com/"})),
        None
    );
}
