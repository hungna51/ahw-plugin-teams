# Spec: Plugin Teams cho AHW

Trạng thái: **bước 3 Plan, chờ tech lead duyệt**. Plan: [plugin-teams-plan.md](plugin-teams-plan.md).

## Mục tiêu

AHW có một plugin thay hẳn OhtaTeams cho đơn trên Microsoft Lists, tin nhắn Teams và tệp đính kèm. Đơn trên Teams là đầu vào của workflow: đơn khớp bộ lọc tự chạy workflow. Plugin đăng nhập được nhiều tài khoản Teams cùng lúc.

## Thuật ngữ

| Từ | Nghĩa |
|---|---|
| Tài khoản | Một người dùng Microsoft 365 đã đăng nhập vào plugin. |
| Nhãn | Tên tự đặt cho một tài khoản (ví dụ `AI`, `Hùng`). Duy nhất trong plugin. Khối và công cụ gọi tài khoản bằng nhãn. |
| Tài khoản cho workflow | Tài khoản dùng khi khối để trống nhãn. Chọn trong cài đặt plugin. |
| Tài khoản AI | Tài khoản dùng khi công cụ AI không truyền nhãn. Chọn trong cài đặt plugin. |
| Đơn | Một dòng trong danh sách đơn trên Microsoft Lists. |
| Chuỗi đơn | Chuỗi tin nhắn của một đơn trong kênh Teams. |
| Khối đầu vào | Khối "Đơn từ Teams" do plugin khai báo, đặt ở đầu workflow. Mỗi đơn khớp bộ lọc thành một job. |
| Nguồn | Một danh sách đơn đã khai trong plugin, có tên riêng. Khối và tab chọn nguồn theo tên. |
| Kho hoàn thành | Các thư mục đơn đã làm xong trên máy hoặc ổ mạng, khai trong cài đặt. |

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
- **TK8.** Nút "Đăng xuất tất cả" xóa mọi token của plugin. Gỡ plugin không tự xóa token, vì AHW không báo cho plugin khi bị gỡ.
- **TK9.** Đổi tên và xóa nhãn luôn được phép. Trước khi làm, plugin cảnh báo rằng workflow đang dùng nhãn cũ sẽ lỗi.
- **TK10.** Tài khoản AI là tài khoản Microsoft 365 thật có giấy phép Teams và ở trong kênh đơn. Thiếu quyền thì hành động lỗi kèm lý do từ Microsoft.

### Hành động cho workflow

Mỗi hành động có cả dạng khối (`[[block]]`) và dạng công cụ (`[[tool]]`), nhận thêm tham số nguồn và nhãn tài khoản. Công cụ ghi bắt buộc truyền nhãn tài khoản; các trường hợp khác nhãn là tùy chọn.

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

### Đầu vào workflow

- **DV1.** Khối đầu vào có bộ lọc theo cột của đơn: trạng thái, người phụ trách, độ khó.
- **DV2.** Một đơn lần đầu khớp bộ lọc của một khối tạo đúng một job cho workflow đó. Cùng đơn không tạo job lần hai, kể cả sau khi tắt mở AHW.
- **DV3.** Job mang theo: mã đơn, mọi cột của đơn, danh sách tệp đính kèm.
- **DV4.** Plugin hỏi thay đổi mỗi 30 giây (chỉnh được, 15 đến 300 giây). Không có tín hiệu đẩy.
- **DV11.** Lần chạy đầu tiên của một khối đầu vào, các đơn đang khớp bộ lọc không tạo job; chỉ đơn khớp về sau mới tạo.
- **DV5.** Plugin chỉ nghe đơn mới khi workflow đang chạy trong AHW. Đơn tới lúc AHW tắt được nhận ở lần nghe đầu tiên sau khi mở, không bị sót.
- **DV6.** Mỗi khối đầu vào có "số đơn chạy cùng lúc tối đa", mặc định 1.
- **DV7.** Cài đặt plugin có trần chung cho tổng số job từ Teams đang chạy của mọi workflow.
- **DV8.** Đơn vượt DV6 hoặc DV7 xếp hàng theo thứ tự tới, hiện trong hàng đợi, không bị bỏ.
- **DV9.** Một workflow gọi thẳng được workflow khác và truyền đơn sang. Dùng cho: workflow phân loại chấm độ khó, đơn dễ thì gọi workflow làm đơn. Job được gọi cũng tính vào DV7.
- **DV10.** Khối đầu vào dùng tài khoản theo nhãn như mọi hành động khác (WF1 đến WF3).

### Giao diện

- **GD1.** Tab "Đơn": bảng đơn, lọc và tìm, mở một đơn để xem chi tiết.
- **GD2.** Trong chi tiết đơn: sửa trạng thái, hạn, người phụ trách.
- **GD3.** Trong chi tiết đơn: xem chuỗi đơn, soạn và gửi tin, tag người, đính tệp.
- **GD4.** Trong chi tiết đơn: danh sách tệp, tải về, đính tệp mới.
- **GD5.** Mọi tab thao tác có ô chọn tài khoản đang dùng. Thao tác bấm tay dùng đúng tài khoản đang chọn.
- **GD7.** Tab "Kho hoàn thành": liệt kê và tìm theo mã các thư mục đơn trong kho hoàn thành; mở thư mục. Chỉ đọc.
- **GD9.** Tab "Thiết lập": khai nhiều nguồn (nhóm, kênh, danh sách), đặt tên và ánh xạ cột cho từng nguồn.
- **GD8.** Chọn người phụ trách và người được tag từ danh sách thành viên kênh đơn.
- **GD6.** Giao diện theo `DESIGN.md`: theme sáng và tối, màn hình 375px.

### Khung AHW (thay đổi trong repo ahworkflow)

- **KH1.** Khung tab có thêm kiểu hiển thị cho chuỗi tin nhắn và ô nhập (soạn tin, sửa trường). Kiểu mới là khái niệm chung, không chứa từ riêng của OHTA hay Teams.
- **KH2.** Tiến trình của tab nhận được cài đặt của plugin như khối và công cụ. Đọc mã thấy `run_tab` hiện truyền môi trường rỗng; cần chạy thử để xác nhận trước khi sửa.
- **KH3.** Bỏ. AHW đã hiện tham số công cụ trong hộp hỏi; công cụ ghi bắt buộc truyền nhãn nên WF5 đạt mà không sửa AHW.
- **KH4.** Plugin khai báo được khối đầu vào. AHW giữ một tiến trình nghe của plugin chạy suốt lúc app mở; mỗi mục tiến trình báo về thành một job. Tắt plugin hoặc tắt app thì tiến trình dừng. Thay quyết định cũ "không làm hook chạy ngầm" của G5.
- **KH5.** Khối đầu vào có giới hạn số job chạy cùng lúc; job vượt giới hạn xếp hàng.
- **KH6.** Khối dựng sẵn để một workflow gọi workflow khác, truyền dữ liệu có cấu trúc và tệp. `ahw trigger` sẵn có không đủ: chỉ nhận một tệp và văn bản thô.
- **KH7.** Cài đè một plugin đã có, giữ cài đặt.

## Ngoài phạm vi

- Phòng AI, Thử nhanh, Mẫu vẽ DXF, CAD.
- Nghe đơn mới khi AHW tắt.
- Ghim đơn, tính giá.
- Tín hiệu đẩy và máy chủ trung gian.
- Tự chạy workflow khi mở AHW (hiện phải bấm Run).
- Nhiều tenant.
- Chat 1-1 và chat nhóm ngoài kênh.
- Kho plugin trực tuyến.

## Rủi ro

- **AI bị lừa mượn tên.** Tin nhắn Teams có thể chứa chữ dụ AI gửi bằng tài khoản người thật. Chặn duy nhất là hộp hỏi ở quyết định 11. Khối `ai` bật `allow_irreversible` thì không còn chặn nào.
- **Một đợt duy nhất.** Workflow chưa dùng được Teams cho tới khi xong cả khung tab mới.
- **Khung AHW phải sửa nhiều.** Sáu mục KH, trong đó KH4 là khái niệm mới (tiến trình plugin chạy lâu). Plugin không xong được nếu khung chưa xong.
- **Repo công khai.** Mã Graph chép từ `ohta-teams-core` sẽ công khai. Phải soát trước khi chép: không có `clientId`, `tenantId`, tên kênh, tên người, đường dẫn nội bộ trong mã.
- **AI tự nhận đơn.** Đơn khớp bộ lọc chạy workflow không cần người bấm. Bộ lọc sai có thể chạy hàng loạt đơn; DV6 và DV7 là chặn duy nhất.
- **Quyền mới.** Lấy người từ thành viên kênh cần `ChannelMember.Read.All`, quản trị viên phải cấp phép.
- **Chưa đọc mã `ohta-teams-core`.** Chưa biết công sửa sang nhiều tài khoản.
