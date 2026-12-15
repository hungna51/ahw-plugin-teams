//! Writing: editing an order, attaching files, posting to the order thread.

use crate::chat::{ten_tep_sharepoint, url_them_tep};
use crate::don::web_cua_list;
use crate::graph_client::{
    GraphClient, SCOPE_CHAT_GUI, SCOPE_GHI, SCOPE_TEP_KENH, SCOPE_THANH_VIEN, YeuCau,
};
use crate::models::{HoiThoai, LoiTeams, TepChuyen, TepDinhKem};
use crate::nguon::Nguon;
use crate::parse_graph::bo_dau;
use regex::Regex;
use reqwest::Method;
use serde_json::{Value, json};
use std::sync::OnceLock;

const NOMETADATA: &str = "application/json;odata=nometadata";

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
#[derive(Debug, Clone, PartialEq, Eq)]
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

impl GraphClient {
    /// Members of the source's channel. Needs `ChannelMember.Read.All`, which an admin grants.
    pub async fn thanh_vien_kenh(&self, n: &Nguon) -> Result<Vec<ThanhVien>, LoiTeams> {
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
        let goc = doc(&self
            .get_json(
                YeuCau::get(&format!(
                    "/teams/{}/channels/{}/filesFolder",
                    n.nhom_id,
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
            && o["size"].as_u64() == Some(noi_dung.len() as u64)
        {
            return Ok(ra(&o));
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

    pub async fn dang_tra_loi(&self, n: &Nguon, h: &HoiThoai, body: &str) -> Result<(), LoiTeams> {
        let url = format!(
            "/teams/{}/channels/{}/messages/{}/replies",
            n.nhom_id,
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
}
