import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// `base: './'` keeps every URL relative, so the built `dist/` works from any
// path (a GitHub Pages project page, a sub-directory, `file://` aside).
export default defineConfig({
  base: './',
  plugins: [svelte()],
  worker: { format: 'es' },
});
