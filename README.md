# Music Player

Ứng dụng nhỏ gọn cho Windows, viết bằng Rust với Tauri v2, phát nhạc YouTube thông qua trình phát YouTube IFrame chính thức trong WebView2, thiết kế để chạy song song khi chơi game.

## Tính năng

- Dán liên kết video hoặc danh sách phát YouTube.
- Hàng đợi phát nhạc hỗ trợ sắp xếp lại thứ tự và xóa bài.
- Phát ngẫu nhiên (shuffle) và lặp lại (repeat).
- Tìm kiếm trực tiếp (yêu cầu khóa API YouTube Data API v3).
- Luôn hiển thị trên cùng (always on top).
- Chế độ video thu gọn 200×200.
- Tự động khôi phục hàng đợi, âm lượng và cài đặt khi mở lại ứng dụng.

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
5. Mở ứng dụng, vào tab **Cài đặt** và dán khóa API vào.

Lưu ý:

- Hạn mức (quota) mặc định là 10.000 đơn vị/ngày; mỗi lượt tìm kiếm tiêu tốn 100 đơn vị.
- Khóa API được lưu dưới dạng văn bản thuần (plain text) tại `%APPDATA%\dev.musicplayer.app\settings.json`.

## Mức sử dụng tài nguyên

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

## Bật lại GPU rendering

Trạng thái "tắt GPU" mặc định hiện tại do tham số `--disable-gpu` trong trường `additionalBrowserArgs` tại tệp [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json). Nếu bạn dùng cửa sổ kích thước lớn và thấy mức tiêu thụ CPU cao, có thể xóa `--disable-gpu` khỏi `additionalBrowserArgs` để khôi phục kết xuất bằng GPU.

## Giới hạn hiện tại

- Các video bị chủ sở hữu chặn nhúng (embed) sẽ bị bỏ qua.
- YouTube vẫn có thể hiển thị quảng cáo do ứng dụng dùng trình phát chính thức.
- Liên kết dạng "Mix" (có ID danh sách phát bắt đầu bằng `RD`) chỉ thêm video đơn lẻ, không thêm cả danh sách.
- Chưa có biểu tượng khay hệ thống (tray icon), phím tắt toàn cục (global hotkeys) hay lớp phủ trong game (in-game overlay).
