import { defineConfig } from 'vite';
export default defineConfig({
    server: { host: '127.0.0.1' },
    preview: { host: '127.0.0.1' },
    build: {
        rollupOptions: {
            output: {
                manualChunks(id) {
                    if (id.replaceAll('\\', '/').includes('/node_modules/cytoscape/'))
                        return 'graph-engine';
                },
            },
        },
    },
});
