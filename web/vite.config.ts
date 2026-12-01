import { defineConfig } from 'vite';

// One public origin: build watcher + Rust static server, both served on port 3001.
// No second Vite HTTP listener; refresh the browser after edits.
export default defineConfig({
  server: { host: '127.0.0.1', strictPort: true },
  build: { outDir: 'dist', emptyOutDir: true, chunkSizeWarningLimit: 650, rolldownOptions: { input: { main: 'index.html', video: 'video.html', story: 'story.html', motion:'motion.html' } } },
});

