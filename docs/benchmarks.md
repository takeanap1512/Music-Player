# Số đo hiệu năng

[← Về README](../README.md)

## Điều kiện đo

| | |
| --- | --- |
| Ngày đo | 2026-12-28 |
| Máy | AMD Ryzen 5 5500U (6 nhân, 12 luồng), 15,3 GB RAM, cắm sạc, chế độ nguồn Balanced |
| Hệ điều hành | Windows 11 Home, build 26300 |
| WebView2 | 159.0.4402.78 |
| Bản build | release, `x86_64-pc-windows-gnu`, rustc 1.100.0 |
| Cửa sổ | 900×580, chế độ thu gọn 520×200, màn hình tỉ lệ 125% |
| Nội dung | YouTube `dQw4w9WgXcQ`, SoundCloud `forss/flickermood`, âm lượng 0 |
| Số lượt | 3 lượt, mỗi lượt mở app lại từ đầu |
| Lấy mẫu | mỗi trạng thái chờ ít nhất 12 giây rồi đo 45 giây, 2 mẫu mỗi giây |

- **RAM** là *private working set*, cột "Memory" trong Task Manager, cộng `music-player.exe` và mọi tiến trình WebView2 của nó.
- **Commit** là bộ nhớ đã cấp phát, kể cả phần không nằm trong RAM.
- **CPU** tính theo phần trăm của một nhân. Chia cho 12 để ra phần trăm cả máy đo.
- App chạy trên một desktop ẩn, trang vẫn ở trạng thái hiển thị. Máy vẫn có thể đang được dùng cho việc khác, nên CPU dao động nhiều giữa các lượt.

## RAM và CPU

RAM và commit tính bằng MB.

| Trạng thái | Trung bình | Trung vị | p95 | Thấp nhất – cao nhất | Thời gian trên 60 MB | Commit | CPU (từng lượt) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mở app, chưa phát | 24,4 | 25,3 | 28,2 | 17 – 30 | 0% | 83 | 2,3% (1,7–3,2) |
| YouTube 480p | 46,6 | 47,2 | 60,0 | 2 – 71 | 6% | 192 | 41,8% (37,1–44,9) |
| YouTube 480p, chế độ thu gọn | 45,0 | 46,0 | 52,2 | 4 – 63 | 2% | 188 | 34,3% (28,0–38,4) |
| YouTube 480p, thu nhỏ xuống thanh tác vụ | 26,3 | 24,6 | 49,2 | 12 – 50 | 0% | 189 | 5,7% (4,7–7,3) |
| YouTube 144p | 42,3 | 44,2 | 51,7 | 9 – 62 | 2% | 168 | 30,2% (22,2–37,8) |
| YouTube 144p, thu nhỏ xuống thanh tác vụ | 26,7 | 27,3 | 34,3 | 2 – 35 | 0% | 167 | 5,4% (4,0–7,1) |
| SoundCloud | 38,4 | 40,1 | 50,3 | 12 – 56 | 0% | 159 | 51,0% (36,3–62,9) |
| SoundCloud, thu nhỏ xuống thanh tác vụ | 25,3 | 28,0 | 37,0 | 2 – 38 | 0% | 151 | 3,2% (2,4–4,1) |

## Độ ổn định khi phát

Cộng 3 lượt, mỗi lượt 45 giây.

| Trạng thái | Khung hình | Rớt | Lần dừng chờ | Lệch lớn nhất so với đồng hồ |
| --- | ---: | ---: | ---: | ---: |
| YouTube 480p | 3414 | 0 | 0 | 0,00 giây |
| YouTube 480p, chế độ thu gọn | 3444 | 0 | 0 | 0,00 giây |
| YouTube 480p, thu nhỏ xuống thanh tác vụ | không vẽ | – | 0 | 1,14 giây |
| YouTube 144p | 3429 | 0 | 0 | 0,00 giây |
| YouTube 144p, thu nhỏ xuống thanh tác vụ | không vẽ | – | 0 | 2,85 giây |

Khi thu nhỏ, vị trí phát có lúc chậm hơn đồng hồ dù trình phát không báo dừng chờ. Một phép đo riêng ghi nhận chậm 0,16 giây sau 55 giây.

## Thời gian khởi động

Tính từ lúc chạy file exe đến lần vẽ đầu tiên, khi Windows đã có sẵn file trong bộ nhớ đệm.

Trung vị 1,00 giây (0,66–1,35, 6 lần).

## Cơ chế trả RAM

Mỗi 3 giây, [memory.rs](../src-tauri/src/memory.rs) cộng RAM của cả cây tiến trình. Nếu quá 50 MB, nó gọi `EmptyWorkingSet` cho từng tiến trình. Windows chuyển các trang đó sang danh sách chờ hoặc bộ nhớ nén, nên ứng dụng khác dùng được RAM ấy, còn trang nào app cần thì được nạp lại. Đây là lý do RAM dao động theo nhịp và có lúc xuống rất thấp.

## Chưa đo

- Khi chạy cùng game thật.
- Chất lượng âm thanh bằng tai nghe; phép đo chỉ dựa trên khung hình rớt, số lần dừng chờ và vị trí phát.
- Máy khác, Windows 10 và cửa sổ cỡ lớn.
