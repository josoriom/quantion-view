import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'
import { existsSync } from 'node:fs'

const localConfig = new URL('./vite.local.ts', import.meta.url)

async function readLocalPlugins(): Promise<Plugin[]> {
  if (!existsSync(localConfig)) return []
  const local = (await import(/* @vite-ignore */ localConfig.href)) as { localPlugins: () => Plugin[] }
  return local.localPlugins()
}

const proxied = [
  { prefix: '/remote', target: 'http://134.115.48.123' },
  { prefix: '/github-raw', target: 'https://raw.githubusercontent.com' },
  { prefix: '/github-api', target: 'https://api.github.com' },
]

const proxy = Object.fromEntries(
  proxied.map((entry) => [
    entry.prefix,
    {
      target: entry.target,
      changeOrigin: true,
      rewrite: (path: string) => path.replace(entry.prefix, ''),
    },
  ]),
)

// https://vite.dev/config/
export default defineConfig(async () => ({
  base: '/',
  clearScreen: false,
  plugins: [react(), ...(await readLocalPlugins())],
  server: {
    port: 1420,
    strictPort: true,
    proxy,
    watch: { ignored: ['**/src-tauri/**'] },
  },
}))
