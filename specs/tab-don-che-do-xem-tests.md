# Tests: Tab Đơn xem theo chế độ xem

Trạng thái: **đã duyệt và khóa 2026-12-17**. Danh sách này bị khóa sau khi duyệt: không sửa test để cho mã qua. Muốn đổi phải quay lại bước 7 và xin duyệt lại.

Spec: [tab-don-che-do-xem.md](tab-don-che-do-xem.md). Việc: [tasks](tab-don-che-do-xem-tasks.md). Mã test: `crates/teams-plugin/tests/i_cx.rs`, đã viết; **cả 15 test đang đỏ** (chưa có mã), đúng yêu cầu của bước này.

Cách đọc và môi trường chung như [plugin-teams-tests.md](plugin-teams-tests.md): chạy `teams-plugin.exe` với máy chủ giả, nguồn `N1`, hai tài khoản `AI` và `Nguoi`, thư mục dữ liệu tạm; "lỗi" là mã thoát khác 0 và thông báo ở stderr. Mọi test kiểm token không lộ ra stdout/stderr (CX15).

**Hình dạng phản hồi SharePoint trong máy chủ giả là giả định của plan (G2).** T0 xác nhận. Nếu T0 cho thấy khác, phải sửa test và xin QA duyệt lại.

| ID | Yêu cầu | Cho | Khi | Thì |
|---|---|---|---|---|
| I-CX-01 | CX1, CX2, CX19 | Danh sách có chế độ xem "Tất cả các mục", "Tiến độ" (mặc định), một chế độ xem ẩn, một chế độ xem lịch | Mở tab Đơn | Ô chọn chỉ có hai chế độ xem bảng; mặc định "Tiến độ"; dòng được đọc bằng id của chế độ xem đó |
| I-CX-02 | CX3, CX4, CX8 | Chế độ xem có cột `Trạng thái, Mã đơn, Hạn` | Chọn chế độ xem | Cột đúng tên hiển thị và thứ tự; dòng giữ thứ tự server trả; mỗi dòng có `id` và `row_action` chi-tiet với tài khoản đang chọn |
| I-CX-03 | CX6, CX20 | Chế độ xem nhóm theo Trạng thái; đơn X, X, Y, trống | Chọn | Ba dòng tiêu đề theo thứ tự xuất hiện: X (2), Y (1), (Trống) (1); tiêu đề không có `id`; mỗi tiêu đề đứng trước đơn của nó |
| I-CX-04 | CX7 | Dòng có ô người (hai người), lựa chọn, ngày | Chọn | Tên người nối với nhau, không lộ email; chữ lựa chọn; ngày dạng `YYYY-MM-DD` |
| I-CX-05 | CX8, CX20 | 600 đơn | Chọn | 500 dòng đơn; thông báo nêu giới hạn 500 |
| I-CX-06 | CX2, CX14, CX18 | Máy chủ trả 403 khi đọc chế độ xem, kèm lý do | Mở tab | Vẽ bảng GD1 cũ; thông báo có nguyên văn lý do; các ô lọc vai cột hiện lại |
| I-CX-07 | CX18, GD1 | Đã chọn chế độ xem, nhập tìm "AB" | Lọc | Không có ô trạng thái, người làm, người check, độ khó; còn ô "Tìm mã đơn" và ô chế độ xem; kết quả chỉ còn đơn có "AB" |
| I-CX-08 | CX21 | Chế độ xem đang chọn không còn trên SharePoint | Mở tab | Thông báo nêu tên chế độ xem; dùng chế độ xem mặc định |
| I-CX-09 | CX9–CX11, CX13, CX10 | Tạo chế độ xem "Đơn gấp": 3 cột, sắp xếp giảm theo Hạn, bốn điều kiện lọc (bằng, của tôi, từ..đến, chứa), nhóm theo Trạng thái | Lưu rồi mở | `views.json` có chế độ xem; không có yêu cầu ghi nào gửi lên SharePoint; chế độ xem hiện trong ô chọn; bảng đúng cột; yêu cầu đọc dòng chứa `ViewXml`, `Eq`, `UserID`, `Geq`, `Leq`, `Contains`, `GroupBy`, `OrderBy` đúng giá trị |
| I-CX-10 | CX9 | Tên rỗng, trùng tên của ứng dụng, trùng tên chế độ xem SharePoint, dài 81 ký tự, 31 cột | Lưu | Mỗi trường hợp lỗi nêu lý do (tên, trùng, 80, 30); `views.json` không đổi |
| I-CX-11 | CX10 | Dòng lọc sai: cột lạ, phép lạ, ngày sai, "chứa" trên số, "chứa" trên ngày, "của tôi" sai chỗ | Lưu | Lỗi nêu số dòng; không lưu |
| I-CX-12 | CX12, CX13 | Chế độ xem của ứng dụng và chế độ xem SharePoint | Sửa, xóa từng loại | Của ứng dụng: sửa đổi tên và xóa được; của SharePoint: lỗi "chỉ đọc"; không có yêu cầu PATCH, DELETE, MERGE nào tới SharePoint |
| I-CX-13 | CX12, CX17 | Chế độ xem SharePoint có lọc, nhóm, sắp xếp | Nhân bản | Bản của ứng dụng có cột, nhóm, sắp xếp; không có bộ lọc; thông báo nói bộ lọc chưa chép; nhân bản lần hai cùng tên bị từ chối |
| I-CX-14 | CX17 | Chế độ xem của ứng dụng dùng cột đã bị xóa khỏi danh sách | Mở | Bảng vẫn hiện, bỏ cột đó; thông báo nêu tên cột |
| I-CX-15 | CX14 | `views.json` hỏng | Mở tab | Thông báo nêu `views.json`; tệp giữ nguyên, không bị xóa hay ghi đè |

## Test tay, bước 9 (tenant thật)

| ID | Yêu cầu | Việc |
|---|---|---|
| M-CX-01 | CX8, CX16, G3 | Hai theme và cửa sổ 375px: bố cục mới đọc được; bấm dòng đơn mở chi tiết; bấm dòng tiêu đề nhóm không làm gì |
| M-CX-02 | CX3–CX7, CX20 | Chọn từng chế độ xem của một danh sách đơn thật dưới 500 đơn, so với cùng chế độ xem trên Teams: cột, thứ tự cột, sắp xếp, bộ lọc, nhóm, số đếm khớp |
| M-CX-03 | CX5 | Chế độ xem có "của tôi": hai tài khoản khác nhau thấy hai tập đơn khác nhau, mỗi tập đúng người |
| M-CX-04 | CX9–CX11 | Tạo chế độ xem trong ứng dụng; kết quả khớp mong đợi khi đối chiếu bằng tay; Teams không thấy chế độ xem này |

## Kết quả test tay (2026-12-17, tenant thật, tài khoản `Main`)

| ID | Kết quả |
|---|---|
| M-CX-02 | **Đạt.** Người dùng so các chế độ xem với Teams: số đếm nhóm khớp. |
| M-CX-03 | **Đạt với một tài khoản.** "Của tôi" ra 187 đơn, đơn nào cũng có tài khoản đó ở cột người làm; so với 500 đơn mới nhất: 147 khớp, 0 thiếu, 0 thừa. **Chưa thử tài khoản thứ hai** (tài khoản AI chưa có giấy phép Teams). |
| M-CX-01 | **Đạt một phần.** Dựng màn hình bằng mã vẽ của AHW `staging`: theme sáng, tối, 375px đều đọc được, trang không cuộn ngang, bảng cuộn ngang trong khung, dòng nhóm không bấm được. Hai chỗ xấu: tiêu đề nhóm dồn vào cột đầu (xuống 4 dòng); nhiều dòng cao bất thường. Đã sửa: tiêu đề nhóm bỏ tên cột; ô dài hoặc nhiều dòng rút thành một dòng tối đa 80 ký tự. **Chưa kiểm lại sau sửa và chưa bấm thử trên cửa sổ app thật.** |
| M-CX-04 | Chưa làm (tạo chế độ xem trong ứng dụng qua giao diện; T0 đã chạy bốn chế độ xem tự tạo bằng dòng lệnh). |
