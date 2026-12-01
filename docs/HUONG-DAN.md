# Hướng dẫn sử dụng – Phần mềm Panel thí nghiệm v3

## 1. Cài đặt và chạy
- Bản chạy ngay: thư mục `BMTT-PanelTN-v3.x.x` gồm `BMTT-PanelTN.exe` và thư mục `data`. Chép cả thư mục, chạy file exe.
- Bản cài đặt: chạy file `Cai-dat-Panel-thi-nghiem-v3.x.x.exe` (tạo bằng `InoSetup.iss`). Khi cài vào Program Files, dữ liệu dùng chung nằm ở `C:\ProgramData\BMTT-PanelTN` (mọi tài khoản Windows trên máy dùng chung bài giảng, tiến độ, lịch sử).
- Nối panel bằng cáp USB–COM. Nhãn tên ở góc dưới bên trái chuyển **xanh lá** khi đã kết nối, **hồng** khi chưa. Phần mềm tự dò lại cổng mỗi 3 giây nên có thể cắm cáp sau khi mở.

## 2. Học viên
1. Nhập tên học viên/nhóm, mật khẩu (tuỳ chọn – dùng để lưu tiến độ riêng), chọn panel, bấm **Đăng nhập**.
2. Chọn bài ở cột trái. Đọc nội dung, trả lời câu hỏi rồi bấm **Trang sau**. Trả lời sai: đáp án chuyển đỏ, thanh màu cam hiện gợi ý.
3. Chỉ mở được các mục đã học tới; trang đã qua được hiển thị sẵn đáp án.
4. Trang cuối của bài: nút **Làm bài kiểm tra**. Câu hỏi được rút ngẫu nhiên; bấm **Kết thúc kiểm tra** để nộp và xem điểm.
5. Phím tắt: ← / → chuyển trang. Bấm vào nút **Trang x/y** để nhảy tới trang.
6. Tab **Công cụ**: gửi bản tin CRC‑16 xuống panel, mô phỏng kênh AWGN.
7. Đổi người dùng/panel: menu **Hệ thống → Đổi người dùng / panel**.

## 3. Giáo viên
Đăng nhập bằng tài khoản giáo viên (mặc định `BMTT` / `2023`, nên đổi ngay ở **Cài đặt → Tài khoản giáo viên**). Giáo viên được xem đáp án, mở mọi trang, xem **Lịch sử** và soạn bài.

### 3.1. Soạn bài (menu **Soạn bài**)
- **Cột Trang**: danh sách trang; nút `+` chèn trang trống, trang lý thuyết, câu trắc nghiệm, câu điền đáp án. Nút `⋯` trên trang (hoặc chuột phải) để nhân bản/chuyển/xoá. Dấu `?` = trang có câu hỏi, `▣` = có ảnh.
- **Vùng giữa**: bấm vào một khối để sửa (khung xanh), ô **Xem trước** bên dưới thu gọn được. Di chuột vào khe giữa hai khối, bấm `+` (hoặc nút **Thêm khối** cuối trang) để chèn khối. `▲ ▼` đổi thứ tự; menu `⋯` của khối: nhân bản, sao chép sang trang khác, xoá. `Esc` bỏ chọn.
- **Các loại khối**: Đoạn văn · Tiêu đề · Hình ảnh · Bảng · Hộp ghi chú (Thông tin/Mẹo/Cảnh báo/Quan trọng) · Trắc nghiệm · Điền đáp án · Điều khiển khóa · Đường kẻ.
- **Định dạng chữ**: bôi đen rồi bấm B / I / U, x² / x₂ / ∑ (công thức trong dòng); menu **A** chọn màu, tô nền, xoá định dạng. Căn lề và cỡ chữ chọn trong dropdown cạnh đó.
- **Ảnh**: menu **Chọn ảnh / Thay ảnh**: chọn file hoặc dán từ clipboard (chụp màn hình rồi dán); hoặc kéo thả file ảnh vào cửa sổ. **Kích thước**: Tự động (giống bản cũ), 25–100% hoặc tuỳ chỉnh; có chú thích.
- **Công thức** (viết ngay trong đoạn văn, hộp ghi chú, câu điền đáp án):
  - **Từ MathType/Word**: copy công thức rồi **Ctrl+V** vào ô soạn (hoặc menu **∑ → Dán công thức từ MathType**). Công thức được chuyển thành `<m>…</m>` và vẽ như trong MathType. Nếu báo `chỉ có ảnh`: trong MathType chọn *Preferences → Cut and Copy Preferences → MathML or TeX*.
  - **Tự gõ**: menu **∑** → *Công thức trong dòng* (nằm trong câu) hoặc *Công thức riêng một dòng* (lớn, căn giữa); các menu **Cấu trúc / Ký hiệu / Hàm** chèn nhanh phân số, căn, ma trận, chữ Hy Lạp…
- **Trắc nghiệm**: chọn nút tròn ở đáp án đúng; menu `⋯` của từng đáp án: thêm gợi ý khi chọn sai, **luôn đứng cuối** (cho "Tất cả đều đúng"), xoá; tuỳ chọn **Xáo thứ tự**.
- **Điền đáp án**: đặt con trỏ vào chỗ trống, bấm `+ Ô trống` (hiện là (1), (2)…); mỗi ô chọn kiểu Chữ (khớp chính xác) hoặc Số (cho phép sai số ±).
- **Điều khiển khóa**: chèn công tắc của panel ngay trong trang. Ở cột phải, **Khi mở trang, tự đặt khóa** để phần mềm tự bật/tắt khóa khi học viên mở trang.
- **Mục**: tích **Bắt đầu một mục mới** để trang hiện như mục con dưới tên bài ở cột trái.
- **Câu kiểm tra**: chuyển ở thanh công cụ (cạnh **Bài thực hành**); đặt **Số câu khi kiểm tra** ở cột phải (Mặc định = theo panel).
- **Xem thử**: làm thử trang như học viên, bấm `Kiểm tra đáp án`. Các dấu `?` tròn: di chuột vào để xem giải thích.
- **Lưu**: `Ctrl+S`. Hoàn tác/Làm lại: `Ctrl+Z` / `Ctrl+Y`. Mỗi lần lưu, bản trước được giữ trong `data\backups\lessons\` (30 bản gần nhất).
- **Menu Bài học**: bài mới, nhập từ file Excel cũ (.xlsm), nhân bản, đổi thứ tự, xoá (bài xoá được chuyển vào `data\recycle_bin\`, khôi phục được). Nút `?` mở hướng dẫn nhanh; **Xong** đóng trình soạn.

### 3.2. Cài đặt
- **Panel và điều khiển khóa**: tên panel, số câu kiểm tra mặc định, cột khóa (thanh tiêu đề, công tắc K1…, hàng nút, nhóm lựa chọn, bảng 0/1 như bảng syndrome). Mỗi khóa có lệnh gửi khi bật và khi tắt.
- **Kết nối thiết bị**: chọn cổng COM (tự động hoặc cố định), tốc độ baud, gửi thử lệnh.
- **Tài khoản giáo viên**: đổi mật khẩu, thêm/xoá giáo viên.

### 3.3. Lịch sử kiểm tra
Menu **Lịch sử**: tìm theo tên/bài, xuất Excel, sao chép, xoá (có bản sao trong `data\backups`).

## 4. Sao lưu và chuyển máy
Toàn bộ bài giảng, tài khoản, tiến độ, lịch sử nằm trong thư mục dữ liệu (`data` cạnh file exe hoặc `C:\ProgramData\BMTT-PanelTN`). Chép thư mục này để sao lưu hoặc chuyển sang máy khác. Menu **Hệ thống → Mở thư mục dữ liệu** để mở nhanh.
