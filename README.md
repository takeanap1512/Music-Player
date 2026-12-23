# Music Player

Ứng dụng nhỏ gọn cho Windows, viết bằng Rust với Tauri v2, phát nhạc YouTube và SoundCloud thông qua trình phát nhúng chính thức của từng dịch vụ trong WebView2, thiết kế để chạy song song khi chơi game.

## Tính năng

- Hai tab **YouTube** và **SoundCloud** tách biệt, mỗi bên có trình phát, hàng đợi, chế độ ngẫu nhiên và lặp lại riêng. Chuyển tab sẽ tạm dừng bên vừa rời.
- Một ô nhập duy nhất: dán liên kết thì thêm vào hàng đợi, gõ tên bài thì tìm trên YouTube (tìm kiếm yêu cầu khóa API YouTube Data API v3).
- YouTube: nhận liên kết video, danh sách phát và Mix.
- SoundCloud: dán liên kết bài, playlist hoặc liên kết chia sẻ `on.soundcloud.com`. Không cần khóa API.
- Hàng đợi phát nhạc hỗ trợ sắp xếp lại thứ tự, xóa từng bài và xóa toàn bộ (nút **Xoá hết**, bấm hai lần để xác nhận).
- Luôn hiển thị trên cùng (always on top).
- Giao diện hai cột: trình phát bên trái, hàng đợi có ảnh bìa bên phải, thanh điều khiển và thanh tua ở dưới cùng.
- Màu của ứng dụng đổi theo ảnh bìa bài đang chọn, kể cả thanh tiêu đề (thanh tiêu đề cần Windows 11).
- Chế độ thu gọn (cửa sổ 520×200) chỉ còn trình phát.
- Tự động khôi phục hai hàng đợi, tab đang mở, âm lượng và cài đặt khi mở lại ứng dụng.
- Thu nhỏ xuống thanh tác vụ: nhạc vẫn phát và tự chuyển bài, giao diện ngừng vẽ, WebView2 được yêu cầu trả bớt bộ nhớ.
- Sau khi chuyển tab 30 giây, trình phát của tab bị ẩn được đóng để giải phóng bộ nhớ. Quay lại tab đó rồi bấm phát thì trình phát được dựng lại tại vị trí đã dừng.
- Cứ vài giây, nếu ứng dụng đang giữ quá 50 MB, nó trả các trang nhớ không dùng về cho Windows.
- Trình phát chỉ được mở khi bạn bấm phát. Trước đó chỗ của nó là ảnh bìa bài hát.
- Mẹo giảm tải: trong trình phát YouTube, mở nút bánh răng, chọn **Quality** rồi **144p**. YouTube ghi nhớ lựa chọn này cho những lần mở sau.

## Biên dịch và chạy

Yêu cầu:

- Rust
- WebView2 (đã có sẵn trên Windows 11)

Cấu hình đã kiểm thử: Rust GNU toolchain (`x86_64-pc-windows-gnu`, `rustc 1.100`) cùng MinGW-w64 từ MSYS2. Toolchain MSVC chưa được kiểm thử.

Chạy ở chế độ phát triển (dev):

```powershell
cd src-tauri
cargo run
```

Build bản phát hành (release), không tạo bộ cài:

```powershell
cargo install tauri-cli --version "^2"
cargo tauri build --no-bundle
```

File chạy nằm ở `src-tauri/target/release/music-player.exe` (khoảng 3,9 MB). Với toolchain GNU, giữ `WebView2Loader.dll` trong cùng thư mục. Việc tạo bộ cài chưa được thử.

## Tạo khóa YouTube Data API v3

Tính năng dán liên kết trực tiếp không cần khóa API. Chỉ tính năng tìm kiếm mới cần khóa YouTube Data API v3:

1. Truy cập Google Cloud Console và tạo một project mới.
2. Bật API **YouTube Data API v3**.
3. Vào mục **Credentials** (Thông tin xác thực) để tạo một **API key**.
4. Giới hạn (restrict) khóa này chỉ được dùng cho **YouTube Data API v3**.
5. Mở ứng dụng, bấm nút **Cài đặt** ở góc trên bên phải và dán khóa API vào.

Lưu ý:

- Hạn mức (quota) mặc định là 10.000 đơn vị/ngày; mỗi lượt tìm kiếm tiêu tốn 100 đơn vị.
- Khóa API được lưu dưới dạng văn bản thuần (plain text) tại `%APPDATA%\dev.musicplayer.app\settings.json`.

## Mức sử dụng tài nguyên

### Trả bộ nhớ định kỳ (bản hiện tại)

Đo ngày 2026-12-23, âm lượng 0, cửa sổ 900×580, màn hình tỉ lệ 125%. Bộ nhớ là *private working set* của cả cây tiến trình (số mà Task Manager hiện), ghi trung bình và khoảng dao động trong 20–90 giây. CPU tính theo phần trăm của một nhân.

| Trạng thái | Bản 2026-12-05 | Hiện tại | CPU hiện tại |
| --- | --- | --- | --- |
| Mở app, chưa phát | 55 MB | 18 MB (17–25) | 0,9% |
| YouTube 480p, đang phát | 142 MB (140–154) | 46 MB (5–70) | 29,5% |
| YouTube 144p, đang phát | 90 MB (88–100) | 44 MB (27–76) | 19,1% |
| YouTube 480p, thu nhỏ xuống thanh tác vụ | 63–98 MB | 29 MB (2–56) | 3,7% |
| SoundCloud, đang phát | chưa đo | 43 MB (21–51) | 37,0% |

Trong lúc đo, video không rớt khung hình nào và không phải dừng chờ giữa bài. Cách này giảm RAM vật lý đang chiếm, không giảm lượng bộ nhớ đã cấp phát (*commit*, vẫn khoảng 155–200 MB khi phát): các trang ít dùng được Windows chuyển đi và nạp lại khi cần. Chưa đo khi đang chạy game thật.

### Mở trình phát khi cần, và chất lượng video

Đo ngày 2026-12-05, một video YouTube, âm lượng 0, cửa sổ 900×580, màn hình tỉ lệ 125%. Bộ nhớ là *private working set* của cả cây tiến trình, CPU tính theo phần trăm của một nhân.

| Trạng thái | Bộ nhớ | CPU |
| --- | --- | --- |
| Mở app, chưa phát (bản 2026-12-04) | 104 MB | 2,6% |
| Mở app, chưa phát (bản 2026-12-05) | 58 MB | 1,2% |
| Đang phát, chất lượng tự động (480p) | 143–154 MB | 25–35% |
| Đang phát, chọn 144p trong trình phát | 124–129 MB | 14–21% |

Các tham số Chromium khác đã thử thêm không làm giảm bộ nhớ đáng kể. Phần lớn bộ nhớ khi phát nằm trong tiến trình của chính trình phát YouTube.

### Thu nhỏ và danh sách dài

Đo ngày 2026-12-04 trên máy 12 luồng, âm lượng 0, lặp lại một bài, hàng đợi YouTube 251 bài, SoundCloud 1 bài. Bộ nhớ là *private working set* của cả cây tiến trình. **CPU tính theo phần trăm của một nhân** (khác các bảng bên dưới, vốn tính theo toàn hệ thống).

| Trạng thái | Trước: bộ nhớ, CPU | Sau: bộ nhớ, CPU |
| --- | --- | --- |
| YouTube, chưa phát | 123 MB, 4,5% | 104 MB, 1,8% |
| YouTube, đang phát | 166 MB, 28,6% | 152 MB, 24,0% |
| YouTube, đang phát, chế độ thu gọn | 162 MB, 23,1% | 151 MB, 24,4% |
| YouTube, đang phát, thu nhỏ xuống thanh tác vụ | không có số đáng tin | 113 MB, 5,4% |
| SoundCloud, đang phát | 119 MB, 37,5% | 118 MB, 31,3% |
| SoundCloud, đang phát, thu nhỏ xuống thanh tác vụ | không có số đáng tin | 74 MB, 2,5% |

- Mỗi trạng thái chỉ đo một lần; chênh lệch CPU vài điểm nằm trong mức nhiễu.
- Cột "Sau" đo trên một bản dựng trong đợt tối ưu này, không phải đúng bản cuối.
- Chuyển từ tab YouTube sang tab khác: bộ nhớ giảm từ 154 MB xuống 92 MB sau khi trình phát bị ẩn được đóng (30 giây).

### Số đo cũ hơn

Các số dưới đây đo với YouTube, trước khi thêm tab SoundCloud.

Điều kiện đo: bản release, 12 nhân logic, mỗi lần chạy khoảng 45 giây, cửa sổ bật luôn trên cùng, âm lượng bằng 0. Bộ nhớ là *private working set* của ứng dụng và toàn bộ tiến trình WebView2 liên quan; mức CPU tính theo phần trăm toàn hệ thống.

| Trạng thái | Bộ nhớ | CPU | GPU | Ghi chú |
| --- | --- | --- | --- | --- |
| Đã tải video, chưa phát (bật GPU) | 164 MB | 0,15% | 0% | 1 lần đo |
| Đang phát ở 360×203 (bật GPU) | 225–229 MB | 2,9–3,7% | 1,4–1,8% | 2 lần đo |
| Đang phát ở 360×203 (tắt GPU, mặc định hiện tại) | 164–170 MB | 2,2–2,4% | 0,4–0,5% | 2 lần đo |
| Đang phát thu gọn 200×200 (tắt GPU) | 166 MB | 2,3% | 0,3% | 1 lần đo |

- Mục tiêu ban đầu là 80–150 MB hiện chưa đạt được.
- Khi toàn bộ các nhân CPU đều bị tải trong 30 giây, vị trí phát vẫn tiến đều theo thời gian thực và không bị dừng để nạp (buffering), ở cả hai chế độ bật và tắt GPU.
- Chưa đo: hành vi khi đang chạy game thực tế, hiện tượng giật/khựng âm thanh (audible stutter), và mức dùng CPU khi mở cửa sổ lớn.

### Cấu hình tiết kiệm bộ nhớ

Đo ngày 2026-12-03 trên bản release, 12 luồng, phát video đầu của một Mix 51 bài, âm lượng 0, cửa sổ 900×580. Mỗi cấu hình đo một lần, lấy trung vị 4 mẫu *private working set* của cả cây tiến trình.

| Cấu hình | Bộ nhớ khi phát | Chưa phát | CPU |
| --- | --- | --- | --- |
| Trước (chỉ `--disable-gpu`) | 181 MB | 127 MB | 2,7% |
| Hiện tại | 142 MB | 104 MB | 3,2% |

Phần tiết kiệm đến từ các tham số trong `additionalBrowserArgs`: JavaScript chạy ở chế độ nhẹ (`--lite-mode`), chế độ thiết bị yếu, và gộp các tiến trình GPU, mạng, âm thanh vào tiến trình trình duyệt (đổi lại các phần này không còn được tách riêng). Site isolation vẫn được giữ.

## Bật lại GPU rendering

Trạng thái "tắt GPU" mặc định hiện tại do tham số `--disable-gpu` trong trường `additionalBrowserArgs` tại tệp [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json). Nếu bạn dùng cửa sổ kích thước lớn và thấy mức tiêu thụ CPU cao, có thể xóa `--disable-gpu` khỏi `additionalBrowserArgs` để khôi phục kết xuất bằng GPU.

## Giới hạn hiện tại

- Các video bị chủ sở hữu chặn nhúng (embed) sẽ bị bỏ qua.
- YouTube vẫn có thể hiển thị quảng cáo do ứng dụng dùng trình phát chính thức.
- Liên kết dạng "Mix" (ID danh sách phát bắt đầu bằng `RD`) do YouTube tự tạo, nên các bài đọc được có thể khác danh sách thấy trên trình duyệt. Nếu không đọc được thì chỉ thêm video trong liên kết.
- Chưa tìm kiếm được trên SoundCloud: API của họ cần Client ID, mà muốn đăng ký phải có gói Artist Pro.
- [Điều khoản API của SoundCloud](https://developers.soundcloud.com/docs/api/terms-of-use) cấm trình phát gộp nội dung SoundCloud với dịch vụ khác. Chưa rõ điều khoản đó có áp dụng cho trình phát nhúng hay không; tách hai tab riêng không bảo đảm là được phép.
- Chưa có biểu tượng khay hệ thống (tray icon), phím tắt toàn cục (global hotkeys) hay lớp phủ trong game (in-game overlay).
