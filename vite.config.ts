/* eslint-disable */
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'path'
import { fileURLToPath } from 'node:url'

const projectRoot = fileURLToPath(new URL('.', import.meta.url))

export default defineConfig({
  // 🚀 CHỐT CHẶN CỐT LÕI: Ép Vite coi thư mục src/renderer làm cửa ngõ chứa index.html
  root: resolve(projectRoot, 'src/renderer'),
  envDir: projectRoot,

  plugins: [
    react(),
    tailwindcss() // Luôn sáng và kích hoạt mượt mà cho Tailwind v4
  ],

  resolve: {
    alias: {
      // Giữ nguyên đường dẫn alias thuận tiện cho việc import trong dự án của bạn
      '@renderer': resolve(projectRoot, 'src/renderer/src')
    }
  },

  build: {
    // 🚀 ĐÃ ĐƯA VÀO ĐÚNG VỊ TRÍ: Nơi xuất bản file tĩnh sau khi biên dịch
    outDir: resolve(projectRoot, 'src/renderer/dist'),
    emptyOutDir: true,
    rollupOptions: {
      input: {
        index: resolve(projectRoot, 'src/renderer/index.html')
      }
    }
  },

  // Cấu hình cổng kết nối và môi trường tối ưu riêng cho Tauri v2
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: true,
    watch: {
      // 🚀 BẢO VỆ TIẾN TRÌNH: Bỏ qua thư mục Rust để tránh việc lưu code Rust làm Vite bị reload ảo
      ignored: ['**/src-tauri/**']
    }
  }
})
