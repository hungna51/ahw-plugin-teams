# Checklist: Tab Đơn xem theo chế độ xem

Trạng thái: **đã duyệt 2026-12-17**. Soát [tab-don-che-do-xem.md](tab-don-che-do-xem.md) ngày 2026-12-17.

Câu hỏi soát: mỗi yêu cầu có viết được test đạt / không đạt mà không phải đoán không?

## Kết quả

| Nhóm | Số yêu cầu | Rõ, test được | Ghi chú |
|---|---|---|---|
| Chọn và hiển thị (CX1–CX8) | 8 | 8 | Sau khi sửa ở mục dưới |
| Tạo, sửa, xóa (CX9–CX14) | 6 | 5 | CX9: giới hạn nhập chưa nêu (mục "Còn mở") |
| Chung (CX15–CX17) | 3 | 2 | CX17 nêu chung chung, đã làm rõ |
| Thêm khi soát (CX18–CX21) | 4 | 4 | |

Hai yêu cầu cần xem kỹ nhất (tin ít nhất):
- **CX6/CX20** thứ tự nhóm và số đếm khi quá 500 đơn: khớp Teams chỉ kiểm được ở bước 9 với chế độ xem dưới 500 đơn.
- **CX5** "của tôi": test giả chỉ kiểm được rằng plugin gửi `<UserID/>`; lọc đúng người là việc của SharePoint, kiểm ở bước 9.

## Lỗ hổng đã tìm thấy và đã sửa trong spec

Hỏi lại PO (quay về bước 2), đã có câu trả lời:

| # | Lỗ hổng | Chốt |
|---|---|---|
| 1 | Các ô lọc theo vai cột (GD1) sống chung với chế độ xem thế nào | Ẩn khi đã chọn chế độ xem, giữ "Tìm mã đơn"; PO bổ sung bộ lọc sau (CX18) |

AI tự chốt khi soát, PO xem lại:

| # | Lỗ hổng | Đã ghi vào spec |
|---|---|---|
| 2 | Chế độ xem lịch, Kanban, ảnh, chế độ xem ẩn có hiện không | Không hiện (CX19) |
| 3 | Thứ tự nhóm | Theo thứ tự xuất hiện của đơn đã sắp xếp (CX20) |
| 4 | Số đếm nhóm khi quá 500 đơn | Chỉ đếm đơn đã đọc, báo rõ (CX20) |
| 5 | Chế độ xem đang chọn bị xóa trên SharePoint | Báo, về mặc định (CX21) |
| 6 | Nhân bản chế độ xem SharePoint chép gì | Cột, sắp xếp, nhóm; không chép bộ lọc, báo rõ (CX12) |

## Còn mở (QA quyết, không chặn bước 5)

- **CX9:** độ dài tối đa của tên và số cột tối đa. Đề xuất: tên 1–80 ký tự, tối đa 30 cột; test sẽ kiểm theo số này.
- **CX10:** phép "chứa" trên cột số hoặc ngày: đề xuất báo lỗi "phép không hợp với kiểu cột" ở biểu mẫu, không gửi lên SharePoint.
- **CX10:** khoảng ngày tính cả hai đầu (từ ≤ ngày ≤ đến).

## Phụ thuộc chưa kiểm

Plan mục 9 (G1–G5) là giả định về SharePoint, chưa chạy thử. Việc T0 kiểm trước khi viết mã chính; G1 sai thì plan đổi lớn và quay lại bước 3.
