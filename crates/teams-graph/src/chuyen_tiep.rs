//! Forwarding a channel message to another channel: the pure part (spec `chuyen-tin-tep-va-tag`).
//! The header is the one OhtaTeams writes, so each program sees what the other already forwarded.

use crate::chat::{
    body_tin_kem_tep, gan_mentions, html_mo_dau, html_tra_loi, tag_html, tao_dinh_kem_the_adaptive,
    ten_tep_sharepoint,
};
use crate::models::{AnhChuyen, NguoiTag, TepChuyen, TinNhan};
use crate::parse_graph::html_decode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use regex::{Captures, Regex};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const DAU_CHUOI_MOI: &str = "Trao đổi chuyển tiếp từ ";

/// `[channel] sender · DD/MM HH:MM`, with the time the message was written.
pub fn dau_chuyen(kenh_nguon: &str, t: &TinNhan) -> String {
    let gio = t
        .luc
        .map(|l| l.format("%d/%m %H:%M").to_string())
        .unwrap_or_default();
    format!("[{}] {} · {gio}", kenh_nguon.trim(), t.nguoi)
}

fn gon(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The ids of the messages of `nguon` that the destination thread `dich` already holds. One copy
/// stands for one message only: two equal messages of the same minute need two copies.
pub fn da_chuyen(dich: &[TinNhan], kenh_nguon: &str, nguon: &[&TinNhan]) -> HashSet<String> {
    let mut con: Vec<(String, &TinNhan)> = dich.iter().map(|x| (gon(&x.chu), x)).collect();
    let mut ra = HashSet::new();
    for t in nguon {
        let dau = gon(&dau_chuyen(kenh_nguon, t));
        let doan: String = gon(&t.chu).chars().take(40).collect();
        let khop = con.iter().position(|(chu, x)| {
            chu.contains(&dau)
                && chu.contains(doan.trim_end())
                && t.tep.iter().all(|f| co_tep(chu, x, &f.ten))
        });
        if let Some(i) = khop {
            con.remove(i);
            ra.insert(t.id.clone());
        }
    }
    ra
}

/// Teams adds a number to the name of a copy whose name was taken (`a.pdf`, `a 1.pdf`).
fn co_tep(chu: &str, x: &TinNhan, ten: &str) -> bool {
    let ten_sp = ten_tep_sharepoint(ten);
    let goc = ten_sp.rsplit_once('.').map_or(ten_sp.as_str(), |p| p.0);
    x.tep.iter().any(|f| f.ten.starts_with(goc)) || chu.contains(&gon(ten))
}

/// The message's HTML for another channel: mentions become text, attachment marks go, and each image
/// of `anh` (address → number in `hostedContents`, `None` when it could not be read) is replaced.
pub fn html_chuyen(html: &str, anh: &[(String, Option<String>)]) -> String {
    static RE_AT: OnceLock<Regex> = OnceLock::new();
    static RE_ATT: OnceLock<Regex> = OnceLock::new();
    static RE_IMG: OnceLock<Regex> = OnceLock::new();
    static RE_SRC: OnceLock<Regex> = OnceLock::new();
    let re_at = RE_AT.get_or_init(|| Regex::new(r"(?is)<at\b[^>]*>(.*?)</at>").unwrap());
    let re_att = RE_ATT
        .get_or_init(|| Regex::new(r"(?is)<attachment\b[^>]*?(?:/>|>\s*</attachment>)").unwrap());
    let re_img = RE_IMG.get_or_init(|| Regex::new(r"(?i)<img\b[^>]*>").unwrap());
    let re_src =
        RE_SRC.get_or_init(|| Regex::new(r#"(?i)\bsrc\s*=\s*(?:"([^"]+)"|'([^']+)')"#).unwrap());

    let the_anh = |so: &str| format!("<img src=\"../hostedContents/{so}/$value\" alt=\"image\">");
    let tra: HashMap<&str, &Option<String>> = anh.iter().map(|(u, s)| (u.as_str(), s)).collect();
    let mut da_dat = HashSet::new();
    let s = re_at.replace_all(html, "@$1");
    let s = re_att.replace_all(&s, "");
    let mut s = re_img
        .replace_all(&s, |c: &Captures| {
            let src = re_src
                .captures(&c[0])
                .and_then(|m| m.get(1).or_else(|| m.get(2)))
                .map(|m| html_decode(m.as_str()).trim().to_string())
                .unwrap_or_default();
            match tra.get(src.as_str()) {
                Some(Some(so)) => {
                    da_dat.insert(so.clone());
                    the_anh(so)
                }
                Some(None) => String::new(),
                None => c[0].to_string(),
            }
        })
        .into_owned();
    // An image that came as a card or an attachment has no place in the text: it goes last.
    for so in anh.iter().filter_map(|(_, so)| so.as_ref()) {
        if !da_dat.contains(so) {
            s.push_str(&format!("<p>{}</p>", the_anh(so)));
        }
    }
    s
}

/// The media type of an image from its first bytes.
pub fn loai_anh(b: &[u8]) -> &'static str {
    if b.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if b.starts_with(b"GIF") {
        "image/gif"
    } else {
        "image/png"
    }
}

/// The folder of the destination channel that holds the copies.
pub fn thu_muc_tep(kenh_nguon: &str, ma: &str) -> String {
    format!(
        "{}/{}",
        ten_tep_sharepoint(&format!("Chuyển từ {}", kenh_nguon.trim())),
        ten_tep_sharepoint(if ma.is_empty() { "don" } else { ma })
    )
}

/// One message ready to be posted.
pub struct TinChuyen<'a> {
    pub dau: &'a str,
    pub html: &'a str,
    pub anh: &'a [AnhChuyen],
    pub tep: &'a [TepChuyen],
    pub tag: &'a [NguoiTag],
    /// What could not be copied; named in the message with a link to the original.
    pub thieu: &'a [String],
    pub link: &'a str,
}

impl TinChuyen<'_> {
    fn phan_chu(&self) -> (String, Vec<Value>) {
        let ten: Vec<String> = self.tag.iter().map(|t| format!("@{}", t.ten)).collect();
        let (html_tag, mentions) = tag_html(&ten.join(" "), self.tag);
        let mut s = format!("<p><b>{}</b></p>", html_tra_loi(self.dau));
        if !mentions.is_empty() {
            s.push_str(&format!("<p>{html_tag}</p>"));
        }
        s.push_str(self.html);
        if !self.thieu.is_empty() {
            s.push_str(&format!(
                "<p><i>Chưa kèm được tệp: {}</i>",
                html_tra_loi(&self.thieu.join(", "))
            ));
            if !self.link.is_empty() {
                s.push_str(&format!(
                    " · <a href=\"{}\">Xem tin gốc</a>",
                    html_tra_loi(self.link)
                ));
            }
            s.push_str("</p>");
        }
        (s, mentions)
    }

    fn body(&self, html: &str, mentions: &[Value], the: Option<Value>, chu_de: &str) -> String {
        let js = body_tin_kem_tep("", &[], &[], self.tep, Some(html), None);
        let mut o: Map<String, Value> = serde_json::from_str(&js).unwrap_or_default();
        if !chu_de.is_empty() {
            o.insert("subject".into(), json!(chu_de));
        }
        if let Some(the) = the {
            let mut ds = vec![the];
            if let Some(Value::Array(tep)) = o.remove("attachments") {
                ds.extend(tep);
            }
            o.insert("attachments".into(), Value::Array(ds));
        }
        if !self.anh.is_empty() {
            let ds: Vec<Value> = self
                .anh
                .iter()
                .map(|a| {
                    json!({
                        "@microsoft.graph.temporaryId": a.tam_id,
                        "contentBytes": B64.encode(&a.byte),
                        "contentType": a.loai_noi_dung,
                    })
                })
                .collect();
            o.insert("hostedContents".into(), Value::Array(ds));
        }
        gan_mentions(&Value::Object(o).to_string(), mentions)
    }

    /// A reply in the order's thread.
    pub fn tra_loi(&self) -> String {
        let (html, mentions) = self.phan_chu();
        self.body(&html, &mentions, None, "")
    }

    /// The first message of a new thread: with the "about this order" card, and with a plain link
    /// for when Teams refuses the card. Without an order code (`chu_de`) both are the bare message.
    pub fn mo_chuoi(
        &self,
        kenh_nguon: &str,
        chu_de: &str,
        web_url: &str,
        id_the: &str,
    ) -> (String, String) {
        let (html, mentions) = self.phan_chu();
        let dau = format!(
            "<p><b>{DAU_CHUOI_MOI}{}</b></p>",
            html_tra_loi(kenh_nguon.trim())
        );
        if chu_de.is_empty() {
            let b = self.body(&format!("{dau}{html}"), &mentions, None, "");
            return (b.clone(), b);
        }
        let the = tao_dinh_kem_the_adaptive(chu_de, web_url, id_the);
        let co_the = format!("{dau}<attachment id=\"{id_the}\"></attachment>{html}");
        let co_link = html_mo_dau(chu_de, web_url, "", Some(&format!("{dau}{html}")));
        (
            self.body(&co_the, &mentions, Some(the), chu_de),
            self.body(&co_link, &mentions, None, chu_de),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_thread_has_the_header_and_the_card_or_the_link() {
        let t = TinChuyen {
            dau: "[OHTA-受注] 岡田 · 22/12 09:42",
            html: "<p>PDFを</p>",
            anh: &[],
            tep: &[],
            tag: &[],
            thieu: &[],
            link: "",
        };
        let url = "https://contoso.sharepoint.com/lists/orders/DispForm.aspx?ID=42";
        let (card, link) = t.mo_chuoi("OHTA-受注", "132378", url, "card-1");
        let card: Value = serde_json::from_str(&card).unwrap();
        assert_eq!(card["subject"], "132378");
        let content = card["body"]["content"].as_str().unwrap();
        assert!(content.contains("[OHTA-受注] 岡田 · 22/12 09:42"));
        assert!(content.contains("PDFを"));
        assert!(
            content.find("Trao đổi chuyển tiếp từ OHTA-受注").unwrap()
                < content
                    .find("<attachment id=\"card-1\"></attachment>")
                    .unwrap()
        );
        let att = &card["attachments"][0];
        assert_eq!(
            att["contentType"],
            "application/vnd.microsoft.card.adaptive"
        );
        let card_json: Value = serde_json::from_str(att["content"].as_str().unwrap()).unwrap();
        assert_eq!(card_json["body"][0]["text"], "📋 Về: 132378");
        assert_eq!(card_json["actions"][0]["title"], "Mở đơn 132378");
        assert_eq!(card_json["actions"][0]["url"], url);
        let link: Value = serde_json::from_str(&link).unwrap();
        assert!(
            link["body"]["content"]
                .as_str()
                .unwrap()
                .contains("DispForm.aspx?ID=42")
        );
    }

    #[test]
    fn mentions_marks_and_images_of_the_source_do_not_travel() {
        let u = "https://graph.microsoft.com/v1.0/x/hostedContents/a/$value?x=1&y=2";
        let html = format!(
            "<p><at id=\"0\">谷本</at> xem</p><img src=\"{}\"><attachment id=\"f\"></attachment>",
            u.replace('&', "&amp;")
        );
        let co = html_chuyen(&html, &[(u.into(), Some("1".into()))]);
        assert_eq!(
            co,
            "<p>@谷本 xem</p><img src=\"../hostedContents/1/$value\" alt=\"image\">"
        );
        assert_eq!(html_chuyen(&html, &[(u.into(), None)]), "<p>@谷本 xem</p>");
        // Not in the text: put at the end.
        let cuoi = html_chuyen("<p>a</p>", &[("https://e.com/x".into(), Some("2".into()))]);
        assert!(cuoi.ends_with("<p><img src=\"../hostedContents/2/$value\" alt=\"image\"></p>"));
    }
}
