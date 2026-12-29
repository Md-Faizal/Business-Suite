/**
 * MacOS Web Shell -> Headless Rust ERP+CRM Core (`/api/v1/*`) client bridge.
 * Exposes `window.ErpV1` for incremental module migration without breaking legacy `/api/*` routes.
 * Secrets never live here: uses the active session/Nexus Bearer token from the browser or explicit `setToken()`.
 */
(function (global) {
  'use strict';

  class ErpCrmClient {
    constructor({ baseUrl = '/api/v1', token = null, fetchImpl = global.fetch?.bind(global) } = {}) {
      this.baseUrl = String(baseUrl || '/api/v1').replace(/\/+$/, '');
      this.token = token;
      this.fetchImpl = fetchImpl;
    }

    setToken(token) {
      this.token = token || null;
    }

    getAuthToken() {
      if (this.token) return this.token;
      try {
        return (
          global.localStorage?.getItem('nexus_token') ||
          global.localStorage?.getItem('auth_token') ||
          null
        );
      } catch (_) {
        return null;
      }
    }

    async request(path, { method = 'GET', body = undefined } = {}) {
      const headers = { 'content-type': 'application/json' };
      const tok = this.getAuthToken();
      if (tok) headers.authorization = `Bearer ${tok}`;

      const res = await this.fetchImpl(`${this.baseUrl}${path}`, {
        method,
        headers,
        credentials: 'same-origin',
        body: body !== undefined ? JSON.stringify(body) : undefined,
      });

      const json = await res.json().catch(() => ({ ok: false, error: { message: res.statusText } }));
      if (!res.ok || json.ok === false) {
        const err = new Error(json?.error?.message || `HTTP ${res.status}`);
        err.status = res.status;
        err.code = json?.error?.code || 'REQUEST_FAILED';
        throw err;
      }
      return json.data;
    }

    // System & Nexus Central Auth
    health() { return this.request('/health'); }
    meta() { return this.request('/meta'); }
    nexusStatus() { return this.request('/auth/nexus/status'); }
    async nexusLogin(identifier, password, deviceName = 'macOS Web Desktop') {
      const data = await this.request('/auth/nexus/login', {
        method: 'POST',
        body: { identifier, password, device_name: deviceName },
      });
      if (data?.access_token) this.setToken(data.access_token);
      return data;
    }

    // Core 4 — CRM (Contacts)
    listContacts() { return this.request('/contacts'); }
    createContact(payload) { return this.request('/contacts', { method: 'POST', body: payload }); }
    getContact(id) { return this.request(`/contacts/${encodeURIComponent(id)}`); }
    updateContact(id, payload) { return this.request(`/contacts/${encodeURIComponent(id)}`, { method: 'PUT', body: payload }); }
    deleteContact(id) { return this.request(`/contacts/${encodeURIComponent(id)}`, { method: 'DELETE' }); }
    getCustomerLedger(id) { return this.request(`/contacts/${encodeURIComponent(id)}/ledger`); }
    listShipments(id) { return this.request(`/contacts/${encodeURIComponent(id)}/shipments`); }
    createShipment(id, payload) { return this.request(`/contacts/${encodeURIComponent(id)}/shipments`, { method: 'POST', body: payload }); }
    setContactAccess(id, payload) { return this.request(`/contacts/${encodeURIComponent(id)}/access`, { method: 'POST', body: payload }); }

    // Core 4 — Catalog (Products, Variants, Batches)
    listCategories() { return this.request('/categories'); }
    createCategory(payload) { return this.request('/categories', { method: 'POST', body: payload }); }
    listProducts() { return this.request('/products'); }
    searchProducts(q) { return this.request(`/products/search?q=${encodeURIComponent(q || '')}`); }
    createProduct(payload) { return this.request('/products', { method: 'POST', body: payload }); }
    listVariants(productId) { return this.request(`/products/${encodeURIComponent(productId)}/variants`); }
    createVariant(productId, payload) { return this.request(`/products/${encodeURIComponent(productId)}/variants`, { method: 'POST', body: payload }); }
    listBatches(variantId) { return this.request(`/variants/${encodeURIComponent(variantId)}/batches`); }
    createBatch(variantId, payload) { return this.request(`/variants/${encodeURIComponent(variantId)}/batches`, { method: 'POST', body: payload }); }
    depleteBatch(batchId, qty) { return this.request(`/batches/${encodeURIComponent(batchId)}/deplete`, { method: 'POST', body: { qty } }); }

    // Core 4 — Billing & Sales
    calculateBill(items) { return this.request('/billing/calculate', { method: 'POST', body: { items } }); }
    listInvoices() { return this.request('/invoices'); }
    createInvoice(payload) { return this.request('/invoices', { method: 'POST', body: payload }); }
    listInvoiceItems(invoiceId) { return this.request(`/invoices/${encodeURIComponent(invoiceId)}/items`); }
    createInvoiceItem(invoiceId, payload) { return this.request(`/invoices/${encodeURIComponent(invoiceId)}/items`, { method: 'POST', body: payload }); }
    listPayments() { return this.request('/payments'); }
    createPayment(payload) { return this.request('/payments', { method: 'POST', body: payload }); }
    listOrders() { return this.request('/orders'); }
    createOrder(payload) { return this.request('/orders', { method: 'POST', body: payload }); }
    convertOrderToInvoice(orderId) { return this.request(`/orders/${encodeURIComponent(orderId)}/convert-to-invoice`, { method: 'POST' }); }
    listEstimates() { return this.request('/estimates'); }
    createEstimate(payload) { return this.request('/estimates', { method: 'POST', body: payload }); }
    convertEstimateToOrder(estimateId) { return this.request(`/estimates/${encodeURIComponent(estimateId)}/convert-to-order`, { method: 'POST' }); }

    // Core 4 — Analytics
    getAnalyticsSummary() { return this.request('/analytics/summary'); }
    getAgingReport() { return this.request('/analytics/aging'); }
    getCustomerHealth() { return this.request('/analytics/customer-health'); }
    getAnalyticsRange(from, to) {
      return this.request(`/analytics/range?from=${encodeURIComponent(from)}&to=${encodeURIComponent(to)}`);
    }

    // Medium — Manufacturing, Directory, Settings
    listRawMaterials() { return this.request('/manufacturing/raw-materials'); }
    createRawMaterial(payload) { return this.request('/manufacturing/raw-materials', { method: 'POST', body: payload }); }
    listBmr() { return this.request('/manufacturing/bmr'); }
    createBmr(payload) { return this.request('/manufacturing/bmr', { method: 'POST', body: payload }); }
    listFormulas() { return this.request('/manufacturing/formulas'); }
    createFormula(payload) { return this.request('/manufacturing/formulas', { method: 'POST', body: payload }); }
    listPurchaseOrders() { return this.request('/manufacturing/purchase-orders'); }
    createPurchaseOrder(payload) { return this.request('/manufacturing/purchase-orders', { method: 'POST', body: payload }); }
    listSupplierPayments() { return this.request('/manufacturing/supplier-payments'); }
    createSupplierPayment(payload) { return this.request('/manufacturing/supplier-payments', { method: 'POST', body: payload }); }
    listStaff() { return this.request('/directory/staff'); }
    createStaff(payload) { return this.request('/directory/staff', { method: 'POST', body: payload }); }
    listLicenses() { return this.request('/directory/licenses'); }
    createLicense(payload) { return this.request('/directory/licenses', { method: 'POST', body: payload }); }
    listDeadlines() { return this.request('/directory/deadlines'); }
    createDeadline(payload) { return this.request('/directory/deadlines', { method: 'POST', body: payload }); }
    listVaultDocs() { return this.request('/directory/documents'); }
    createVaultDoc(payload) { return this.request('/directory/documents', { method: 'POST', body: payload }); }
    listSettings() { return this.request('/settings'); }
    upsertSetting(payload) { return this.request('/settings', { method: 'PUT', body: payload }); }
  }

  /**
   * Normalizes Rust `{ ok, data, error }` envelopes so legacy screens checking
   * `.success`, `.ok`, `.data`, or `error` strings all work identically.
   */
  function normalizeV1Envelope(json) {
    if (!json || typeof json !== 'object' || Array.isArray(json)) return json;
    if (Object.prototype.hasOwnProperty.call(json, 'ok') && !Object.prototype.hasOwnProperty.call(json, 'success')) {
      return Object.assign({}, json, { success: Boolean(json.ok) });
    }
    return json;
  }

  /**
   * Installs a scoped fetch shim ONLY for `/api/v1/*` requests:
   * 1. Auto-attaches active Nexus/session Bearer token if not already provided.
   * 2. Normalizes `{ ok, data }` JSON responses to include `success: Boolean(ok)`.
   * Zero effect on non-`/api/v1/` requests or `ErpV1` direct SDK calls.
   */
  function installV1FetchShim(client) {
    if (!global.fetch || global.__erpV1FetchShimInstalled) return;
    const rawFetch = global.fetch.bind(global);
    global.__erpV1FetchShimInstalled = true;
    global.__erpV1RawFetch = rawFetch;
    client.fetchImpl = rawFetch;

    global.fetch = async function patchedFetch(input, init) {
      const url = typeof input === 'string' ? input : (input && input.url) || '';
      const isV1 = url.startsWith('/api/v1/') || url.includes('/api/v1/');
      if (!isV1) return rawFetch(input, init);

      if (typeof global.location !== 'undefined' && global.location.hostname === 'mac2.faizal.uk') {
        const rewritten = url
          .replace('/api/v1/health', '/health')
          .replace('/api/v1/meta', '/api')
          .replace('/api/v1/', '/api/');
        const rewrittenInput = typeof input === 'string' ? rewritten : new Request(rewritten, input);
        input = rewrittenInput;
      }

      const opts = Object.assign({}, init || {});
      const headers = new Headers(opts.headers || (typeof input !== 'string' && input && input.headers) || {});
      if (!headers.has('authorization')) {
        const tok = client.getAuthToken();
        if (tok) headers.set('authorization', `Bearer ${tok}`);
      }
      opts.headers = headers;

      const resp = await rawFetch(input, opts);
      const ct = resp.headers.get('content-type') || '';
      if (!ct.includes('application/json')) return resp;

      const cloned = resp.clone();
      const origJson = resp.json.bind(resp);
      resp.json = async function () {
        try {
          const data = await origJson();
          return normalizeV1Envelope(data);
        } catch (_) {
          return cloned.json();
        }
      };
      return resp;
    };
  }

  const defaultClient = new ErpCrmClient({ baseUrl: '/api/v1' });
  global.ErpCrmClient = ErpCrmClient;
  global.ErpV1 = defaultClient;
  global.ErpV1.normalizeEnvelope = normalizeV1Envelope;
  installV1FetchShim(defaultClient);
})(typeof window !== 'undefined' ? window : globalThis);
