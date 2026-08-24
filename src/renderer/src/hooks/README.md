# Hooks frontend

Hook la lop quan ly state va giao tiep runtime. Hook co the goi
`tauriApi.invoke`, lang nghe event, chuan hoa loi va tra ve mot API nho cho
component.

## Quy tac

- Nhom hook lon theo folder tinh nang, vi du `watermark/useWatermark.ts`.
- Khong render JSX trong hook.
- Tat listener trong cleanup cua `useEffect`.
- Khong tu dong xoa file; chi gui danh sach muc tieu da duoc nguoi dung chon.
