# Plan: G14 v2, phần plugin đợt 1 (việc B1)

Spec gốc: G14 v2 điều 2, 6, 7, 8, 9, 15 (mục D, phần plugin); hợp đồng ở [docs/hop-dong-tab-don.md](../docs/hop-dong-tab-don.md).

## Cách làm

1. **Đường mới cạnh đường cũ.** `tab don` có khóa `truy_van` trong stdin thì trả `view: "bang_don"` (dữ liệu); không có thì giữ bảng `sections` cũ, để mọi test khóa của chế độ xem SharePoint (I-CX, I-BG) không đổi. AHW A3 chuyển sang đường mới.
2. **Định nghĩa cột** từ `bieu_mau_tai` (đã có, nhớ 10 phút): thêm `nhieu` (`AllowMultipleValues`, loại `*Multi`) và `gia_tri` (`Choices`) vào `bieu_mau::Cot`. Kiểu ra theo `FieldKind`.
3. **CAML** (`teams-graph/src/truy_van.rs`): `BoBa {nhom, sap_xep, loc}` đọc từ JSON, kiểm cột và giá trị; `viewxml` dựng `Where` (HOẶC trong cột, VÀ giữa cột), `GroupBy`, `OrderBy` (nhóm dẫn đầu; mặc định `Created` giảm dần), `Aggregations COUNT(ID)`, `RowLimit Paged`.
4. **Nhóm**: dòng nhóm lấy theo `<cột>.groupdisp`, `<cột>.COUNT.group` mà SharePoint gửi, nên cột nhiều giá trị đúng như SharePoint trả (một `ID` ở hai nhóm); khóa dòng (nhóm, `ID`). Trang không có khóa nhóm nào thì rơi về so sánh chữ. Con trỏ mang `NextHref` và nhãn nhóm cuối để trang sau nối tiếp.
5. **Chế độ xem** `che_do_xem_luu` (`che-do-xem.json`, tách khỏi `views.json`): lưu, đổi tên, xóa; `ALL`, `Tiến độ` có sẵn. `Tiến độ` nhóm theo cột có vai `han`.
6. **Bỏ `tai_khoan`**: ô chọn tài khoản của hai tab (`don`, `che-do-xem`) bỏ; tab dùng `mac_dinh_workflow`.

## Rủi ro đã biết (chưa kiểm trên tenant thật)

- Dạng `LastRow` của `Aggregations` và các khóa `.groupdisp` ở trang sau của danh sách có nhóm (đã dựa vào T0 của spec chế độ xem cho trang đầu).
- `Eq` trên `MultiChoice`, `Includes` trên người nhiều giá trị.
