# Huong dan cho React renderer

Renderer dung React 19, TypeScript va Tailwind CSS 4. `App.tsx` giu orchestration
toan cuc: session, theme, tab va khoi tao hook. Component tinh nang nen nam
trong folder rieng, nhan state qua props va khong tao singleton moi.

## Khi them tab

1. Them hook/loai hang vao folder feature.
2. Them component tab vao `src/modules/<feature>/`.
3. Dang ky `SIDEBAR_TABS`, render branch trong `App.tsx`, va tu dien `vi/en`.
4. Neu can IPC, them command Rust va dang ky trong `src-tauri/src/main.rs`.
5. Kiem tra desktop va viewport nho de khong co tran ngang.

## Hanh vi preview file

Duong dan local can duoc doi qua `convertFileSrc` khi chay Tauri. Khong doc
localStorage/cookie cua trinh duyet de tim file. Khi chay web preview khong co
Tauri, UI phai hien thi trang thai khong co file local thay vi bao da xuat.

## English

The renderer uses React 19, TypeScript, and Tailwind CSS 4. `App.tsx` owns
global orchestration for session, theme, navigation, and hook setup. Feature
components receive state through props and must not create new singletons.
Register new tabs in navigation, `App.tsx`, and both locale dictionaries.
Convert local paths with `convertFileSrc` in Tauri and verify small viewports
for horizontal overflow.
