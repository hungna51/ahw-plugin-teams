# Spec: Plugin Teams cho AHW

Trạng thái: **bước 1 Specify, chờ PO duyệt**.

## Mục tiêu

AHW có một plugin làm được việc của OhtaTeams (đơn trên Microsoft Lists, tin nhắn Teams, tệp đính kèm), dùng được trong workflow, và đăng nhập được nhiều tài khoản Teams cùng lúc.

## Thuật ngữ

| Từ | Nghĩa |
|---|---|
| Tài khoản | Một người dùng Microsoft 365 đã đăng nhập vào plugin. |
| Nhãn | Tên tự đặt cho một tài khoản (ví dụ `AI`, `Hùng`). Duy nhất trong plugin. Khối và công cụ gọi tài khoản bằng nhãn. |
| Tài khoản cho workflow | Tài khoản dùng khi khối để trống nhãn. Chọn trong cài đặt plugin. |
| Tài khoản AI | Tài khoản dùng khi công cụ AI không truyền nhãn. Chọn trong cài đặt plugin. |
| Đơn | Một dòng trong danh sách đơn trên Microsoft Lists. |
| Chuỗi đơn | Chuỗi tin nhắn của một đơn trong kênh Teams. |

## Quyết định đã chốt

Xem [docs/decisions.md](../docs/decisions.md). Các số "quyết định N" bên dưới trỏ tới tệp đó.

## Yêu cầu

### Tài khoản

- **TK1.** Tab "Tài khoản" liệt kê các tài khoản: nhãn, tên hiển thị, email, trạng thái (đang đăng nhập / cần đăng nhập lại).
- **TK2.** Nút "Thêm tài khoản" mở trình duyệt hệ thống để đăng nhập. Đăng nhập xong, người dùng đặt nhãn.
- **TK3.** Nhãn trùng thì từ chối và báo rõ.
- **TK4.** Đăng xuất một tài khoản xóa token của tài khoản đó khỏi Windows Credential Manager. Các tài khoản khác không bị ảnh hưởng.
- **TK5.** Token không bao giờ ghi ra tệp, nhật ký, hay đầu ra của khối và công cụ.
- **TK6.** Plugin giữ token riêng, không dùng chung `token.bin` của OhtaTeams.
- **TK7.** Cài đặt plugin có hai lựa chọn: tài khoản cho workflow và tài khoản AI. Cả hai chọn từ danh sách nhãn.
- **TK8.** Gỡ plugin xóa mọi token của plugin.

### Hành động cho workflow

Mỗi hành động có cả dạng khối (`[[block]]`) và dạng công cụ (`[[tool]]`), nhận thêm tham số nhãn tài khoản tùy chọn.

| Hành động | Việc | Mức |
|---|---|---|
| Liệt kê đơn | Lọc theo trạng thái, người phụ trách, hạn | `read` |
| Đọc đơn | Mọi cột của một đơn | `read` |
| Sửa đơn | Đổi trạng thái, hạn, người phụ trách | `irreversible` |
| Liệt kê tệp của đơn | Tên, kích thước, ngày | `read` |
| Tải tệp | Lưu vào workspace của job | `read` |
| Đính tệp lên đơn | Từ một đường dẫn trong workspace | `irreversible` |
| Đọc chuỗi đơn | Tin nhắn và tệp kèm theo | `read` |
| Gửi tin vào chuỗi đơn | Nội dung, tag người, tệp kèm | `irreversible` |

- **WF1.** Nhãn không tồn tại: hành động lỗi, thông báo nêu nhãn và danh sách nhãn hiện có.
- **WF2.** Để trống nhãn mà chưa đặt tài khoản mặc định tương ứng: hành động lỗi, thông báo chỉ tới cài đặt plugin.
- **WF3.** Tài khoản cần đăng nhập lại: khối tạm dừng với lý do "Tài khoản `<nhãn>` cần đăng nhập lại". Đăng nhập lại xong, job đang chờ chạy tiếp, không mất dữ liệu đầu vào.
- **WF4.** Đầu ra của hành động ghi luôn có nhãn tài khoản đã dùng.
- **WF5.** Hộp hỏi của trợ lý trước một hành động ghi hiện: hành động, nhãn tài khoản, đơn, nội dung sẽ gửi.

### Giao diện

- **GD1.** Tab "Đơn": bảng đơn, lọc và tìm, mở một đơn để xem chi tiết.
- **GD2.** Trong chi tiết đơn: sửa trạng thái, hạn, người phụ trách.
- **GD3.** Trong chi tiết đơn: xem chuỗi đơn, soạn và gửi tin, tag người, đính tệp.
- **GD4.** Trong chi tiết đơn: danh sách tệp, tải về, đính tệp mới.
- **GD5.** Mọi tab thao tác có ô chọn tài khoản đang dùng. Thao tác bấm tay dùng đúng tài khoản đang chọn.
- **GD6.** Giao diện theo `DESIGN.md`: theme sáng và tối, màn hình 375px.

### Khung AHW (thay đổi trong repo ahworkflow)

- **KH1.** Khung tab có thêm kiểu hiển thị cho chuỗi tin nhắn và ô nhập (soạn tin, sửa trường). Kiểu mới là khái niệm chung, không chứa từ riêng của OHTA hay Teams.
- **KH2.** Tiến trình của tab nhận được cài đặt của plugin như khối và công cụ. Đọc mã thấy `run_tab` hiện truyền môi trường rỗng; cần chạy thử để xác nhận trước khi sửa.
- **KH3.** Hộp hỏi của trợ lý hiện được các tham số của công cụ, đủ cho WF5.

## Ngoài phạm vi

- Phòng AI, Thử nhanh, Mẫu vẽ DXF, CAD.
- Sự kiện Teams hoặc Lists kích hoạt workflow; đồng bộ nền.
- Nhiều tenant.
- Chat 1-1 và chat nhóm ngoài kênh.
- Kho plugin trực tuyến.

## Rủi ro

- **AI bị lừa mượn tên.** Tin nhắn Teams có thể chứa chữ dụ AI gửi bằng tài khoản người thật. Chặn duy nhất là hộp hỏi ở quyết định 11. Khối `ai` bật `allow_irreversible` thì không còn chặn nào.
- **Một đợt duy nhất.** Workflow chưa dùng được Teams cho tới khi xong cả khung tab mới.
- **Ba nơi phụ thuộc.** Repo plugin, `OHTA_TOOL` (crate), ahworkflow (khung tab). Sửa crate cho nhiều tài khoản có thể ảnh hưởng OhtaTeams đang chạy.
- **Chưa đọc mã `ohta-teams-core`.** Chưa biết công sửa sang nhiều tài khoản.

## Câu hỏi cho bước 2 (Clarify)

1. "Đầy đủ như OhtaTeams" gồm những màn hình nào ngoài GD1 đến GD4? Kho hoàn thành, ghim đơn, tính giá có thuộc bản này không?
2. Đổi hoặc xóa một nhãn đang được workflow dùng: chặn, hay cho phép rồi khối báo lỗi khi chạy?
3. Tài khoản AI là một tài khoản Microsoft 365 thật đã có giấy phép Teams chưa?
4. Người phụ trách và người được tag chọn từ đâu: danh bạ tenant hay danh sách cố định?
5. Tên repo mới và tên plugin (`id` trong `plugin.toml`)?
6. OhtaTeams và plugin chạy song song lâu dài, hay plugin thay hẳn OhtaTeams?
