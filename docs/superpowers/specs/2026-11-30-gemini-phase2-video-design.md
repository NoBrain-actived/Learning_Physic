# Gemini Phase 2 Video Design

## Intent

Cho phép bước 04 của Phase 2 dùng Gemini Developer API để biến ảnh từng cảnh thành video, thay vì giả định mọi API video đều theo OpenAI `/videos`.

## Goals

- Thêm giao thức `Gemini Interactions` vào slot video.
- Dùng `x-goog-api-key`, endpoint `/v1beta/interactions`, model đề xuất `gemini-omni-1.2-flash`.
- Gửi ảnh PNG và prompt chuyển động; nhận MP4 inline hoặc qua URI/file download.
- Kiểm tra catalog bằng Gemini auth mà không tạo nội dung.
- Không tự retry request tạo video và không ghi key vào project/log/browser storage.

## Non-goals

- Không hỗ trợ Vertex AI/OAuth/service account trong thay đổi này.
- Không chạy paid smoke test và không tự thay cấu hình hiện có.
- Không thay pipeline OpenAI Videos hoặc renderer local.

## Approaches

1. Gemini Developer API / Interactions (chọn): phù hợp API key tại UI hiện có, ít cấu hình, hỗ trợ image-to-video.
2. Vertex AI/Veo: cần OAuth, project và region; không phù hợp slot key đơn giản.
3. Ép Gemini qua OpenAI `/videos`: không tương thích hợp đồng và là nguyên nhân lỗi hiện tại.

## Design

UI thêm protocol `gemini-interactions` và hướng dẫn URL/model. Backend chọn auth theo protocol/hostname, không theo model text. Adapter Gemini tạo một interaction với ảnh base64, prompt, output video 720p/8 giây và tỷ lệ 16:9 hoặc 9:16; đọc video từ REST `steps` hoặc URI file. Các test HTTP cục bộ xác nhận header, payload, output và giữ nguyên đường OpenAI.
