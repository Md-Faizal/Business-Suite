import { createTransport, BusinessSuiteApiError, toId, toQueryString, unwrapEnvelope } from './client.js';
import { createInvoicesResource } from './resources/invoices.js';
import { createPaymentsResource } from './resources/payments.js';
import { createCreditNotesResource } from './resources/creditNotes.js';
import { createOrdersResource } from './resources/orders.js';
import { createEstimatesResource } from './resources/estimates.js';
import { createLedgerResource } from './resources/ledger.js';
import { createDocumentsResource } from './resources/documents.js';
import { createSettingsResource } from './resources/settings.js';
import { createContactsResource } from './resources/contacts.js';
import { createPublicPortalResource } from './resources/publicPortal.js';

/**
 * Create a unified, app-agnostic Business Suite API client.
 * Usable from Vanilla JS, React/TypeScript, Vue, or Node.js.
 *
 * @param {{
 *   baseUrl?: string,
 *   token?: string | (() => string | null | undefined) | null,
 *   credentials?: RequestCredentials,
 *   fetchImpl?: typeof fetch,
 * }} [options]
 */
export function createBusinessSuiteClient(options = {}) {
  const http = createTransport(options);

  return {
    baseUrl: http.baseUrl,
    http,
    invoices: createInvoicesResource(http),
    payments: createPaymentsResource(http),
    creditNotes: createCreditNotesResource(http),
    orders: createOrdersResource(http),
    estimates: createEstimatesResource(http),
    ledger: createLedgerResource(http),
    documents: createDocumentsResource(http),
    settings: createSettingsResource(http),
    contacts: createContactsResource(http),
    publicPortal: createPublicPortalResource(http),
  };
}

export {
  BusinessSuiteApiError,
  createTransport,
  toId,
  toQueryString,
  unwrapEnvelope,
};

// Expose global convenience namespace for classic (non-module) browser scripts
if (typeof globalThis !== 'undefined' && typeof globalThis.window !== 'undefined') {
  globalThis.window.BusinessSuiteSdk = {
    createBusinessSuiteClient,
    BusinessSuiteApiError,
    toId,
    unwrapEnvelope,
  };
}
