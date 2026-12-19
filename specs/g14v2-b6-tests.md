# Tests: B6

Mã: `crates/teams-plugin/tests/i_tg.rs` (tag), `i_sn.rs` (sửa nhiều); đơn vị ở `teams-graph/src/tag.rs`, `truy_van.rs`, `ghi.rs`.

| ID | Khi | Thì |
|---|---|---|
| I-TG-01 | `tag ds` với cài đặt | Bộ mặc định theo cài đặt và lựa chọn của cột; `*` là phần còn lại; không truy vấn dữ liệu |
| I-TG-02 | `tag ds` không cài đặt | 6 tag của đơn hàng |
| I-TG-03 | `tag dem` | Một truy vấn tổng hợp mỗi tag, chỉ theo chế độ xem; Quá hạn cùng CAML Filters |
| I-TG-04 | `dem` theo chế độ xem đã lưu; thiếu vai trạng thái | Giữ `loc` bỏ nhóm; chỉ còn Tất cả |
| I-TG-05 | tạo, sửa, ẩn, xóa, khôi phục, thứ tự | Lưu theo tài khoản; Tất cả đứng đầu |
| I-TG-06 | thao tác sai | Lỗi tiếng Việt; tệp không đổi |
| I-TG-07 | `tag.json` hỏng | Nêu trong `ghi_chu`; không ghi đè |
| I-TG-08 | `truy_van.tag` | Hoặc giữa tag, Và với chế độ xem và `loc`; Tất cả không lọc |
| I-TG-09 | tag khác cột, tên lạ, không phải danh sách | Lỗi trước khi gửi truy vấn |
| I-TG-10 | tag tự tạo; tag mặc định đã ẩn | Lọc được; ẩn thì không chọn được |
| I-TG-11 | `con_tro` | Thuộc về tag đã sinh ra nó |
| I-SN-01 | `sua-nhieu` | Chỉ trường đã chạm; đơn thiếu quyền bỏ qua và báo |
| I-SN-02 | nhiều lựa chọn, `null` | Thay cả tập; xóa giá trị |
| I-SN-03 | 45 đơn | Ba lô 20, 20, 5 |
| I-SN-04 | một đơn bị từ chối trong lô | Có trong `loi` kèm lý do; đơn khác vẫn ghi |
| I-SN-05 | yêu cầu sai | Lỗi; không đọc quyền, không ghi |
| I-SN-06 | không đọc được quyền | Bỏ qua đơn đó |
| I-SN-07 | lô hỏng cả lô | Mọi đơn của lô trong `loi` |

## Test khóa đã đổi

- `i_td_18` (điều 10 của G14 v2): bỏ `tag: ["x"]` khỏi vòng "chưa được hỗ trợ" (tag đã được hỗ trợ), thêm kiểm `tag: 1` báo "`tag`". `ids` giữ nguyên.
- `i_td_09`: bỏ dòng `tag: ["Quá hạn"]` (đã hỗ trợ; thay bằng I-TG-09). `ids` giữ nguyên.
