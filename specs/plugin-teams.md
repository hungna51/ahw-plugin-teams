# Spec: Plugin Teams cho AHW

Trạng thái: **bước 8 Implement**. Bộ test đã khóa 2026-12-15. [Plan](plugin-teams-plan.md) · [Checklist](plugin-teams-checklist.md) · [Tasks](plugin-teams-tasks.md) · [Tests](plugin-teams-tests.md).

## Mục tiêu

AHW có một plugin thay hẳn OhtaTeams cho đơn trên Microsoft Lists, tin nhắn Teams và tệp đính kèm. Đơn trên Teams là đầu vào của workflow: đơn khớp bộ lọc tự chạy workflow. Workflow dừng chờ được phản hồi của người check trong chuỗi đơn. Plugin đăng nhập được nhiều tài khoản Teams cùng lúc.

## Thuật ngữ

| Từ | Nghĩa |
|---|---|
| Tài khoản | Một người dùng Microsoft 365 đã đăng nhập vào plugin. |
| Nhãn | Tên tự đặt cho một tài khoản (ví dụ `AI`, `Hùng`). Duy nhất trong plugin. Khối và công cụ gọi tài khoản bằng nhãn. |
| Tài khoản cho workflow | Tài khoản dùng khi khối để trống nhãn. Chọn trong tab Tài khoản. |
| Tài khoản AI | Tài khoản dùng khi công cụ đọc không truyền nhãn. Chọn trong tab Tài khoản. |
| Nguồn | Một danh sách đơn đã khai trong plugin (nhóm, kênh, danh sách), có tên riêng. Khối và tab chọn nguồn theo tên. |
| Vai cột | Ý nghĩa người dùng gán cho một cột của nguồn: trạng thái, hạn, người làm, người check, độ khó. Mỗi nguồn gán riêng. |
| Người làm | Người ở cột mang vai "người làm" của nguồn. "Giao đơn" là ghi vào cột này. |
| Đơn | Một dòng trong danh sách của một nguồn. |
| Chuỗi đơn | Chuỗi tin nhắn của một đơn trong kênh Teams. |
| Khối đầu vào | Khối "Đơn từ Teams" do plugin khai báo, đặt ở đầu workflow. |
| Khối chờ phản hồi | Khối do plugin khai báo; job dừng tại đây tới khi chuỗi đơn có tin tag tài khoản của khối. |
| Job đang chạy | Job chưa kết thúc và không đang đỗ ở khối duyệt hay khối chờ phản hồi. Job tạm dừng vì lỗi vẫn là đang chạy. |
| Kho hoàn thành | Các thư mục đơn đã làm xong trên máy hoặc ổ mạng, khai trong cài đặt. Tab này đã bỏ, xem GD7. |

## Quyết định đã chốt

Xem [docs/decisions.md](../docs/decisions.md).

## Yêu cầu

### Tài khoản và cài đặt

- **TK1.** Tab "Tài khoản" liệt kê các tài khoản: nhãn, tên hiển thị, email, trạng thái (đang đăng nhập / cần đăng nhập lại).
- **TK2.** Nút "Thêm tài khoản" mở trình duyệt hệ thống để đăng nhập. Đăng nhập xong, người dùng đặt nhãn.
- **TK3.** Nhãn trùng thì từ chối và báo rõ.
- **TK4.** Đăng xuất một tài khoản xóa token của tài khoản đó khỏi Windows Credential Manager. Các tài khoản khác không bị ảnh hưởng.
- **TK5.** Token không bao giờ ghi ra tệp, nhật ký, hay đầu ra của khối, công cụ và tab.
- **TK6.** Plugin giữ token riêng, không dùng chung `token.bin` của OhtaTeams.
- **TK7.** Tab "Tài khoản" có hai lựa chọn: tài khoản cho workflow và tài khoản AI. Cả hai chọn từ danh sách nhãn. Plugin tự lưu hai lựa chọn này, không nằm trong cài đặt của AHW.
- **TK8.** Nút "Đăng xuất tất cả" xóa mọi token của plugin. Gỡ plugin không tự xóa token.
- **TK9.** Đổi nhãn luôn được phép. Trước khi đổi, plugin hỏi xác nhận kèm cảnh báo: khối đang ghi nhãn cũ sẽ lỗi. Plugin không biết khối nào đang dùng nhãn.
- **TK10.** Đăng xuất tài khoản đang là mặc định (TK7) thì lựa chọn mặc định đó thành trống.
- **TK11.** Cài đặt plugin có `tenantId`, `clientId` và tên công ty. Thiếu `tenantId` hoặc `clientId` thì mọi hành động lỗi, thông báo chỉ tới cài đặt.
- **TK12.** Hành động thiếu quyền (ví dụ tài khoản không ở trong kênh) lỗi kèm nguyên văn lý do từ Microsoft.

### Hành động cho workflow

Mỗi hành động có cả dạng khối và dạng công cụ, nhận tham số nguồn và nhãn tài khoản. Công cụ ghi bắt buộc truyền nhãn; các trường hợp khác nhãn là tùy chọn.

| Hành động | Việc | Mức |
|---|---|---|
| Liệt kê đơn | Lọc theo các vai cột. Trả tối đa 100 đơn (chỉnh được) kèm cờ "còn nữa", tổng số đơn khớp, tên các nguồn đã khai, và mỗi đơn đã xong hay chưa theo cài đặt "Trạng thái đã xong". Nêu được đầu tên cột để lấy thêm cột (G23 của AHW) | `read` |
| Đọc đơn | Mọi cột của một đơn | `read` |
| Sửa đơn | Ghi các cột có vai: trạng thái, hạn, người làm, người check, độ khó | `irreversible` |
| Liệt kê tệp của đơn | Tên, kích thước, ngày | `read` |
| Tải tệp | Lưu vào workspace của job | `read` |
| Đính tệp lên đơn | Từ một đường dẫn trong workspace | `irreversible` |
| Đọc chuỗi đơn | Tin nhắn và tệp kèm theo | `read` |
| Gửi tin vào chuỗi đơn | Nội dung, tag người, tệp kèm. Đơn chưa có chuỗi thì tạo chuỗi mới | `irreversible` |

- **WF1.** Nhãn không tồn tại: hành động lỗi, thông báo nêu nhãn và danh sách nhãn hiện có.
- **WF2.** Để trống nhãn mà chưa đặt tài khoản mặc định tương ứng: hành động lỗi, thông báo chỉ tới tab Tài khoản.
- **WF3.** Tài khoản cần đăng nhập lại, hành động dạng khối: job đỗ tại khối với lý do "Tài khoản `<nhãn>` cần đăng nhập lại", giữ nguyên dữ liệu đầu vào. Đăng nhập lại tài khoản đó xong, job tự chạy tiếp, không cần bấm gì trong workflow.
- **WF4.** Tài khoản cần đăng nhập lại, hành động dạng công cụ: công cụ trả lỗi cùng nội dung cho AI.
- **WF5.** Đầu ra của hành động ghi luôn có nhãn tài khoản đã dùng.
- **WF6.** Hộp hỏi của trợ lý trước một hành động ghi hiện tên hành động và các tham số, trong đó có nhãn tài khoản, đơn, nội dung sẽ gửi.
- **WF7.** Nguồn không tồn tại, hoặc nguồn chưa gán vai cột mà hành động cần: hành động lỗi, thông báo nêu tên nguồn và vai cột thiếu.
- **WF8.** Đơn đã bị người khác sửa trong lúc ghi: thử lại một lần với dữ liệu mới; vẫn xung đột thì lỗi, không ghi đè.

### Đầu vào workflow

- **DV1.** Khối đầu vào chọn một nguồn và có bộ lọc theo vai cột. Mỗi vai cột nhận một danh sách giá trị chấp nhận. Đơn khớp khi mọi vai cột có khai đều khớp. Vai cột để trống thì không lọc theo vai đó.
- **DV2.** Khối có công tắc "tự nhận đơn". Tắt: khối không tự tạo job, chỉ nhận job do workflow khác gọi (DV10). Bật: bộ lọc phải có ít nhất một vai cột, thiếu thì khối báo lỗi cấu hình.
- **DV3.** Đơn chuyển từ không khớp sang khớp bộ lọc tạo một job. Mỗi đơn có nhiều nhất một job chưa kết thúc cho mỗi khối đầu vào: đơn khớp lại trong lúc job trước chưa kết thúc thì không tạo job mới. Giới hạn này chỉ áp cho job tự nhận; job do workflow gọi (DV10) luôn được tạo.
- **DV4.** Tắt mở AHW không làm một đơn tạo job lần hai và không làm sót đơn khớp trong lúc tắt.
- **DV5.** Job mang theo: tên nguồn, mã đơn, id đơn, mọi cột của đơn, danh sách tệp đính kèm.
- **DV6.** Plugin hỏi thay đổi của danh sách mỗi 30 giây (chỉnh được, 15 đến 300 giây). Chỉ khi workflow đang chạy trong AHW.
- **DV7.** Lần chạy đầu tiên của một khối đầu vào, và lần đầu sau khi đổi nguồn hoặc bộ lọc của khối: các đơn đang khớp không tạo job; chỉ đơn khớp về sau mới tạo.
- **DV8.** Mỗi khối đầu vào có "số đơn chạy cùng lúc tối đa", mặc định 1. Cài đặt plugin có trần chung cho tổng số job đang chạy từ mọi khối đầu vào Teams của mọi workflow, mặc định 3.
- **DV9.** Đơn vượt giới hạn ở DV8 xếp hàng theo thứ tự tới, hiện trong hàng đợi của khối đầu vào, không bị bỏ.
- **DV10.** Một workflow gọi thẳng được workflow khác và truyền đơn sang; job mới vào ở khối đầu vào Teams của workflow được gọi, và tính vào DV8 của khối đó. Một workflow gọi được chính nó. Job gọi không chờ job được gọi.
- **DV11.** Mất mạng hoặc Microsoft báo quá tải: plugin chờ rồi thử lại, khối không chuyển sang lỗi. Microsoft yêu cầu chờ bao lâu thì chờ đúng bấy lâu.
- **DV12.** Khối đầu vào dùng tài khoản theo nhãn (WF1, WF2). Tài khoản cần đăng nhập lại: khối tạm dừng với lý do như WF3 và tự nghe lại sau khi đăng nhập.

### Chờ phản hồi

- **CP1.** Khối "Chờ phản hồi" nhận một đơn. Job đỗ tại khối tới khi chuỗi của đơn đó có tin mới tag tài khoản mà khối dùng.
- **CP2.** Tin không tag tài khoản đó không làm job chạy tiếp. Tin do chính tài khoản đó gửi không tính.
- **CP3.** Khi chạy tiếp, đầu ra của khối gồm mọi tin mới trong chuỗi kể từ mốc: người gửi, giờ, nội dung, tệp kèm. Mốc là thời điểm job tới khối, hoặc mốc truyền vào từ khối trước.
- **CP4.** Plugin đọc chuỗi của riêng các đơn đang đỗ, mỗi 60 giây (chỉnh được, 30 đến 600 giây). Không đọc chuỗi của đơn không có job đang đỗ.
- **CP5.** Job đỗ không tự hết hạn. Hủy job từ AHW thì plugin thôi đọc chuỗi của đơn đó.
- **CP6.** Tin tag tới lúc workflow không chạy được nhận khi workflow chạy lại.
- **CP7.** Đơn chưa có chuỗi: khối lỗi ngay, không đỗ.
- **CP8.** Vòng sửa rồi gửi check lại: sau khi xử lý phản hồi, workflow gọi lại chính nó với cùng đơn (DV10). AHW không cho nối vòng trong một workflow.

### Giao diện

- **GD1.** Tab "Đơn": chọn nguồn; bảng đơn; lọc theo các vai cột; tìm theo mã đơn. Kết quả quá 500 đơn thì hiện 500 đơn đầu và báo cần lọc thêm. Bấm một dòng để mở chi tiết.
- **GD2.** Chi tiết đơn: sửa các cột có vai (trạng thái, hạn, người làm, người check, độ khó).
- **GD3.** Chi tiết đơn: xem chuỗi đơn (văn bản, ảnh, tệp kèm), soạn và gửi tin, tag người, đính tệp. Có nút "Làm mới"; chuỗi không tự cập nhật.
- **GD4.** Chi tiết đơn: danh sách tệp; tải về thư mục tải về khai trong cài đặt (mặc định thư mục Downloads của Windows); đính tệp mới.
- **GD5.** Tab Đơn và chi tiết đơn có ô chọn tài khoản. Thao tác bấm tay dùng đúng tài khoản đang chọn.
- **GD6.** Chọn người làm, người check và người được tag từ danh sách thành viên kênh của nguồn. Tài khoản thiếu quyền đọc thành viên kênh: báo lỗi rõ, các phần khác của tab vẫn dùng được.
- **GD7.** Tab "Kho hoàn thành": liệt kê và tìm theo mã các thư mục đơn trong kho hoàn thành; mở thư mục trong Explorer. Chỉ đọc. **Bỏ 25/12/2026 (G21 của ahworkflow): đơn hoàn thành xem ở tab "Kho dữ liệu" của plugin `ohta-kho`.**
- **GD8.** Tab "Thiết lập": thêm, sửa, xóa nguồn (chọn nhóm, kênh, danh sách), đặt tên và gán vai cột cho từng nguồn.
- **GD9.** Các kiểu tab mới của AHW (KH1) hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375px.

### Khung AHW (thay đổi trong repo ahworkflow)

- **KH1.** Khung tab thêm: ô nhập trên nút (văn bản, nhiều dòng, chọn, ngày, tệp); bấm dòng của bảng; kiểu hiển thị chuỗi tin nhắn; xếp nhiều phần trong một màn hình. Là khái niệm chung, không chứa từ riêng của OHTA hay Teams.
- **KH2.** Lệnh của tab và nút tab nhận được cài đặt của plugin như khối và công cụ; bí mật bị che trong đầu ra.
- **KH4.** Plugin khai báo được khối có tiến trình nghe. AHW giữ tiến trình đó chạy suốt lúc workflow chạy; mỗi mục tiến trình báo về thành một job. Tiến trình lỗi thì chỉ khối đó tạm dừng. Thay quyết định cũ "không làm hook chạy ngầm" của G5.
- **KH5.** Khối có tiến trình nghe có giới hạn số job đang chạy; plugin có trần chung giữa các workflow. Job vượt giới hạn xếp hàng. Job đỗ không tính.
- **KH6.** Khối dựng sẵn để một workflow gọi workflow khác, truyền dữ liệu có cấu trúc và nhiều tệp.
- **KH7.** Cài đè một plugin đã có, giữ cài đặt.
- **KH8.** Job đỗ được tại một khối của plugin tới khi tiến trình nghe của plugin báo một khóa khớp; khi đó job chạy tiếp với dữ liệu tiến trình gửi kèm. Dùng cho CP1 và cho việc tự chạy tiếp ở WF3.
- **KH9.** Lệnh của nút tab khai được thời hạn riêng dài hơn 30 giây (tải và đính tệp lớn).

(KH3 đã bỏ ở bước Plan.)

## Ngoài phạm vi

- Phòng AI, Thử nhanh, Mẫu vẽ DXF, CAD.
- Giữ ấm hội thoại AI trong 8 giờ: spec riêng ở ahworkflow.
- Nghe đơn và tin mới khi AHW tắt. Tự chạy workflow khi mở AHW.
- Tín hiệu đẩy và máy chủ trung gian.
- Nút chạy workflow cho một đơn chọn tay.
- Chuyển cấu hình từ OhtaTeams sang; nguồn và vai cột khai lại bằng tay.
- Ghim đơn, tính giá, màu dòng theo trạng thái.
- Nhiều tenant. Chat 1-1 và chat nhóm ngoài kênh.

## Rủi ro

- **AI bị lừa mượn tên.** Tin nhắn Teams có thể chứa chữ dụ AI gửi bằng tài khoản người thật. Chặn duy nhất là hộp hỏi của trợ lý. Khối `ai` bật `allow_irreversible` thì không còn chặn nào.
- **AI tự nhận đơn.** Bộ lọc sai có thể chạy nhiều đơn; DV7 và DV8 là chặn.
- **Đọc chuỗi Teams định kỳ.** Microsoft ghi app chỉ nên hỏi thay đổi tin Teams một lần mỗi ngày nếu không dùng đăng ký đẩy. CP4 đọc mỗi 60 giây, có thể bị giới hạn tần suất. Đã chấp nhận (quyết định 38).
- **Một đợt duy nhất.** Workflow chưa dùng được Teams cho tới khi xong cả các thay đổi khung AHW.
- **Khung AHW phải sửa nhiều.** Tám mục KH; KH4 và KH8 là khái niệm mới.
- **Repo công khai.** Phải soát mã chép sang trước commit đầu có mã.
- **Quyền mới.** `ChannelMember.Read.All` cần quản trị viên cấp phép.
