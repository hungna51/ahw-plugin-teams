# Checklist: Plugin Teams cho AHW

Trạng thái: **bước 4 Checklist, chờ QA duyệt**. Soát [plugin-teams.md](plugin-teams.md) ngày 2026-12-15.

Câu hỏi soát: mỗi yêu cầu có viết được test đạt / không đạt mà không phải đoán không?

## Kết quả

| Nhóm | Số yêu cầu | Rõ, test được | Ghi chú |
|---|---|---|---|
| Tài khoản và cài đặt (TK) | 12 | 12 | |
| Hành động (WF + bảng) | 8 + 8 | 16 | |
| Đầu vào (DV) | 12 | 12 | |
| Chờ phản hồi (CP) | 8 | 8 | Nhóm mới |
| Giao diện (GD) | 9 | 8 | GD3: xem mục "Còn mở" |
| Khung AHW (KH) | 8 | 8 | Test nằm ở repo ahworkflow |

## Lỗ hổng đã tìm thấy và đã sửa trong spec

Hỏi lại PO (quay về bước 2), đã có câu trả lời:

| # | Lỗ hổng | Chốt |
|---|---|---|
| 1 | Đơn bị trả về sửa thì chạy thế nào | Job dừng ở khối chờ phản hồi; người check tag tài khoản AI trong chuỗi đơn thì job chạy tiếp (nhóm CP) |
| 2 | Job chờ duyệt có tính vào giới hạn không | Không tính; job chờ phản hồi cũng không tính |
| 3 | WF3 ghi "chạy tiếp" nhưng AHW phải bấm tay | Phải tự chạy tiếp sau khi đăng nhập lại (thêm KH8) |
| 4 | "Người phụ trách" là cột nào | Người dùng gán vai cột cho từng nguồn; spec dùng "người làm" |
| 5 | Phát hiện tin mới bằng cách nào | Đọc chuỗi của đơn đang đỗ mỗi 60 giây, chỉ tính tin tag tài khoản của khối |
| 6 | Giữ ấm hội thoại AI 8 giờ | Tách spec riêng ở ahworkflow |
| 7 | Job chờ phản hồi có hết hạn không | Không |

AI tự chốt khi soát, PO xem lại:

| # | Lỗ hổng | Đã ghi vào spec |
|---|---|---|
| 8 | Bộ lọc nhiều cột kết hợp thế nào | Mọi vai cột có khai đều phải khớp; mỗi vai một danh sách giá trị (DV1) |
| 9 | Bộ lọc trống có chạy mọi đơn không | Không cho: bật "tự nhận đơn" thì phải có ít nhất một vai cột (DV2) |
| 10 | Đơn khớp lại trong lúc job trước còn sống | Không tạo job mới; mỗi đơn một job chưa kết thúc cho mỗi khối (DV3) |
| 11 | Đổi bộ lọc có chạy các đơn đang khớp không | Không, coi như lần chạy đầu (DV7) |
| 12 | Trần chung của plugin mặc định bao nhiêu | 3 (DV8) |
| 13 | Job tạm dừng vì lỗi có tính vào giới hạn không | Có (thuật ngữ "Job đang chạy") |
| 14 | Workflow phân loại cần ghi độ khó, nhưng "Sửa đơn" chỉ có 3 cột | Sửa được mọi cột có vai |
| 15 | Gửi tin khi đơn chưa có chuỗi | Tạo chuỗi mới; riêng khối chờ phản hồi thì lỗi (CP7) |
| 16 | Liệt kê đơn trả bao nhiêu | Tối đa 100, chỉnh được, có cờ "còn nữa" |
| 17 | Bảng đơn quá 500 dòng | Hiện 500 đầu, báo cần lọc (GD1) |
| 18 | Tải tệp trong tab lưu ở đâu | Thư mục tải về trong cài đặt, mặc định Downloads (GD4) |
| 19 | Đăng xuất tài khoản đang là mặc định | Lựa chọn mặc định thành trống (TK10) |
| 20 | `tenantId`, `clientId` nhập ở đâu | Cài đặt plugin (TK11) |
| 21 | Mất mạng lúc đang nghe | Chờ rồi thử lại, khối không lỗi (DV11) |
| 22 | Hai người sửa cùng một đơn | Thử lại một lần rồi lỗi, không ghi đè (WF8) |
| 23 | Tệp lớn vượt 30 giây của tab | Thêm KH9 |
| 24 | AHW cấm nối vòng, vậy vòng sửa và gửi check lại làm sao | Workflow gọi lại chính nó (CP8, DV10) |
| 25 | GD6 cũ ghi "theo DESIGN.md" nhưng tab do AHW vẽ | Đổi thành yêu cầu cho các kiểu tab mới của AHW (GD9) |
| 26 | Thiếu yêu cầu cho nguồn sai hoặc thiếu vai cột | Thêm WF7 |

## Còn mở

Không chặn bước 7, nhưng QA nên biết:

1. **GD3, thẻ Adaptive trong chuỗi đơn.** Spec ghi hiện "văn bản, ảnh, tệp kèm". Tin dạng thẻ (đơn mới do Lists tạo) sẽ hiện dạng văn bản rút gọn; chưa định nghĩa "rút gọn" tới đâu. Đề xuất: test chỉ kiểm tiêu đề thẻ có hiện.
2. **CP4 và hướng dẫn của Microsoft.** Đọc chuỗi mỗi 60 giây trái hướng dẫn "một lần mỗi ngày". Không test được trước; chỉ biết khi chạy thật.
3. **Giới hạn 2560 byte của Windows Credential Manager** so với độ dài refresh token: chưa thử. Nếu phải cắt token thành nhiều mục thì TK4 và TK8 phải xóa hết các mục.
4. **KH4, KH5, KH6, KH8** mới ở mức yêu cầu; repo ahworkflow sẽ có spec và test riêng cho từng mục.
5. **Chưa chạy thử gì.** Mọi nhận định về AHW và OhtaTeams là từ đọc mã.

## Soát chéo spec với plan

Plan viết trước các thay đổi ở trên. Đã thêm mục 15 vào plan cho: khối chờ phản hồi, KH8, KH9, tự chạy tiếp sau đăng nhập, vai cột, công tắc "tự nhận đơn". Bước 6 (Analyze) sẽ soát lại toàn bộ.
