/**
 * Shared @business-suite/sdk instance for the Billing module.
 * All Billing UI pages import `billingSdk` instead of hand-writing fetch('/api/v1/...') calls.
 */
import { createBusinessSuiteClient } from '../../../../../packages/business-suite-sdk/src/index.js';

const apiOrigin =
  (typeof window !== 'undefined' && window.BILLING_API_BASE)
    ? String(window.BILLING_API_BASE).replace(/\/+$/, '')
    : '';

export const billingSdk = createBusinessSuiteClient({
  baseUrl: `${apiOrigin}/api/v1`,
  credentials: 'same-origin',
});

if (typeof window !== 'undefined') {
  window.billingSdk = billingSdk;
}
