<p align="center">
  <img src="src-tauri/icons/icon.png" width="112" alt="Logo Music Player: mâm đĩa than có tay kim">
</p>

<h1 align="center">Music Player</h1>

<p align="center">
  Nghe YouTube và SoundCloud trong một cửa sổ nhỏ, nhẹ máy khi chơi game.<br>
  Windows 10/11 64-bit · Rust · Tauri v2 · WebView2
</p>

<p align="center">
  <img src="docs/screenshot.jpg" width="820" alt="Cửa sổ chính: trình phát bên trái, hàng đợi bên phải, thanh điều khiển ở dưới">
</p>

## Giới thiệu

Music Player phát nhạc qua trình phát nhúng chính thức của YouTube và SoundCloud, không cần mở cả trình duyệt. Trọng tâm của dự án là chiếm ít RAM:

- **24 MB** khi mở app, chưa phát
- **47 MB** khi phát YouTube 480p (bản trước: 146 MB)
- **38 MB** khi phát SoundCloud (bản trước: 121 MB)
- **26 MB** khi phát YouTube và thu nhỏ xuống thanh tác vụ

Điều kiện đo và số liệu đầy đủ nằm ở phần [Hiệu năng](#hiệu-năng).

## Tính năng

**Nghe nhạc**

- Hai tab YouTube và SoundCloud, mỗi tab có hàng đợi, trộn bài và lặp lại riêng.
- Nhận link video, playlist và Mix của YouTube; link bài, playlist và link chia sẻ `on.soundcloud.com` của SoundCloud.
- Tìm bài trên YouTube theo tên (cần [API key](#tìm-kiếm-youtube-bằng-api-key)).
- Sắp xếp lại, xoá từng bài hoặc xoá cả hàng đợi.
- Mở lại app thì hàng đợi, âm lượng và cài đặt vẫn còn.

**Giao diện**

- Màu của app đổi theo ảnh bìa bài đang chọn, kể cả thanh tiêu đề trên Windows 11.
- Chế độ thu gọn 520×200 và nút ghim cửa sổ luôn ở trên cùng.

<p align="center">
  <img src="docs/theme-silver.jpg" width="520" alt="App chuyển sang màu xám bạc theo ảnh bìa">
</p>

<p align="center">
  <img src="docs/compact.jpg" width="520" alt="Chế độ thu gọn">
</p>

**Tiết kiệm tài nguyên**

- Trình phát chỉ được mở khi bấm phát, và tự đóng 30 giây sau khi chuyển sang tab kia.
- Khi cả app chiếm quá 50 MB, phần RAM ít dùng được trả lại cho Windows (kiểm tra mỗi 3 giây).
- Thu nhỏ xuống thanh tác vụ thì giao diện ngừng vẽ, nhạc vẫn phát và tự chuyển bài.

## Bắt đầu

### Chạy bản portable

1. Tải `MusicPlayer-portable.zip` từ [bản phát hành mới nhất](https://github.com/takeanap1512/Music-Player/releases/latest) và giải nén cả file vào một thư mục.
2. Mở `music-player.exe`. Giữ `WebView2Loader.dll` ở cùng thư mục, thiếu file này app không chạy.

App cần WebView2, có sẵn trên Windows 11. File chưa được ký số nên Windows SmartScreen có thể cảnh báo ở lần mở đầu tiên.

Bạn cũng có thể tự [build từ mã nguồn](#build-từ-mã-nguồn).

### Sử dụng

| Muốn | Làm |
| --- | --- |
| Thêm bài hoặc playlist | Dán link vào ô trên cùng rồi nhấn Enter |
| Tìm bài | Gõ tên bài vào chính ô đó (tab YouTube) |
| Xoá cả hàng đợi | Bấm **Xoá hết** hai lần |
| Chơi game cho nhẹ | Thu nhỏ app xuống thanh tác vụ |
| Giảm thêm CPU | Trong video YouTube, bấm bánh răng → **Quality** → **144p**. YouTube nhớ lựa chọn này |

### Tìm kiếm YouTube bằng API key

Dán link không cần key. Để tìm theo tên:

1. Tạo một project trên [Google Cloud Console](https://console.cloud.google.com/) và bật **YouTube Data API v3**.
2. Vào **Credentials**, tạo một **API key** và giới hạn key chỉ dùng cho YouTube Data API v3.
3. Trong app, bấm nút **Cài đặt** ở góc trên bên phải rồi dán key.

Hạn mức mặc định là 10.000 đơn vị mỗi ngày và mỗi lần tìm tốn 100 đơn vị, tức khoảng 100 lần tìm.

> [!WARNING]
> Key được lưu dạng văn bản thuần tại `%APPDATA%\dev.musicplayer.app\settings.json`. Đừng gửi file này cho người khác.

## Hiệu năng

| Trạng thái | RAM trước | RAM hiện tại | CPU trước | CPU hiện tại |
| --- | ---: | ---: | ---: | ---: |
| Mở app, chưa phát | 55 MB | **24 MB** | 1% | 2% |
| YouTube 480p | 146 MB | **47 MB** | 34% | 42% |
| YouTube 480p, chế độ thu gọn | 137 MB | **45 MB** | 29% | 34% |
| YouTube 480p, thu nhỏ xuống thanh tác vụ | 57 MB | **26 MB** | 4% | 6% |
| YouTube 144p | 86 MB | **42 MB** | 25% | 30% |
| YouTube 144p, thu nhỏ xuống thanh tác vụ | 42 MB | **27 MB** | 6% | 5% |
| SoundCloud | 121 MB | **38 MB** | 40% | 51% |
| SoundCloud, thu nhỏ xuống thanh tác vụ | 42 MB | **25 MB** | 4% | 3% |

*Trước* là bản 2026-12-05. RAM là số Task Manager hiện, cộng mọi tiến trình của app, lấy trung bình. CPU tính theo phần trăm của **một** nhân; trên máy đo có 12 luồng, 42% của một nhân là khoảng 3,5% cả máy.

- **Phát ổn định:** không rớt khung hình nào trong 10.287 khung.
- **Đánh đổi:** CPU khi phát cao hơn bản trước khoảng 5–11% của một nhân, nhiều khả năng do phải nạp lại phần RAM vừa trả.
- **RAM dao động:** khi phát 480p, RAM vượt 60 MB trong khoảng 6% thời gian, cao nhất 71 MB.
- **Bộ nhớ đã cấp phát (commit) không giảm**, vẫn khoảng 150–190 MB khi phát. App chỉ giảm phần RAM vật lý đang chiếm.
- **Chưa đo** khi chạy cùng game thật.

Phân bố chi tiết, phương pháp đo và lịch sử tối ưu: [docs/benchmarks.md](docs/benchmarks.md).

## Build từ mã nguồn

Cần Rust, MinGW-w64 (từ MSYS2) và WebView2. Dự án được build và thử với toolchain `x86_64-pc-windows-gnu`, `rustc 1.100`; toolchain MSVC chưa được thử.

```powershell
cargo install tauri-cli --version "^2"
cd src-tauri
cargo tauri build --no-bundle
```

Kết quả nằm ở `src-tauri/target/release/`: `music-player.exe` (khoảng 4 MB) và `WebView2Loader.dll`. Việc tạo bộ cài chưa được thử.

Khi phát triển:

```powershell
cd src-tauri
cargo run
cargo test
cargo clippy --all-targets
```

## Cấu trúc mã nguồn

Giao diện là HTML, CSS và JavaScript thuần, không cần Node hay bundler.

| Đường dẫn | Nhiệm vụ |
| --- | --- |
| `ui/app.js` | Trạng thái app, giao diện, tìm kiếm |
| `ui/player.js`, `ui/soundcloud.js` | Điều khiển hai trình phát nhúng |
| `ui/queue.js`, `ui/links.js` | Hàng đợi và nhận dạng link |
| `ui/tint.js` | Lấy màu chủ đạo từ ảnh bìa |
| `src-tauri/src/main.rs` | Khởi động, cửa sổ và các lệnh giao diện gọi tới |
| `src-tauri/src/memory.rs` | Trả RAM ít dùng cho Windows |
| `src-tauri/src/background.rs` | Giảm tải khi thu nhỏ |
| `src-tauri/src/youtube.rs`, `src-tauri/src/soundcloud.rs` | Đọc thông tin bài và tìm kiếm |
| `src-tauri/src/settings.rs` | Lưu và kiểm tra cài đặt |

Vẽ bằng GPU đang tắt để không tranh GPU với game. Nếu dùng cửa sổ lớn và thấy CPU cao, bạn có thể bỏ `--disable-gpu` trong `additionalBrowserArgs` của [tauri.conf.json](src-tauri/tauri.conf.json) rồi build lại.

## Giới hạn

- Video bị chủ sở hữu chặn nhúng sẽ được bỏ qua, và YouTube vẫn có thể hiện quảng cáo.
- Mix (playlist có ID bắt đầu bằng `RD`) do YouTube tạo riêng cho từng lần xem, nên danh sách có thể khác trên trình duyệt. Nếu không đọc được, app chỉ thêm video trong link.
- Chưa tìm kiếm được trên SoundCloud, vì API của họ cần Client ID và việc đăng ký đòi gói Artist Pro.
- Khi thu nhỏ, nhạc có thể chậm đi một chút so với thời gian thực (từ gần 0 tới 2,9 giây trong các lượt đo 45 giây).
- Chưa có biểu tượng khay hệ thống, phím tắt toàn cục hay lớp phủ trong game.
- [Điều khoản API của SoundCloud](https://developers.soundcloud.com/docs/api/terms-of-use) cấm trình phát gộp nội dung của họ với dịch vụ khác. Chưa rõ điều này có áp dụng cho trình phát nhúng hay không, và việc tách hai tab không bảo đảm là được phép.

## Ghi công

Ảnh bìa trong ảnh chụp màn hình thuộc về các nghệ sĩ và đơn vị phát hành: GREY D, Phương Mỹ Chi x DTAP, OSAD, Sơn Tùng M-TP, Hoàng Thùy Linh, HIEUTHUHAI, NEGAV và Kiều Anh. Ảnh chỉ dùng để minh hoạ giao diện. YouTube và SoundCloud là nhãn hiệu của chủ sở hữu tương ứng; dự án này không liên kết với họ.
