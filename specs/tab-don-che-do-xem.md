# Spec: Tab Đơn xem theo chế độ xem của danh sách

Trạng thái: **bước 9 Converge: mã ở PR 38, chưa thử trên tenant thật (T0, M-CX-02, M-CX-03 xong; M-CX-01 sửa chưa kiểm lại; M-CX-04 chưa làm)**. Spec, plan, checklist, test đã duyệt 2026-12-17. PO đã chốt CX10, CX12, CX13 ngày 2026-12-17. Issue: `hungna51/ahw-plugin-teams#35`. Bổ sung cho GD1 của [plugin-teams.md](plugin-teams.md).

## Mục tiêu

Người dùng xem đơn ở tab Đơn y như trên Teams: chọn một chế độ xem của danh sách nguồn thì bảng hiện đúng cột, sắp xếp, lọc và nhóm của chế độ xem đó. Người dùng còn tự tạo, sửa, xóa chế độ xem ngay trong ứng dụng.

## Thuật ngữ

| Từ | Nghĩa |
|---|---|
| Chế độ xem | Một cách xem danh sách trên SharePoint/Teams: cột hiện và thứ tự, sắp xếp, bộ lọc, nhóm theo cột, tên. |
| Chế độ xem mặc định | Chế độ xem SharePoint đánh dấu mặc định của danh sách. |
| Chế độ xem của ứng dụng | Chế độ xem do người dùng tạo trong plugin (CX9 trở đi). Chỉ lưu trên máy (CX13). |

## Yêu cầu

### Chọn và hiển thị

- **CX1.** Tab Đơn có ô chọn **chế độ xem** cạnh ô chọn nguồn. Danh sách chế độ xem đọc từ SharePoint theo danh sách của nguồn, không khai tay. Đổi nguồn thì nạp lại danh sách chế độ xem.
- **CX2.** Mặc định chọn chế độ xem mặc định của danh sách. Danh sách không đọc được chế độ xem (thiếu quyền, lỗi mạng): báo lỗi rõ, tab quay về bảng hiện tại (GD1), các phần khác vẫn dùng được.
- **CX3.** Bảng hiện đúng cột và đúng thứ tự cột của chế độ xem.
- **CX4.** Bảng hiện đúng sắp xếp của chế độ xem.
- **CX5.** Bảng chỉ hiện các đơn khớp bộ lọc của chế độ xem. Bộ lọc dùng được "của tôi" thì hiểu là tài khoản đang chọn ở tab (GD5).
- **CX6.** Chế độ xem có nhóm theo cột: mỗi nhóm có dòng tiêu đề gồm giá trị nhóm và số đơn của nhóm; đơn không có giá trị nhóm vào nhóm "(Trống)". Số đếm khớp số đơn trong nhóm. Nhóm theo hai cột thì lồng hai cấp.
- **CX7.** Ô người (người làm, người check…) hiện tên; ô lựa chọn (trạng thái, loại đơn…) hiện chữ; ô ngày hiện ngày. Cột loại khác hiện giá trị chữ SharePoint trả về.
- **CX8.** Bấm một dòng đơn vẫn mở chi tiết đơn như hiện nay (GD2 đến GD4). Bấm dòng tiêu đề nhóm không làm gì. Giới hạn 500 đơn của GD1 giữ nguyên, tính trên số đơn, không tính dòng tiêu đề.

- **CX18.** Đã chọn chế độ xem thì tab ẩn các ô lọc theo vai cột của GD1; còn ô "Tìm mã đơn". Bộ lọc vai cột chỉ hiện ở bảng GD1 khi chế độ xem lỗi (CX2). PO sẽ bổ sung bộ lọc thêm sau (chốt 2026-12-17).
- **CX19.** Chỉ liệt kê chế độ xem dạng bảng và không ẩn. Chế độ xem lịch, Kanban, thư viện ảnh và chế độ xem ẩn không hiện trong ô chọn.
- **CX20.** Thứ tự nhóm theo thứ tự xuất hiện của đơn đã sắp xếp theo chế độ xem; nhóm "(Trống)" theo cùng quy tắc. Quá 500 đơn: bảng cắt ở 500, số đếm nhóm chỉ đếm các đơn đã đọc nên có thể thấp hơn Teams; tab báo rõ điều này.
- **CX21.** Chế độ xem đã chọn bị xóa trên SharePoint giữa hai lần mở: báo, quay về chế độ xem mặc định.

### Tạo, sửa, xóa chế độ xem trong ứng dụng

- **CX9.** Nút "Tạo chế độ xem" mở biểu mẫu: tên; cột hiện và thứ tự cột (chọn từ cột của danh sách); sắp xếp (cột, tăng/giảm); bộ lọc; nhóm theo cột. Tên bắt buộc, không trùng tên chế độ xem khác của cùng nguồn.
- **CX10.** Bộ lọc gồm nhiều điều kiện nối bằng "và". Mỗi điều kiện: cột, phép, giá trị. Phép: bằng, khác, chứa, trống, khác trống, trong khoảng ngày (từ–đến), của tôi (cột người bằng tài khoản đang chọn ở tab). Chỉ những phép này.
- **CX11.** Sau khi lưu, chế độ xem mới hiện trong ô chọn (CX1) và dùng được ngay, hiển thị theo CX3 đến CX8.
- **CX12.** Sửa và xóa được chế độ xem đã tạo trong ứng dụng. Xóa hỏi xác nhận. Chế độ xem có sẵn của SharePoint chỉ đọc: không sửa, không xóa; muốn chỉnh thì nhân bản thành chế độ xem của ứng dụng. Nhân bản chép cột, sắp xếp, nhóm; bộ lọc không chép được và tab báo rõ (CX17).
- **CX13.** Chế độ xem tạo trong ứng dụng chỉ lưu trên máy, riêng từng người, không ghi lên SharePoint và không cần quyền ghi danh sách. Chế độ xem này không hiện trên Teams.
- **CX14.** Đọc chế độ xem hoặc đơn thiếu quyền: lỗi kèm nguyên văn lý do từ Microsoft (như TK12). Lưu tệp trên máy lỗi thì báo rõ, không để tệp dở dang.

### Chung

- **CX15.** Token không bao giờ ghi ra tệp, nhật ký hay đầu ra của tab (như TK5).
- **CX16.** Bố cục mới hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375px (như GD9).
- **CX17.** Chế độ xem dùng cột hoặc phép plugin chưa hỗ trợ: chế độ xem vẫn mở được; phần không hỗ trợ bị bỏ và tab báo rõ phần nào bị bỏ. Không đoán.

## Ngoài phạm vi

- Tô màu dòng/ô theo định dạng JSON của SharePoint (row/column formatting). Chỉ làm nếu khung `table` của AHW làm được mà không đổi AHW; nếu không thì ghi là chưa hỗ trợ (quyết ở bước Plan).
- Chế độ xem dạng lịch, thư viện ảnh, bảng Kanban: chỉ hỗ trợ chế độ xem dạng bảng.
- Dùng chế độ xem làm bộ lọc của khối đầu vào workflow (DV1).
- Xuất bảng ra tệp.

## Rủi ro

- **Graph không có chế độ xem.** Graph v1.0 không trả chế độ xem; phải dùng REST SharePoint. Cần kiểm scope token hiện có đủ cho đọc chế độ xem (bước Plan).
- **Chế độ xem của ứng dụng chỉ nằm trên máy:** mất máy là mất; đổi máy không mang theo. Đã chấp nhận.
- **Giới hạn khung AHW:** 12 khung mỗi màn hình, 1 MB chữ. Cách dựng nhóm (nhiều khung hay dòng tiêu đề) quyết ở bước Plan.
- **Số đếm nhóm** lệch Teams nếu lọc làm ở phía plugin thay vì phía SharePoint; bước 9 phải so khớp.
