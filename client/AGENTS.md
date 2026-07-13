# Client ownership

Own `client/**`, client workflow, and client coordination documentation. Keep Electron code isolated from portable domain/client API code. Require `contextIsolation: true`, `nodeIntegration: false`, sandboxed renderers where compatible, typed/narrow preload IPC, CSP, navigation/window allowlists, and no renderer secrets. Tests are headless (`CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never`); never launch a visible Electron/browser window or real media prompt.
