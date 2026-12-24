import preact from '@preact/preset-vite';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [preact()],
  clearScreen: false,
  server: { port: 4792, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  build: { target: 'chrome120' },
});
