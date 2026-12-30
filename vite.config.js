import { defineConfig, loadEnv } from 'vite';
import { resolve } from 'path';
import { cpSync, existsSync, mkdirSync, readdirSync } from 'fs';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd());
  process.env.NODE_ENV = mode;

  return {
    root: 'apps/web-desktop',
    base: '/',
    plugins: [
      {
        name: 'copy-shared-assets',
        closeBundle() {
          const srcDir = resolve(__dirname, 'apps/web-desktop/shared');
          const destDir = resolve(__dirname, 'dist/shared');
          if (!existsSync(srcDir)) return;
          mkdirSync(destDir, { recursive: true });
          for (const entry of readdirSync(srcDir, { withFileTypes: true })) {
            if (entry.isFile() && /\.test\.(m?js|cjs)$/.test(entry.name)) continue;
            cpSync(resolve(srcDir, entry.name), resolve(destDir, entry.name), { recursive: true });
          }
          // Copy classic (non-module) billing scripts that Vite does not bundle
          const billingSrc = resolve(__dirname, 'apps/web-desktop/modules/billing/js');
          const billingDest = resolve(__dirname, 'dist/modules/billing/js');
          for (const file of ['ledger-file-utils.js', 'order-fulfillment.js', 'payment-gateway.js']) {
            const from = resolve(billingSrc, file);
            if (!existsSync(from)) continue;
            mkdirSync(billingDest, { recursive: true });
            cpSync(from, resolve(billingDest, file));
          }
          // Copy widget stylesheets referenced dynamically by home.html and desktop-widgets.js
          const widgetCssSrc = resolve(__dirname, 'apps/web-desktop/modules/widgets/css');
          const widgetCssDest = resolve(__dirname, 'dist/modules/widgets/css');
          if (existsSync(widgetCssSrc)) {
            mkdirSync(widgetCssDest, { recursive: true });
            cpSync(widgetCssSrc, widgetCssDest, { recursive: true });
          }
        }
      },
      {
        name: 'ledger-rewrite-middleware',
        configureServer(server) {
          server.middlewares.use((req, res, next) => {
            const pathName = req.url.split('?')[0];
            if (pathName === '/customer-ledger' || pathName === '/customer-ledger.html' || pathName === '/ledger' || pathName.startsWith('/ledger/') || pathName === '/l' || pathName.startsWith('/l/')) {
              const parts = pathName.split('/').filter(Boolean);
              const token = parts.length >= 2 && (parts[0] === 'ledger' || parts[0] === 'l') ? parts[1] : '';
              res.statusCode = 301;
              res.setHeader('Location', token ? `https://uca.faizal.uk/l/${encodeURIComponent(token)}` : 'https://uca.faizal.uk/');
              res.end();
              return;
            } else if (pathName === '/payment-gateway' || pathName === '/pay' || pathName.startsWith('/p/') || pathName.startsWith('/pay/')) {
              req.url = '/payment-gateway.html' + (req.url.includes('?') ? req.url.slice(req.url.indexOf('?')) : '');
            } else if (pathName === '/order-fulfillment' || pathName === '/plant' || pathName.startsWith('/plant/') || pathName.startsWith('/order-fulfillment/')) {
              req.url = '/order-fulfillment.html' + (req.url.includes('?') ? req.url.slice(req.url.indexOf('?')) : '');
            } else if (pathName === '/track/shipment' || pathName === '/shipment' || pathName.startsWith('/track/shipment') || pathName.startsWith('/shipment/') || pathName === '/s' || pathName.startsWith('/s/')) {
              req.url = '/shipment-track.html' + (req.url.includes('?') ? req.url.slice(req.url.indexOf('?')) : '');
            }
            next();
          });
        }
      }
    ],
    server: {
      port: Number(env.VITE_PORT) || 5173,
      host: '0.0.0.0',
      cors: true,
      proxy: {
        '/api': {
          target: env.VITE_API_TARGET || 'http://localhost:3002',
          changeOrigin: true,
          rewrite: (path) => path.replace(/^\/api/, '/api')
        },
        '/health': {
          target: env.VITE_API_TARGET || 'http://localhost:3002',
          changeOrigin: true
        },
        // Proxy clean wallpaper storage hierarchy during development
        '/storage': {
          target: env.VITE_API_TARGET || 'http://localhost:3002',
          changeOrigin: true
        }
      },
      hmr: {
        protocol: 'ws',
        host: mode === 'production' ? '0.0.0.0' : 'localhost'
      }
    },
    build: {
      outDir: '../../dist',
      emptyOutDir: true,
      sourcemap: mode !== 'production',
      minify: mode === 'production',
      rollupOptions: {
        input: {
          index: resolve(__dirname, 'apps/web-desktop/index.html'),
          home: resolve(__dirname, 'apps/web-desktop/home.html'),
          offline: resolve(__dirname, 'apps/web-desktop/offline.html'),
          'payment-gateway': resolve(__dirname, 'apps/web-desktop/payment-gateway.html'),
          'order-fulfillment': resolve(__dirname, 'apps/web-desktop/order-fulfillment.html'),
          'public-product': resolve(__dirname, 'apps/web-desktop/public-product.html'),
          'shipment-track': resolve(__dirname, 'apps/web-desktop/shipment-track.html')
        }
      }
    }
  };
});
