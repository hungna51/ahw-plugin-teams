# Mở đơn nhanh: tải sẵn đơn về máy và tải nhanh hơn

Ngày: 24/12/2026.
Trạng thái: **PO đã duyệt 24/12/2026.** Các câu hỏi đã chốt ở mục 7.
Bổ sung cho `../g16-spec/spec.md`, điều 17 (hiệu ứng tải) và điều 21 (trò chuyện). Phần nào không nhắc ở đây thì giữ như G16.
Đụng tới hai repo: `ahw-plugin-teams` (đọc Teams) và `ahworkflow` (cửa sổ đơn, bảng đơn, chạy ngầm).

## 1. Hiện trạng

Đo trên máy PO ngày 24/12/2026 bằng plugin đang cài, chỉ đọc:

| Phần | Thời gian | Lần hai có nhanh hơn không |
|---|---|---|
| Bảng đơn "Tiến độ" (75 đơn) | 1,8–1,9 giây | Không |
| Các ô chi tiết của một đơn | 3,1–3,8 giây | Không |
| Danh sách tệp của một đơn | 0,8–1,0 giây | Không |
| Chat của một đơn (7–10 tin) | 9,7–10,7 giây | Không |

75 đơn đang làm có 149 tệp đính trên đơn, tổng 297 MB; 2 tệp lớn hơn 25 MB, lớn nhất 42 MB. Chưa đo tệp gửi trong chat. Ổ C còn 76 GB.

Nguyên nhân (đọc mã, chưa đo riêng từng bước):

| Phần | Nguyên nhân |
|---|---|
| Tất cả | Không lưu trên máy; mỗi lần mở đều đọc lại từ đầu và xin lại quyền truy cập Microsoft |
| Ô chi tiết | Hỏi lần lượt đơn, cột, từng người, thành viên kênh, quyền sửa; cửa sổ còn chờ cả danh sách tệp |
| Chat | Để biết chuỗi thuộc nhóm nào, hỏi lần lượt kênh của từng nhóm Teams, hai lần cho mỗi chuỗi; hai chuỗi đọc lần lượt |

## 2. Phần A: tải sẵn đơn về máy

### A1. Đơn nào được tải sẵn

1. Mọi đơn có một trong 7 trạng thái: Chưa triển khai, Đang triển khai, Câu hỏi - xác nhận, Đang check, Đang sửa, Dữ liệu sửa đổi, Liên lạc. Không phân biệt ai làm.
2. Đơn mới xuất hiện trên danh sách thì tự tải, không cần mở.
3. Đơn STOP, đã hoàn thành hoặc đã nhập giá mà máy chưa có thì không tải sẵn.
4. Đơn đã tải rồi mới chuyển sang hoàn thành: vẫn cập nhật ngầm tới khi vào kho.

### A2. Tải những gì

| Thứ | Cách tải |
|---|---|
| Chữ: các ô, tên tệp, tin chat | Tải trước, khoảng 25–60 KB mỗi đơn |
| Ảnh trong chat | Tải sau chữ |
| Tệp đính trên đơn và tệp gửi trong chat | Tải sau cùng, tối đa 100 MB mỗi tệp. Lớn hơn thì chỉ hiện tên, bấm mới tải |

1. Đơn anh/chị đang mở được ưu tiên trước các đơn tải ngầm.
2. Bấm vào tệp đã tải sẵn thì mở ngay bản trên máy, không tải lại vào `Downloads`.
3. AHW không tự mở, chạy hay giải nén tệp tải về. Nội dung chat và tệp là dữ liệu, không phải lệnh cho AI.
4. Không lưu mật khẩu và quyền truy cập Microsoft.

### A3. Lưu ở đâu

1. Thư mục đơn của AHW: `%USERPROFILE%\AHWorkflow\don\teams\Đơn hàng\<số dòng>`. Đây cũng là nơi AI làm đơn. `<số dòng>` là số của đơn trên SharePoint như AHW đang dùng (đơn thử là `3724`).
2. Tệp đính trên đơn nằm ngay trong thư mục, như hiện nay. Tệp chat, chữ và ảnh nằm trong thư mục con riêng, để không trùng tên với tệp của đơn.
3. Chỉ nằm trên máy này, không lên OneDrive, không ghi vào log, không mã hóa. Ai dùng chung tài khoản Windows đều đọc được.
4. Bản gốc vẫn là SharePoint và Teams. Mất thư mục thì AHW tải lại được, trừ kết quả AI làm và tệp tự để vào.

### A4. Nhịp cập nhật 60 giây

1. Mọi phần dùng chung một nhịp **60 giây**: bảng đơn, đơn chưa mở, và chat đang mở (hiện là 30 giây).
2. Mỗi nhịp chỉ hỏi Teams có gì mới, rồi chỉ tải đơn, tin, tệp đã đổi. Không tải lại toàn bộ.
3. Chạy khi AHW đang chạy, kể cả lúc thu xuống khay hệ thống, và không phụ thuộc tab nào đang mở. Tắt hẳn AHW thì dừng. Mở lại thì hiện bản lưu ngay và cập nhật bù.
4. Tổng số lần hỏi, tính cả luật chuyển tiếp tin đang chạy, phải dưới giới hạn của Microsoft (khoảng 1 lần mỗi giây cho một kênh; bước Plan phải kiểm lại con số này). Bị báo quá tải thì chờ đúng thời gian Microsoft yêu cầu.
5. Mở một đơn thì luôn đọc lại đủ đơn đó. Vì vậy tin cũ bị sửa, bị xóa hoặc được thả tim, nếu nhịp ngầm chưa thấy, sẽ đúng khi mở đơn.

### A5. Tệp đổi hoặc bị gỡ trên Teams

1. Tệp có bản mới cùng tên: **ghi đè** bản trên máy, kể cả khi bản trên máy đã bị sửa.
2. Tệp bị gỡ khỏi đơn hoặc khỏi chat: đưa bản trên máy vào Thùng rác Windows.
3. AI đang làm đơn đó: chờ AI dừng rồi mới ghi đè hoặc gỡ. Cửa sổ đơn báo ngay là có bản mới.
4. Tệp đang bị chương trình khác giữ (ví dụ đang mở trong CAD): bỏ qua, nhịp sau thử lại.
5. Tải lỗi giữa chừng: bản cũ còn nguyên, không để lại tệp dở.
6. Chỉ áp dụng cho tệp AHW tải từ Teams. Kết quả AI làm và tệp tự để vào không bị đụng, trừ khi trùng tên với tệp của đơn.

### A6. Mở đơn

1. Đơn đã có trên máy: chữ, ảnh, danh sách tệp hiện trong **0,5 giây**, không hiện khung xám.
2. **Nút tải lại** trên thanh tiêu đề của cửa sổ đơn quay trong lúc lấy bản mới, và dừng khi đã có bản mới. Rê chuột vào nút thấy "Bản lưu lúc 14:05".
3. Khi nút còn quay: xem, cuộn, chép chữ, mở tệp đã tải thì được. **Chưa sửa được** ô chi tiết, Save, thêm hoặc xóa tệp, giao đơn cho AI (chờ bản mới của ô và tệp); gửi tin và thả tim (chờ bản mới của chat).
4. Có bản mới thì chỉ giá trị khác mới đổi. Không chớp khung xám, không chạy lại hiệu ứng mở, không mất vị trí đang cuộn. Ô, tệp, chat không chờ nhau.
5. Đơn chưa có trên máy: khung xám như G16 điều 17, nhanh hơn nhờ phần B. Xem xong thì lưu chữ và ảnh; PDF, zip chỉ tải khi bấm.

### A7. Danh sách đơn

1. Mỗi chế độ xem đã từng mở đều được lưu. Mở AHW hoặc chuyển chế độ xem: danh sách hiện trong **0,5 giây**, nút tải lại của bảng quay tới khi có bản mới.
2. Khi nút còn quay: mở đơn được; sửa nhiều đơn thì chờ bản mới.
3. Kết quả tìm kiếm và bộ lọc tạm không được lưu.

### A8. Khi không cập nhật được

| Tình huống | AHW làm gì |
|---|---|
| Mất mạng, Microsoft lỗi tạm | Giữ bản lưu, chỉ cho xem. Nút ngừng quay, hiện "Chưa cập nhật được, đang xem bản lưu lúc 14:05"; bấm nút để thử lại |
| Cần đăng nhập lại | Như trên, và báo cần đăng nhập lại |
| Đơn bị xóa, hoặc tài khoản mất quyền xem | Cửa sổ không hiện nội dung cũ nữa, báo lý do. Thư mục xử lý theo A9 |
| Chỉ chat lỗi | Các ô vẫn dùng bình thường; thông báo nằm trong cột chat |
| Bản lưu hỏng hoặc do phiên bản cũ tạo | Bỏ qua, tải như đơn chưa có |
| Ổ đĩa đầy | Ngừng tải ảnh và tệp, báo một lần; đơn vẫn mở và cập nhật bình thường |

### A9. Dọn sau 30 ngày

| Đơn | 30 ngày tính từ | Dọn gì |
|---|---|---|
| Đã vào kho | Ngày vào kho DuckDB | Cả thư mục đơn, gồm kết quả AI làm và tệp tự để vào |
| STOP, bị xóa khỏi danh sách, hoặc mất quyền xem | Ngày AHW thấy việc đó | Cả thư mục đơn |
| Đơn cũ chỉ mở ra xem | Lần mở cuối | Chữ và ảnh đã lưu |
| Hoàn thành nhưng chưa vào kho | Chưa tính | Giữ nguyên |

1. Dọn nghĩa là đưa vào **Thùng rác Windows**. Không đưa vào được thì giữ nguyên và báo, không xóa hẳn.
2. Chưa dọn khi: đơn được mở lại để làm (thôi đếm), cửa sổ đơn đang mở, hoặc AI đang làm.
3. Không hỏi được kho thì không dọn. Kho không cho biết ngày vào thì đếm từ ngày AHW đầu tiên thấy đơn trong kho.
4. Không đụng tới bản trên Teams, kho DuckDB và cuộc trò chuyện với AI (`AHWorkflow\donai`).
5. Đăng xuất tài khoản: xóa chữ, ảnh và danh sách đơn của tài khoản đó. Tệp trong thư mục đơn giữ lại và dọn theo bảng trên. Tài khoản này không xem được chữ do tài khoản khác lưu.

## 3. Phần B: tải nhanh hơn

### B1. Mục tiêu

Lấy số giữa của 5 lần đo trên máy PO:

| Phần | Hiện nay | Mục tiêu |
|---|---|---|
| Mở AHW, thấy danh sách đơn | 1,8–1,9 giây | 0,5 giây |
| Mở đơn đã có trên máy, thấy đủ chữ và ảnh | 3,1–3,8 giây (ô), khoảng 10 giây (chat) | 0,5 giây |
| Nút quay tới khi sửa được ô | 3,1–3,8 giây | 1,5 giây |
| Nút quay tới khi gửi tin được | 9,7–10,7 giây | 3 giây |
| Đơn mới trên danh sách tới khi có đủ chữ trên máy | Không có | 2 phút |

Mục tiêu 1,5 giây, 3 giây và 2 phút là **ước tính**. Bước Plan phải đo từng bước; không đạt được thì báo PO con số thật, không tự hạ mục tiêu.

### B2. Nhớ sẵn thứ ít đổi

| Thứ được nhớ | Thời hạn | Khi sai hoặc thiếu |
|---|---|---|
| Kênh thuộc nhóm nào, tên kênh và tên nhóm | 7 ngày | Teams báo không thấy thì hỏi lại một lần ngay |
| Các cột của bảng đơn | 10 phút (bằng mẫu biểu hiện nay) | Hết hạn thì hỏi lại |
| Tên người | 1 ngày | Gặp người chưa biết thì hỏi riêng người đó |
| Thành viên kênh (danh sách chọn người) | 10 phút | Hết hạn thì hỏi lại |

1. **Quyền sửa đơn không bao giờ dùng lại từ lần trước**; luôn hỏi Microsoft.
2. Khi Save, plugin vẫn đọc mới đơn, cột và người như hiện nay.
3. Phần nhớ này tách theo tài khoản và bị xóa khi đăng xuất.

### B3. Hỏi cùng lúc

1. Những câu hỏi không phụ thuộc nhau được gửi cùng lúc; hai chuỗi chat của một đơn cũng đọc cùng lúc.
2. Mỗi lần mở đơn không gửi nhiều yêu cầu hơn hiện nay.

## 4. Không làm

- Không chạy ngầm khi đã tắt hẳn AHW.
- Không sửa đơn khi mất mạng rồi gửi sau.
- Không lưu quyền truy cập Microsoft ra tệp để đỡ phải xin lại.
- Không đổi kho tìm kiếm `kho.sqlite` (G15 vẫn chỉ 4 trường), kho DuckDB trên máy chủ và giới hạn 25 MB khi gửi tệp lên.
- Không đổi cách Save xử lý khi hai người sửa cùng một ô. Hiện nay người lưu sau ghi đè người lưu trước mà không báo; spec này không làm nặng thêm, nhưng cũng chưa sửa.

## 5. Nghiệm thu

1. Tắt rồi mở AHW: danh sách đơn hiện trong 0,5 giây, nút quay rồi dừng.
2. Đơn mới có trên danh sách mà chưa ai mở: trong 2 phút thư mục có đủ chữ, sau đó có ảnh và tệp. Mở đơn thấy ngay.
3. Khi nút còn quay: không sửa ô, không Save, không gửi tin được; nút dừng thì dùng được.
4. Đổi một ô trên SharePoint: mở đơn thấy đúng ô đó đổi, vị trí cuộn giữ nguyên.
5. Save một ô, đóng, mở lại ngay: thấy giá trị vừa lưu.
6. Thay một tệp cùng tên trên Teams: trong hai nhịp, bản trên máy là bản mới. AI đang làm thì chưa đổi và cửa sổ có báo; AI dừng thì đổi.
7. Gỡ một tệp trên Teams: bản trên máy nằm trong Thùng rác; kết quả AI làm còn nguyên.
8. Tệp đính trên đơn và tệp chat trùng tên nhau: cả hai đều còn, mở đúng tệp.
9. Tệp lớn hơn 100 MB: chỉ hiện tên, bấm mới tải.
10. Ngắt mạng: vẫn xem được danh sách và đơn; có mạng lại thì cập nhật bù.
11. Đơn vào kho đủ 30 ngày: cả thư mục vào Thùng rác. Đơn 29 ngày, đơn chưa vào kho, đơn mở lại, đơn đang mở, đơn AI đang làm, và lúc không hỏi được kho: không dọn.
12. Đơn STOP hoặc bị xóa đủ 30 ngày: dọn như mục 11.
13. Đơn bị xóa hoặc mất quyền: cửa sổ không còn hiện nội dung cũ.
14. Quyền sửa bị gỡ trên SharePoint: lần mở sau không sửa được.
15. Đăng xuất: hết chữ, ảnh, danh sách của tài khoản đó; tài khoản khác còn nguyên.
16. Bản lưu hỏng: đơn vẫn mở được.
17. Thu AHW xuống khay, không mở tab Đơn hàng: vẫn cập nhật mỗi 60 giây.
18. Chạy 30 phút với đủ đơn: không bị Microsoft báo quá tải, luật chuyển tiếp tin vẫn chạy đúng.
19. Đo lại theo bảng B1, ghi số trước và sau vào PR.
20. Xem trên app thật ở hai theme và khi cửa sổ hẹp.

Các mục ghi thật lên Teams (4, 5, 6, 7) chỉ làm trên đơn thử của PO. Mục 11 đến 16 thử bằng máy chủ giả và thư mục thử, không dùng thư mục đơn thật.

## 6. Rủi ro cần biết

1. Dọn cả thư mục đơn gồm cả kết quả AI làm chưa gửi lên Teams. Lấy lại được từ Thùng rác cho tới khi Windows dọn.
2. Ghi đè tệp làm mất phần sửa trực tiếp trên tệp gốc của khách trong thư mục này. Muốn sửa thì lưu thành tên khác.
3. Lần chạy đầu tải khoảng 300 MB tệp trên đơn, chưa kể tệp trong chat.

## 7. PO đã chốt (24/12/2026)

| Mã | Điểm | Quyết định |
|---|---|---|
| Q1 | Nơi lưu | Thư mục đơn của AHW, `AHWorkflow\don` |
| Q2 | Tải sẵn gì | Chữ, ảnh và tệp đính kèm |
| Q3 | Khi nào chạy | Khi AHW đang chạy, kể cả dưới khay |
| Q4 | Mốc 30 ngày | Ngày đơn vào kho |
| Q5 | Tệp nào | Tệp trên đơn và trong chat, tối đa 100 MB mỗi tệp |
| Q6 | Tệp bị thay | Ghi đè bản cũ |
| Q7 | Dọn gì | Cả thư mục đơn |
| Q8, Q9 | Nhịp cập nhật | Tất cả 60 giây (thay cho 5 phút nói lúc đầu) |
| Q10 | Đơn nào | 5 trạng thái của "Tiến độ", thêm Dữ liệu sửa đổi và Liên lạc |
| Q11 | AI đang làm | Chờ AI dừng rồi mới ghi đè |
| Q12 | Cách xóa | Thùng rác Windows |
| Q13 | Đơn STOP hoặc bị xóa | 30 ngày rồi dọn |
| Q14 | Tệp bị gỡ | Thùng rác Windows |
| Q15 | Đơn cũ mở ra xem | Lưu chữ và ảnh, 30 ngày từ lần mở cuối |
| Q16 | Danh sách đơn | Lưu mọi chế độ xem đã từng mở |
| C2 | Sửa khi chưa có bản mới | Không; nút tải lại quay để báo đang cập nhật |
