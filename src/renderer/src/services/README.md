# Dich vu frontend

Folder nay chua cac client goi mang hoac xu ly dich vu ben ngoai giao dien.
`geminiScriptService.ts` la noi tao kich ban Gemini; API key khong duoc ghi
cung ma nguon. Dich vu moi can tach ham request, kieu du lieu tra ve va thong
bao loi de hook co the dung lai.

## English

This folder contains network clients and external-service data processing, not
UI. Keep request construction, response types, and error messages together so
hooks can reuse them. Never place API keys in source; read them from local
state or environment configuration.
