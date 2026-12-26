import { defineConfig } from 'vitest/config'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import pkg from './package.json' with { type: 'json' }

// The web mode builds the browser preview with the fake backend. A relative
// base lets that folder open from anywhere it is copied to.
export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  base: mode === 'web' ? './' : '/',
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: 'es2022', emptyOutDir: true },
  test: {
    // Zag's Svelte build imports its own files without an extension, which
    // only a bundler resolves, so the tests bundle it too.
    server: { deps: { inline: [/@zag-js/, /@glimstone/] } },
    projects: [
      { extends: true, test: { name: 'node', environment: 'node', include: ['src/**/*.test.ts'], exclude: ['src/**/*.dom.test.ts'] } },
      // A DOM test mounts components, which only Svelte's browser build can,
      // so Svelte is bundled with the browser condition there. One that changes
      // a component's props needs runes, so it is a .svelte.ts file.
      {
        extends: true,
        resolve: { conditions: ['browser'] },
        test: {
          name: 'dom',
          environment: 'jsdom',
          include: ['src/**/*.dom.test.ts', 'src/**/*.dom.test.svelte.ts'],
          server: { deps: { inline: [/@zag-js/, /@glimstone/, /[\\/]svelte[\\/]/] } },
        },
      },
    ],
  },
}))
