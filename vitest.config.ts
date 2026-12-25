import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [react()],
  // Its own folder per worktree: worktrees share node_modules, where the default cache would be shared too.
  cacheDir: '.vite-cache',
  test: {
    environment: 'jsdom',
    exclude: ['**/node_modules/**', '**/dist/**', '.claude/worktrees/**', '.scratch/**'],
  },
})
