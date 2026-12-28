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
| Bản so sánh | bản 2026-12-05, trước khi có giao diện mới và cơ chế trả RAM |
| Cửa sổ | 900×580, chế độ thu gọn 520×200, màn hình tỉ lệ 125% |
| Nội dung | YouTube `dQw4w9WgXcQ`, SoundCloud `forss/flickermood`, âm lượng 0 |
| Số lượt | bản hiện tại 3 lượt, bản trước 2 lượt, chạy xen kẽ, mỗi lượt mở app lại từ đầu |
| Lấy mẫu | mỗi trạng thái chờ ít nhất 12 giây rồi đo 45 giây, 2 mẫu mỗi giây |

- **RAM** là *private working set*, cột "Memory" trong Task Manager, cộng `music-player.exe` và mọi tiến trình WebView2 của nó.
- **Commit** là bộ nhớ đã cấp phát, kể cả phần không nằm trong RAM.
- **CPU** tính theo phần trăm của một nhân. Chia cho 12 để ra phần trăm cả máy đo.
- App chạy trên một desktop ẩn, trang vẫn ở trạng thái hiển thị. Máy vẫn có thể đang được dùng cho việc khác, nên CPU dao động nhiều giữa các lượt.

## Bản hiện tại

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

## Bản 2026-12-05

| Trạng thái | Trung bình | Trung vị | p95 | Thấp nhất – cao nhất | Thời gian trên 60 MB | Commit | CPU (từng lượt) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mở app, chưa phát | 55,2 | 55,5 | 56,2 | 52 – 56 | 0% | 82 | 1,5% (1,2–1,8) |
| YouTube 480p | 145,9 | 146,1 | 149,7 | 140 – 151 | 100% | 191 | 34,1% (28,1–40,2) |
| YouTube 480p, chế độ thu gọn | 137,0 | 135,2 | 144,2 | 133 – 144 | 100% | 188 | 28,9% (24,1–33,7) |
| YouTube 480p, thu nhỏ xuống thanh tác vụ | 57,5 | 32,7 | 110,0 | 7 – 110 | 39% | 188 | 3,9% (3,8–4,1) |
| YouTube 144p | 86,1 | 86,3 | 92,0 | 82 – 92 | 100% | 165 | 24,9% (24,2–25,6) |
| YouTube 144p, thu nhỏ xuống thanh tác vụ | 42,1 | 32,6 | 72,5 | 16 – 73 | 28% | 165 | 6,0% (5,7–6,3) |
| SoundCloud | 120,8 | 121,7 | 123,8 | 112 – 124 | 100% | 160 | 40,2% (37,8–42,7) |
| SoundCloud, thu nhỏ xuống thanh tác vụ | 42,0 | 33,3 | 63,8 | 10 – 64 | 39% | 152 | 4,0% (3,1–4,9) |

CPU của bản hiện tại cao hơn khi phát. Các lượt đo dao động rộng và có phần chồng lên nhau, nhưng xu hướng giống nhau ở cả bốn trạng thái phát trong cửa sổ. Nguyên nhân nhiều khả năng là các trang nhớ vừa trả phải nạp lại.

## Độ ổn định khi phát

Đo trên bản hiện tại, cộng 3 lượt, mỗi lượt 45 giây.

| Trạng thái | Khung hình | Rớt | Lần dừng chờ | Lệch lớn nhất so với đồng hồ |
| --- | ---: | ---: | ---: | ---: |
| YouTube 480p | 3414 | 0 | 0 | 0,00 giây |
| YouTube 480p, chế độ thu gọn | 3444 | 0 | 0 | 0,00 giây |
| YouTube 480p, thu nhỏ xuống thanh tác vụ | không vẽ | – | 0 | 1,14 giây |
| YouTube 144p | 3429 | 0 | 0 | 0,00 giây |
| YouTube 144p, thu nhỏ xuống thanh tác vụ | không vẽ | – | 0 | 2,85 giây |

Khi thu nhỏ, vị trí phát có lúc chậm hơn đồng hồ dù trình phát không báo dừng chờ. Một phép đo riêng ghi nhận chậm 0,16 giây sau 55 giây. Bản 2026-12-05 cũng bị, có lượt tới 8,3 giây.

## Thời gian khởi động

Tính từ lúc chạy file exe đến lần vẽ đầu tiên, khi Windows đã có sẵn file trong bộ nhớ đệm.

| Bản | Trung vị (nhanh nhất – chậm nhất) |
| --- | --- |
| Hiện tại | 1,00 giây (0,66–1,35, 6 lần) |
| 2026-12-05 | 1,26 giây (0,89–1,81, 4 lần) |

## Cơ chế trả RAM

Mỗi 3 giây, [memory.rs](../src-tauri/src/memory.rs) cộng RAM của cả cây tiến trình. Nếu quá 50 MB, nó gọi `EmptyWorkingSet` cho từng tiến trình. Windows chuyển các trang đó sang danh sách chờ hoặc bộ nhớ nén, nên ứng dụng khác dùng được RAM ấy, còn trang nào app cần thì được nạp lại. Đây là lý do RAM dao động theo nhịp và có lúc xuống rất thấp.

## Chưa đo

- Khi chạy cùng game thật.
- Chất lượng âm thanh bằng tai nghe; phép đo chỉ dựa trên khung hình rớt, số lần dừng chờ và vị trí phát.
- Máy khác, Windows 10 và cửa sổ cỡ lớn.

## Lịch sử tối ưu

Các phép đo trước đây có điều kiện và cách tính khác nhau, nên không so trực tiếp với bảng ở trên.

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
| Đang phát ở 360×203 (tắt GPU, mặc định) | 164–170 MB | 2,2–2,4% | 0,4–0,5% | 2 lần đo |
| Đang phát thu gọn 200×200 (tắt GPU) | 166 MB | 2,3% | 0,3% | 1 lần đo |

- Mục tiêu ban đầu là 80–150 MB hiện chưa đạt được.
- Khi toàn bộ các nhân CPU đều bị tải trong 30 giây, vị trí phát vẫn tiến đều theo thời gian thực và không bị dừng để nạp (buffering), ở cả hai chế độ bật và tắt GPU.
- Chưa đo: hành vi khi đang chạy game thực tế, hiện tượng giật/khựng âm thanh (audible stutter), và mức dùng CPU khi mở cửa sổ lớn.

### Cấu hình tiết kiệm bộ nhớ

Đo ngày 2026-12-03 trên bản release, 12 luồng, phát video đầu của một Mix 51 bài, âm lượng 0, cửa sổ 900×580. Mỗi cấu hình đo một lần, lấy trung vị 4 mẫu *private working set* của cả cây tiến trình.

| Cấu hình | Bộ nhớ khi phát | Chưa phát | CPU |
| --- | --- | --- | --- |
| Trước (chỉ `--disable-gpu`) | 181 MB | 127 MB | 2,7% |
| Sau khi thêm tham số | 142 MB | 104 MB | 3,2% |

Phần tiết kiệm đến từ các tham số trong `additionalBrowserArgs`: JavaScript chạy ở chế độ nhẹ (`--lite-mode`), chế độ thiết bị yếu, và gộp các tiến trình GPU, mạng, âm thanh vào tiến trình trình duyệt (đổi lại các phần này không còn được tách riêng). Site isolation vẫn được giữ.
