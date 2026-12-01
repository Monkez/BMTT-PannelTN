# Định dạng dữ liệu bài thí nghiệm (v2)

Thay cho file Excel (.xlsm) của bản cũ. Mọi file là JSON UTF‑8, sửa được bằng trình soạn trong phần mềm (khuyến nghị) hoặc trình soạn văn bản.

```
data/
  panels.json                               danh sách panel, cột khóa, cổng COM, chân trang
  lessons/<mã panel>/<NN-ten-bai>/lesson.json
  lessons/<mã panel>/<NN-ten-bai>/media/*.png|jpg
  users/accounts.json                        tài khoản giáo viên (mật khẩu đã băm)
  users/history.json                         lịch sử kiểm tra
  users/progress/<panel>/<học viên>.json     trang xa nhất đã học của từng bài
  backups/, recycle_bin/                     bản lưu cũ, bài đã xoá
```
Thứ tự bài = thứ tự tên thư mục (`01-…`, `02-…`).

## lesson.json
```json
{
  "format": "bmtt-lesson", "version": 2,
  "title": "Bài 1. Điều khiển lỗi bằng mã Hamming",
  "pages": [ { "section": "1.1. Giới thiệu", "blocks": [ … ], "on_enter": [ {"id": "K1", "on": true} ], "notes": "" } ],
  "test": { "pick": 0, "questions": [ { "blocks": [ … ] } ] }
}
```
- `section` (tuỳ chọn): trang bắt đầu một mục, hiện dưới tên bài ở cột trái.
- `on_enter`: khóa tự bật/tắt khi mở trang. `notes`: ghi chú riêng của giáo viên.
- `test.pick`: số câu rút ngẫu nhiên khi kiểm tra (0 = `max_test_questions` của panel).

## Khối (`blocks`)
| `type` | Trường | Ghi chú |
|---|---|---|
| `text` | `text`, `align` (left/center/right/justify), `size` (pt, mặc định 13) | chữ có định dạng |
| `heading` | `text`, `level` 1–3, `align` | |
| `image` | `src` (`media/…`), `width` (% , 0 = tự động), `align`, `caption` | tự động: kích thước gốc, ảnh nhỏ hơn 540×300 được phóng như bản cũ |
| `table` | `rows` (mảng hàng chữ), `header`, `align` | ô bảng dùng định dạng chữ |
| `callout` | `kind` (info/tip/warning/important), `title`, `text` | hộp ghi chú màu |
| `choice` | `options`: [{`text`, `correct`, `feedback`, `pin`}], `shuffle` | `feedback` hiện khi chọn sai; `pin` giữ đáp án ở cuối |
| `fill` | `text` có `{{1}}`, `{{2}}`…; `blanks`: [{`answer`, `kind` text/number, `tolerance`}] | số: đúng nếu trong ±tolerance |
| `controls` | `ids` (mã khóa), `caption` | công tắc khóa ngay trong trang |
| `divider` | | đường kẻ |

Trang có câu hỏi: học viên phải trả lời đúng mới sang trang sau.

## Định dạng chữ
`<b>đậm</b>`, `<i>nghiêng</i>`, `<u>gạch chân</u>`, `<s>gạch ngang</s>`, `<sup>trên</sup>` (hoặc `<h>…</>`), `<sub>dưới</sub>` (hoặc `<l>…</>`), `<mark>tô nền</mark>`, `<big>`, `<small>`, `<code>`, `<color=red|blue|green|orange|purple|magenta|gray|#RRGGBB>…</color>`, `<m>\frac{a}{b}</m>` (công thức, vẽ 2D ngay trong dòng; một dòng chỉ chứa `<m>…</m>` được hiển thị lớn và căn giữa), `<br>`. Khối `math` của bản 3.0 đầu tiên được tự chuyển thành đoạn văn như vậy khi mở.
Thẻ đóng `</>` đóng thẻ mở gần nhất; thẻ chưa đóng tự hết ở cuối dòng. `<` không thuộc thẻ nào được giữ nguyên (`a < b`).

## Công thức (tập con TeX)
`^ _ {}`, `\frac`, `\sqrt[n]{}`, `\binom`, `\left( … \right)` (`[ ] \{ \} | \| \langle \rangle .`), `\begin{bmatrix|pmatrix|vmatrix|Bmatrix|matrix|cases}`, `\overline \bar \hat \tilde \vec \dot \ddot \underline`, `\text{} \mathrm{} \mathbf{}`, chữ Hy Lạp, `\cdot \times \pm \oplus \le \ge \ne \approx \equiv \to \Rightarrow \in \infty \partial …`, `\sum \prod \int \oint` có cận, hàm `\sin \cos \log \ln \exp \lim …`, khoảng trắng `\, \; \quad \qquad`.

## panels.json
```json
{ "format": "bmtt-panels", "version": 2,
  "organization": { "footer": "BỘ MÔN THÔNG TIN - KHOA VÔ TUYẾN ĐIỆN TỬ", "app_title": "Phần mềm Pannel thí nghiệm - BMTT" },
  "serial": { "baudrate": 2400, "name_prefixes": ["Prolific", "USB"], "port": "" },
  "panels": [ { "id": "DKL", "name": "Điều khiển lỗi", "max_test_questions": 10, "controls": [ … ] } ] }
```
`controls` (hiển thị từ trên xuống dưới cột trái): `header {text}`, `sub_header {text}`, `switches {items}`, `buttons {rows}`, `radio {title, items:[{id,label,send}]}`, `grid {corner, col_titles, row_titles, cells}`. Mỗi khóa: `{id, label, on, off}` – chuỗi gửi xuống cổng COM khi bật/tắt.

Dán từ MathType/Word: phần mềm đọc định dạng `MathML` trên clipboard (ưu tiên chú thích LaTeX nếu có) và đổi sang TeX ở trên.

## Chuyển từ Excel cũ
Quy tắc đọc giống bản Python: sheet "Thực hành"/"Kiểm tra", mỗi dòng sau tiêu đề là một trang; cột A câu hỏi, B–E đáp án (B đúng, `#` ở đầu = giữ cuối, "đáp án\ngợi ý"), ảnh neo ở cột F; `#đáp án&bit|str|num*sai_số#` là ô điền; dòng bắt đầu `><` căn giữa; `<tên bài>.txt` dạng `tiêu đề-trang` là mục lục. Ảnh neo ngoài cột F bị bỏ qua (bản cũ cũng không hiển thị). Chữ được chuẩn hoá Unicode NFC.
