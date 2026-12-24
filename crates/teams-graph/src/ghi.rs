//! Writing: editing an order, attaching files, posting to the order thread.

use crate::chat::{ten_tep_sharepoint, url_them_tep};
use crate::don::web_cua_list;
use crate::graph_client::{
    GraphClient, SCOPE_CHAT_DOC, SCOPE_CHAT_GUI, SCOPE_GHI, SCOPE_TEP_KENH, SCOPE_THANH_VIEN,
    YeuCau,
};
use crate::models::{HoiThoai, LoiTeams, TepChuyen, TepDinhKem};
use crate::nguon::Nguon;
use crate::parse_graph::bo_dau;
use regex::Regex;
use reqwest::Method;
use serde_json::{Value, json};
use std::sync::OnceLock;

const NOMETADATA: &str = "application/json;odata=nometadata";
/// A file above this goes through an upload session (Graph's simple upload is for up to 4 MB).
const NGUONG_PHIEN: usize = 4 * 1024 * 1024;
/// Chunk of an upload session: a multiple of 320 KiB, as Graph asks.
const MANH_PHIEN: usize = 10 * 320 * 1024;

fn loi(s: impl Into<String>) -> LoiTeams {
    LoiTeams::ThongThuong(s.into())
}

fn doc(js: &str) -> Result<Value, LoiTeams> {
    serde_json::from_str(js).map_err(|e| loi(e.to_string()))
}

/// `(SharePoint write scope, web address)` of a list URL.
fn web_ghi(list_url: &str) -> Result<(String, String), LoiTeams> {
    let (scope, web) = web_cua_list(list_url)?;
    Ok((scope.replace("/AllSites.Read", "/AllSites.Write"), web))
}

/// The GUID inside a drive item's eTag: the id Teams wants for a file attachment.
fn guid_tu_etag(etag: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"\{?([0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12})\}?",
        )
        .unwrap()
    });
    re.captures(etag).map(|c| c[1].to_lowercase())
}

/// A member of the source's channel.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ThanhVien {
    pub ten: String,
    /// Entra user id, for an @mention.
    pub id: String,
    pub email: String,
}

/// The member named by display name or email, or an error listing the members.
pub fn tim_thanh_vien<'a>(ds: &'a [ThanhVien], ai: &str) -> Result<&'a ThanhVien, String> {
    let khop: Vec<&ThanhVien> = ds
        .iter()
        .filter(|t| t.email.eq_ignore_ascii_case(ai.trim()) || bo_dau(&t.ten) == bo_dau(ai))
        .collect();
    match khop.as_slice() {
        [mot] => Ok(mot),
        [] => {
            let ten: Vec<&str> = ds.iter().map(|t| t.ten.as_str()).collect();
            Err(format!(
                "Không có `{ai}` trong kênh. Thành viên: {}",
                ten.join(", ")
            ))
        }
        _ => Err(format!("Tên `{ai}` khớp nhiều thành viên; hãy dùng email")),
    }
}

/// Graph takes at most 20 requests in one `$batch`.
pub const TOI_DA_LO: usize = 20;

/// The `$batch` body that writes `body` (a JSON object of fields) to each order of `ids`; the
/// request ids are the positions `"1"`, `"2"`, … so an answer finds its order.
pub fn body_batch(n: &Nguon, ids: &[String], body: &str) -> String {
    let fields: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let yc: Vec<Value> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            json!({
                "id": (i + 1).to_string(),
                "method": "PATCH",
                "url": format!("/sites/{}/lists/{}/items/{}/fields", n.site_id, n.list_id, urlencoding::encode(id)),
                "headers": {"Content-Type": "application/json"},
                "body": fields,
            })
        })
        .collect();
    json!({ "requests": yc }).to_string()
}

/// One outcome per request, in order: `Ok` or the reason Graph gave. A request the answer does
/// not mention is a failure too.
pub fn doc_batch(js: &str, so_yeu_cau: usize) -> Vec<Result<(), String>> {
    let v: Value = serde_json::from_str(js).unwrap_or(Value::Null);
    let mut ra: Vec<Result<(), String>> = (0..so_yeu_cau)
        .map(|_| Err("Graph không trả kết quả cho đơn này".to_string()))
        .collect();
    for r in v["responses"].as_array().into_iter().flatten() {
        let Some(i) = r["id"].as_str().and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        let ma = r["status"].as_u64().unwrap_or(0);
        if let Some(o) = ra.get_mut(i.wrapping_sub(1)) {
            *o = if (200..300).contains(&ma) {
                Ok(())
            } else if ma == 429 || ma == 503 {
                Err("Microsoft đang giới hạn tần suất, đơn chưa được ghi; thử lại sau".into())
            } else {
                Err(format!(
                    "Graph {ma}: {}",
                    r["body"]["error"]["message"]
                        .as_str()
                        .unwrap_or("không ghi được")
                ))
            };
        }
    }
    ra
}

/// The requests Graph throttled (429, 503) and how long it asked to wait (`Retry-After` of the
/// slowest, at most 30 s).
pub fn can_thu_lai(js: &str, so_yeu_cau: usize) -> (Vec<usize>, u64) {
    let v: Value = serde_json::from_str(js).unwrap_or(Value::Null);
    let (mut lai, mut cho) = (Vec::new(), 0u64);
    for r in v["responses"].as_array().into_iter().flatten() {
        let Some(i) = r["id"].as_str().and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        if matches!(r["status"].as_u64(), Some(429 | 503)) && (1..=so_yeu_cau).contains(&i) {
            lai.push(i - 1);
            let h = &r["headers"]["Retry-After"];
            cho = cho.max(
                h.as_str()
                    .and_then(|x| x.trim().parse().ok())
                    .or(h.as_u64())
                    .unwrap_or(2),
            );
        }
    }
    (lai, cho.min(30))
}

/// Maps the plugin's named reaction keys to the Unicode emoji required by Graph v1.0
/// `setReaction` / `unsetReaction`. Unmapped values (already Unicode) pass through unchanged.
pub fn reaction_unicode(loai: &str) -> &str {
    match loai {
        "like" => "👍",
        "heart" => "❤️",
        "laugh" => "😆",
        "surprised" => "😮",
        "sad" => "😢",
        "angry" => "😠",
        khac => khac,
    }
}

impl GraphClient {
    /// Members of the source's channel. Needs `ChannelMember.Read.All`, which an admin grants.
    pub async fn thanh_vien_kenh(&self, n: &Nguon) -> Result<Vec<ThanhVien>, LoiTeams> {
        self.thanh_vien_kenh_trong(n, crate::nho_tam::GIAY_NGAN)
            .await
    }

    /// As `thanh_vien_kenh`; an answer remembered for under `giay` seconds is used again.
    pub async fn thanh_vien_kenh_trong(
        &self,
        n: &Nguon,
        giay: u64,
    ) -> Result<Vec<ThanhVien>, LoiTeams> {
        let khoa = format!("thanh-vien-{}-{}", n.nhom_id, n.kenh_id);
        if let Some(ds) = self
            .nho_doc(&khoa, giay)
            .and_then(|v| serde_json::from_value(v).ok())
        {
            return Ok(ds);
        }
        let url = format!(
            "/teams/{}/channels/{}/members",
            n.nhom_id,
            urlencoding::encode(&n.kenh_id)
        );
        let mut ds = Vec::new();
        for trang in self
            .get_trang(YeuCau::get(&url).scope(SCOPE_THANH_VIEN), 10)
            .await?
        {
            for m in doc(&trang)?["value"].as_array().into_iter().flatten() {
                let lay = |k: &str| m[k].as_str().unwrap_or("").to_string();
                if !lay("userId").is_empty() {
                    ds.push(ThanhVien {
                        ten: lay("displayName"),
                        id: lay("userId"),
                        email: lay("email"),
                    });
                }
            }
        }
        self.nho_ghi(&khoa, &json!(ds));
        Ok(ds)
    }

    /// The site-user id SharePoint uses in a person column; adds the user to the site if new.
    pub async fn ma_nguoi(&self, n: &Nguon, email: &str) -> Result<String, LoiTeams> {
        let (scope, web) = web_ghi(&n.list_url)?;
        let body = json!({ "logonName": format!("i:0#.f|membership|{email}") }).to_string();
        let url = format!("{web}/_api/web/ensureuser");
        let js = self
            .get_json(YeuCau::post(&url, &body).scope(&scope).accept(NOMETADATA))
            .await?;
        let v = doc(&js)?;
        v["Id"]
            .as_i64()
            .map(|i| i.to_string())
            .or_else(|| v["Id"].as_str().map(String::from))
            .ok_or_else(|| loi(format!("SharePoint không trả mã người cho {email}")))
    }

    /// Writes columns of an order. `etag` guards against someone else's edit (`LoiTeams::DonDaDoi`).
    pub async fn sua_don(
        &self,
        n: &Nguon,
        id: &str,
        etag: &str,
        body: &str,
    ) -> Result<(), LoiTeams> {
        let url = format!(
            "/sites/{}/lists/{}/items/{}/fields",
            n.site_id,
            n.list_id,
            urlencoding::encode(id)
        );
        self.gui(YeuCau::patch(&url, body).if_match(etag))
            .await
            .map(|_| ())
    }

    /// Writes the same fields to up to [`TOI_DA_LO`] orders in one `$batch`; only the fields in
    /// `body` change. One outcome per id. A failure of the whole call is every order's.
    pub async fn sua_lo(&self, n: &Nguon, ids: &[String], body: &str) -> Vec<Result<(), String>> {
        let gui = |ids: &[String]| {
            let yc = body_batch(n, ids, body);
            async move {
                self.get_json(YeuCau::post("/$batch", &yc).scope(SCOPE_GHI))
                    .await
            }
        };
        let js = match gui(ids).await {
            Ok(js) => js,
            Err(e) => return ids.iter().map(|_| Err(e.msg())).collect(),
        };
        let mut kq = doc_batch(&js, ids.len());
        // The orders Graph throttled get one more try, after the wait it asked for.
        let (lai, cho) = can_thu_lai(&js, ids.len());
        if !lai.is_empty() {
            tokio::time::sleep(std::time::Duration::from_secs(cho)).await;
            let ids2: Vec<String> = lai.iter().map(|i| ids[*i].clone()).collect();
            if let Ok(js2) = gui(&ids2).await {
                for (i, k) in lai.iter().zip(doc_batch(&js2, ids2.len())) {
                    kq[*i] = k;
                }
            }
        }
        kq
    }

    /// Adds one attachment to an order. `ten` must not clash with an existing attachment.
    pub async fn them_tep_don(
        &self,
        n: &Nguon,
        id: &str,
        ten: &str,
        noi_dung: &[u8],
    ) -> Result<TepDinhKem, LoiTeams> {
        if noi_dung.is_empty() {
            return Err(loi(format!(
                "Tệp rỗng (0 byte), SharePoint không nhận: {ten}"
            )));
        }
        let (scope, web) = web_ghi(&n.list_url)?;
        let url = url_them_tep(&web, &n.list_id, id, ten);
        let yc = YeuCau::moi(Method::POST, &url)
            .scope(&scope)
            .accept(NOMETADATA)
            .bytes(noi_dung);
        let yc = YeuCau {
            timeout_giay: Some(300),
            ..yc
        };
        let v = doc(&self.get_json(yc).await?).unwrap_or(Value::Null);
        Ok(TepDinhKem {
            ten: v["FileName"].as_str().unwrap_or(ten).to_string(),
            duong_dan: v["ServerRelativeUrl"].as_str().unwrap_or("").to_string(),
        })
    }

    /// Uploads a file to the channel's files folder so a message can reference it.
    pub async fn chep_tep_sang_kenh(
        &self,
        n: &Nguon,
        kenh_id: &str,
        thu_muc: &str,
        ten: &str,
        noi_dung: &[u8],
    ) -> Result<TepChuyen, LoiTeams> {
        let ten = ten_tep_sharepoint(ten);
        let nhom_id = self.nhom_cua_kenh(n, kenh_id).await?;
        let goc = doc(&self
            .get_json(
                YeuCau::get(&format!(
                    "/teams/{}/channels/{}/filesFolder",
                    nhom_id,
                    urlencoding::encode(kenh_id)
                ))
                .scope(SCOPE_TEP_KENH),
            )
            .await?)?;
        let (drive, muc) = (
            goc["parentReference"]["driveId"].as_str().unwrap_or(""),
            goc["id"].as_str().unwrap_or(""),
        );
        let duong: Vec<String> = format!("{thu_muc}/{ten}")
            .split('/')
            .map(|s| urlencoding::encode(s).into_owned())
            .collect();
        let duong = duong.join("/");
        let ra = |o: &Value| TepChuyen {
            ten: o["name"].as_str().unwrap_or(&ten).to_string(),
            url: o["webUrl"].as_str().unwrap_or("").to_string(),
            id: guid_tu_etag(o["eTag"].as_str().unwrap_or("")).unwrap_or_default(),
        };
        // The same file already there (same name and size) is reused instead of uploaded again.
        let cu = format!("/drives/{drive}/items/{muc}:/{duong}?$select=name,size,webUrl,eTag");
        if let Ok(js) = self.get_json(YeuCau::get(&cu).scope(SCOPE_GHI)).await
            && let Ok(o) = doc(&js)
            && noi_dung.len() <= NGUONG_PHIEN
            && o["size"].as_u64() == Some(noi_dung.len() as u64)
        {
            return Ok(ra(&o));
        }
        if noi_dung.len() > NGUONG_PHIEN {
            let url = format!("/drives/{drive}/items/{muc}:/{duong}:/createUploadSession");
            return Ok(ra(&self.tai_len_theo_phien(&url, noi_dung).await?));
        }
        let url = format!(
            "/drives/{drive}/items/{muc}:/{duong}:/content?@microsoft.graph.conflictBehavior=rename"
        );
        let js = self
            .get_json(
                YeuCau::moi(Method::PUT, &url)
                    .scope(SCOPE_GHI)
                    .bytes(noi_dung),
            )
            .await?;
        Ok(ra(&doc(&js)?))
    }

    /// Uploads a file larger than 4 MB through an upload session (Graph resumable upload).
    /// Returns the drive item the last chunk answers with.
    async fn tai_len_theo_phien(
        &self,
        url_phien: &str,
        noi_dung: &[u8],
    ) -> Result<Value, LoiTeams> {
        let body = json!({ "item": { "@microsoft.graph.conflictBehavior": "rename" } }).to_string();
        let phien = doc(&self
            .get_json(YeuCau::post(url_phien, &body).scope(SCOPE_GHI))
            .await?)?;
        let url_tai = phien["uploadUrl"]
            .as_str()
            .ok_or_else(|| loi("Graph không trả địa chỉ phiên tải lên."))?;
        let kq = self.gui_cac_manh(url_tai, noi_dung).await;
        if kq.is_err() {
            // Best effort: free the session; its URL carries its own authorization.
            let _ = self
                .gui(YeuCau {
                    khong_token: true,
                    ..YeuCau::moi(Method::DELETE, url_tai)
                })
                .await;
        }
        kq
    }

    /// Sends the chunks in order, each tried up to 3 times on a transient error.
    async fn gui_cac_manh(&self, url_tai: &str, noi_dung: &[u8]) -> Result<Value, LoiTeams> {
        let tong = noi_dung.len();
        let mut tu = 0;
        while tu < tong {
            let den = (tu + MANH_PHIEN).min(tong);
            let cr = format!("bytes {tu}-{}/{tong}", den - 1);
            let mut lan = 0;
            let res = loop {
                let kq = self
                    .gui(YeuCau {
                        content_range: Some(&cr),
                        khong_token: true,
                        timeout_giay: Some(300),
                        ..YeuCau::moi(Method::PUT, url_tai).bytes(&noi_dung[tu..den])
                    })
                    .await;
                lan += 1;
                match kq {
                    Err(LoiTeams::QuaTai(s)) if lan < 3 => {
                        tokio::time::sleep(std::time::Duration::from_secs(s.min(30))).await
                    }
                    Err(LoiTeams::TamThoi(_)) if lan < 3 => {
                        tokio::time::sleep(std::time::Duration::from_secs(lan)).await
                    }
                    khac => break khac?,
                }
            };
            tu = den;
            if tu == tong {
                let ma = res.status().as_u16();
                let js = res.text().await.map_err(|e| loi(e.to_string()))?;
                let v = doc(&js)?;
                if !matches!(ma, 200 | 201) || v["webUrl"].as_str().is_none_or(str::is_empty) {
                    return Err(loi("Phiên tải lên chưa xong: Graph không trả tệp vừa tải."));
                }
                return Ok(v);
            }
        }
        Err(loi("Không có dữ liệu để tải lên."))
    }

    /// Deletes one attachment of an order by its name.
    pub async fn xoa_tep_don(&self, n: &Nguon, id: &str, ten: &str) -> Result<(), LoiTeams> {
        let (scope, web) = web_ghi(&n.list_url)?;
        let url = format!(
            "{web}/_api/web/lists(guid'{}')/items({})/AttachmentFiles/getByFileName('{}')",
            n.list_id,
            urlencoding::encode(id),
            urlencoding::encode(&ten.replace('\'', "''"))
        );
        self.gui(
            YeuCau::moi(Method::DELETE, &url)
                .scope(&scope)
                .accept(NOMETADATA),
        )
        .await
        .map(|_| ())
    }

    /// Reads a single message (root or reply) of a thread with its reactions.
    pub async fn tai_mot_tin(
        &self,
        n: &Nguon,
        h: &HoiThoai,
        tin_id: &str,
    ) -> Result<Value, LoiTeams> {
        let goc = format!(
            "/teams/{}/channels/{}/messages/{}",
            self.nhom_cua_kenh(n, &h.channel_id).await?,
            urlencoding::encode(&h.channel_id),
            urlencoding::encode(&h.conv_id)
        );
        let url = if tin_id == h.conv_id {
            goc
        } else {
            format!("{goc}/replies/{}", urlencoding::encode(tin_id))
        };
        let js = self
            .get_json(YeuCau::get(&url).scope(SCOPE_CHAT_DOC))
            .await?;
        doc(&js)
    }

    /// Sets (`bat`) or removes the account's reaction `loai` on a message of a thread.
    pub async fn dat_cam_xuc(
        &self,
        n: &Nguon,
        h: &HoiThoai,
        tin_id: &str,
        loai: &str,
        bat: bool,
    ) -> Result<(), LoiTeams> {
        let goc = format!(
            "/teams/{}/channels/{}/messages/{}",
            self.nhom_cua_kenh(n, &h.channel_id).await?,
            urlencoding::encode(&h.channel_id),
            urlencoding::encode(&h.conv_id)
        );
        let tin = if tin_id == h.conv_id {
            goc
        } else {
            format!("{goc}/replies/{}", urlencoding::encode(tin_id))
        };
        let url = format!(
            "{tin}/{}",
            if bat { "setReaction" } else { "unsetReaction" }
        );
        let body = json!({ "reactionType": reaction_unicode(loai) }).to_string();
        self.gui(YeuCau::post(&url, &body).scope(SCOPE_CHAT_GUI))
            .await
            .map(|_| ())
    }

    pub async fn dang_tra_loi(&self, n: &Nguon, h: &HoiThoai, body: &str) -> Result<(), LoiTeams> {
        let url = format!(
            "/teams/{}/channels/{}/messages/{}/replies",
            self.nhom_cua_kenh(n, &h.channel_id).await?,
            urlencoding::encode(&h.channel_id),
            urlencoding::encode(&h.conv_id)
        );
        self.gui(YeuCau::post(&url, body).scope(SCOPE_CHAT_GUI))
            .await
            .map(|_| ())
    }

    /// Posts the first message of a new thread in the source's channel; returns its id.
    pub async fn dang_tin_dau(&self, n: &Nguon, body: &str) -> Result<String, LoiTeams> {
        let url = format!(
            "/teams/{}/channels/{}/messages",
            n.nhom_id,
            urlencoding::encode(&n.kenh_id)
        );
        let js = self
            .get_json(YeuCau::post(&url, body).scope(SCOPE_CHAT_GUI))
            .await?;
        doc(&js)?["id"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| loi("Teams không trả id tin vừa tạo."))
    }

    /// The team's internal id, the form Lists stores in an order's conversation column.
    pub async fn internal_cua_nhom(&self, n: &Nguon) -> Result<String, LoiTeams> {
        let js = self
            .get_json(YeuCau::get(&format!(
                "/teams/{}?$select=internalId",
                n.nhom_id
            )))
            .await?;
        Ok(doc(&js)?["internalId"].as_str().unwrap_or("").to_string())
    }

    /// Name of the list's hidden conversation column, if the list has one.
    pub async fn cot_hoi_thoai(&self, n: &Nguon) -> Result<Option<String>, LoiTeams> {
        let js = self
            .get_json(YeuCau::get(&format!(
                "/sites/{}/lists/{}/columns",
                n.site_id, n.list_id
            )))
            .await?;
        let v = doc(&js)?;
        let ten = v["value"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["name"].as_str())
            .find(|t| t.starts_with("teamsConversationMetadata"));
        Ok(ten.map(String::from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_by_name_or_email() {
        let ds = [
            ThanhVien {
                ten: "Nguyễn Văn A".into(),
                id: "1".into(),
                email: "a@example.com".into(),
            },
            ThanhVien {
                ten: "Trần Thị B".into(),
                id: "2".into(),
                email: "b@example.com".into(),
            },
        ];
        assert_eq!(tim_thanh_vien(&ds, "tran thi b").unwrap().id, "2");
        assert_eq!(tim_thanh_vien(&ds, "A@Example.com").unwrap().id, "1");
        let la = tim_thanh_vien(&ds, "Người Lạ").unwrap_err();
        assert!(la.contains("Người Lạ") && la.contains("Trần Thị B"));
    }

    #[test]
    fn guid_of_an_etag() {
        assert_eq!(
            guid_tu_etag("\"{00000000-0000-0000-0000-00000000000A},1\"").as_deref(),
            Some("00000000-0000-0000-0000-00000000000a")
        );
        assert_eq!(guid_tu_etag("x"), None);
    }

    #[test]
    fn a_batch_writes_the_same_fields_to_each_order_and_reads_each_answer() {
        let n = Nguon {
            ten: "N".into(),
            nhom_id: "g".into(),
            kenh_id: "k".into(),
            site_id: "s1".into(),
            list_id: "l1".into(),
            list_url: "u".into(),
            vai: Default::default(),
        };
        let b: Value =
            serde_json::from_str(&body_batch(&n, &["7".into(), "9".into()], r#"{"TT":"X"}"#))
                .unwrap();
        let r = b["requests"].as_array().unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[1]["id"], "2");
        assert_eq!(r[1]["method"], "PATCH");
        assert_eq!(r[1]["url"], "/sites/s1/lists/l1/items/9/fields");
        assert_eq!(r[0]["body"], json!({"TT": "X"}));
        let ra = doc_batch(
            r#"{"responses":[{"id":"2","status":403,"body":{"error":{"message":"Access denied"}}},{"id":"1","status":200,"body":{}}]}"#,
            3,
        );
        assert_eq!(ra[0], Ok(()));
        assert!(
            ra[1].as_ref().unwrap_err().contains("403")
                && ra[1].as_ref().unwrap_err().contains("Access denied")
        );
        assert!(ra[2].is_err(), "no answer is a failure");
        assert!(doc_batch(r#"{"responses":[{"id":"1","status":429}]}"#, 1)[0].is_err());
        assert!(doc_batch("không phải JSON", 1)[0].is_err());
    }

    #[test]
    fn throttled_requests_are_found_with_the_longest_wait_capped() {
        let js = r#"{"responses":[{"id":"1","status":200},{"id":"2","status":429,"headers":{"Retry-After":"7"}},{"id":"3","status":503,"headers":{"Retry-After":"99"}},{"id":"4","status":429}]}"#;
        assert_eq!(can_thu_lai(js, 4), (vec![1, 2, 3], 30));
        assert_eq!(
            can_thu_lai(r#"{"responses":[{"id":"1","status":200}]}"#, 1),
            (vec![], 0)
        );
    }

    #[test]
    fn reaction_names_map_to_unicode_emoji() {
        assert_eq!(reaction_unicode("like"), "👍");
        assert_eq!(reaction_unicode("heart"), "❤️");
        assert_eq!(reaction_unicode("laugh"), "😆");
        assert_eq!(reaction_unicode("surprised"), "😮");
        assert_eq!(reaction_unicode("sad"), "😢");
        assert_eq!(reaction_unicode("angry"), "😠");
        assert_eq!(reaction_unicode("😀"), "😀");
    }
}
