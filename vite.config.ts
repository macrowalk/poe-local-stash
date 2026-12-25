import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Port 1420 is for `tauri dev` only (tauri.conf.json's devUrl); a release build opens no port.
export default defineConfig({
  plugins: [react()],
  server: { port: 1420, strictPort: true },
})
