# BMTT Panel thí nghiệm (Rust)

Phần mềm hướng dẫn thực hành trên các panel thí nghiệm (Điều khiển lỗi, Đo lường điều khiển, Thông tin số 1/2) của Bộ môn Thông tin – Khoa Vô tuyến điện tử. Học viên đọc bài theo trang, trả lời câu hỏi để sang trang, làm bài kiểm tra; phần mềm gửi lệnh bật/tắt khóa xuống panel qua cổng COM. Giáo viên soạn bài trực tiếp trong phần mềm.

Phiên bản 3 viết lại bằng Rust từ bản Python/PyQt5 (`main.py`, `data/` vẫn giữ làm tham chiếu và nguồn chuyển đổi). Giao diện học viên giữ bố cục bản cũ.

## Stack
- Rust 2021, `eframe/egui 0.31` (glow), `serialport`, `calamine` + `zip` + `quick-xml` (đọc .xlsm cũ), `rust_xlsxwriter`, `rfd`, `arboard`.
- Font hệ thống Windows: Segoe UI, Arial (danh sách bài), Cambria Math (công thức).

## Cấu trúc
- `src/app.rs` – cửa sổ chính, luồng thực hành/kiểm tra, cột khóa, tab Công cụ.
- `src/page.rs` – hiển thị trang/khối (dùng chung cho học viên và xem trước trong trình soạn).
- `src/editor.rs` – trình soạn bài theo khối (giáo viên).
- `src/dialogs.rs` – đăng nhập, hộp thoại tím, Lịch sử, cài đặt (panel/khóa, COM, tài khoản).
- `src/model.rs` – định dạng dữ liệu (xem `docs/DINH-DANG-BAI.md`). `src/markup.rs` – thẻ định dạng chữ. `src/math.rs` – tập con TeX.
- `src/legacy.rs` – nhập .xlsm cũ, cấu hình panel mặc định (từ `panel_config.py`/`theme.py`), lịch sử `his.npy`.
- `src/storage.rs` – thư mục dữ liệu, tài khoản, tiến độ, lịch sử. `src/serial.rs` – luồng cổng COM.
- `content/` – dữ liệu phát hành (panels.json, lessons/, users/history.json). Khi chạy từ mã nguồn, app dùng thẳng thư mục này.

## Lệnh
- `setup.bat` kiểm tra Rust, tải thư viện. `run.bat` chạy bản release từ mã nguồn.
- `test.bat` = `cargo test` + `cargo clippy -- -D warnings` + `--check-data` trên `content/`.
- `build.bat` → `dist\BMTT-PanelTN-v<version>\` (exe + data), có kiểm tra dữ liệu đã đóng gói. Bộ cài: `InoSetup.iss`.
- `convert_legacy.bat [data] [content_import]` chuyển lại các .xlsm cũ (không ghi đè `content/`).
- CLI: `BMTT-PanelTN.exe --import-legacy <data cũ> <thư mục mới>`, `--check-data`.
- Biến môi trường thử nghiệm: `BMTT_DATA_DIR` (thư mục dữ liệu), `BMTT_NO_SERIAL=1` (không mở cổng COM).

## Lưu ý
- Thư mục dữ liệu: `BMTT_DATA_DIR` → `<exe>\data` nếu ghi được → `%ProgramData%\BMTT-PanelTN` (tự chép từ `<exe>\data`, lần sau chỉ thêm bài mới theo `users/seeded.json`, không ghi đè bài giáo viên đã sửa/xoá).
- Tài khoản giáo viên mặc định giống bản cũ: `BMTT` / `2023` (băm SHA-256 + salt trong `users/accounts.json`, không commit).
- Lệnh khóa gửi đúng như bản cũ: bật = chữ thường, tắt = chữ hoa, 2400 baud, cổng có mô tả bắt đầu "Prolific"/"USB".
- Giao diện: luôn kiểm tra bằng ảnh chụp chạy thật (egui không báo lỗi bố cục khi biên dịch).
- Không commit: `target/`, `dist/`, `content/users/accounts.json|progress/|seeded.json`, `content/backups/`, `content/recycle_bin/`.
