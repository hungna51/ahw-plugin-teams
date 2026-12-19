# Plan: B6 (G14 v2 điều 10, 11, 14, phần plugin)

Spec: G14 v2 điều 10 (tag), 11 (Quá hạn), 12 (tải theo lô, đã có từ B1), 14.3 (sửa nhiều); G16 điều 18 mục 5, 8 và M15. Hợp đồng: `docs/hop-dong-tab-don.md`.

## Cách làm

- `teams-graph/src/tag.rs`: bộ tag mặc định lập từ cột trạng thái và hạn (không ghi cứng trạng thái trong logic; bộ của nguồn đơn lấy từ cài đặt `tag_mac_dinh`, nguồn "theo trạng thái" từ cài đặt `nguon_tag_theo_trang_thai`), tag tự tạo lưu theo (danh sách, tài khoản) trong `tag.json`, ghi nguyên tử bằng `che_do_luu::ghi_nguyen_tu` (chép từ cách ghi của chế độ xem).
- `truy_van.rs`: `BoBa.tag = (cột, [bộ lọc])`, thêm một điều kiện `Or` giao với `Where` của chế độ xem; Quá hạn dùng lại `tuong_doi(QuaHan)`.
- `tab_tag.rs`: lệnh `tab tag` (ds, dem, tao, sua, an, khoi-phuc, thu-tu) và `chon_tag` cho `truy_van.tag`. Chỗ móc vào `tab_bang_don.rs` chỉ một dòng.
- `tab_sua_nhieu.rs` + `GraphClient::sua_lo`: kiểm hết trước khi ghi; quyền từng đơn; `$batch` 20 đơn một lô; chỉ trường đã chạm.

## Quyết định (chi tiết ở `quyet-dinh.md` của điều phối)

- Số đếm: một truy vấn tổng hợp cho **mỗi tag** (không phải một truy vấn nhóm cho tất cả): truy vấn nhóm của SharePoint cắt nhóm cột nhiều giá trị nên số đếm chỉ gần đúng; mỗi tag một truy vấn một dòng cho số đúng.
- "Trạng thái ít gộp vào Khác": theo thứ tự lựa chọn của danh sách (8 tag đầu), vì đếm theo số đơn cần truy vấn ở mọi lần mở tab.
- `sua-nhieu` không dùng `If-Match`: người khác sửa cùng lúc chỉ mất ở trường đã chạm.
- Móc đồng bộ sau ghi của G15 (B5): chưa có trên `main`; `sau_khi_ghi` trong `tab_sua_nhieu.rs` là chỗ gọi.
