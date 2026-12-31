import { createBusinessSuiteClient } from '@business-suite/sdk';

/**
 * Single shared @business-suite/sdk client for the entire Business Suite web/desktop app.
 * Never hand-write fetch('/api/v1/...') inside feature components.
 */
export const sdk = createBusinessSuiteClient({
  baseUrl: '/api/v1',
  credentials: 'same-origin',
});
