import { fileURLToPath } from 'node:url'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

const at = (p: string) => fileURLToPath(new URL(p, import.meta.url))

// base './' so the build opens from the program's own folder, whatever its address is.
export default defineConfig({
  base: './',
  plugins: [react()],
  resolve: { alias: { '@': at('./src') } },
  clearScreen: false,
  server: { port: 5183, strictPort: true },
  build: { target: 'es2022', outDir: 'dist' },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
})
