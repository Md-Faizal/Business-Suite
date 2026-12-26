/**
 * Framework-agnostic headless client SDK for `erp-crm-core` (`/api/v1/*`).
 * Works in any browser frontend (MacOS Web Shell, Zentra, Customer Portal) or Node 20+.
 */
export class ErpCrmClient {
  /**
   * @param {Object} opts
   * @param {string} [opts.baseUrl='/api/v1'] - Base URL of the Rust ERP+CRM server.
   * @param {string|null} [opts.token=null] - Bearer JWT from `/auth/login`.
   * @param {typeof fetch} [opts.fetchImpl=globalThis.fetch] - Optional custom fetch.
   */
  constructor({ baseUrl = '/api/v1', token = null, fetchImpl = globalThis.fetch } = {}) {
    this.baseUrl = baseUrl.replace(/\/+$/, '');
    this.token = token;
    this.fetchImpl = fetchImpl;
  }

  setToken(token) {
    this.token = token;
  }

  async request(path, { method = 'GET', body = undefined } = {}) {
    const headers = { 'content-type': 'application/json' };
    if (this.token) headers.authorization = `Bearer ${this.token}`;

    const res = await this.fetchImpl(`${this.baseUrl}${path}`, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });

    const json = await res.json().catch(() => ({ ok: false, error: { message: res.statusText } }));
    if (!res.ok || json.ok === false) {
      const msg = json?.error?.message || `HTTP ${res.status}`;
      const err = new Error(msg);
      err.status = res.status;
      err.code = json?.error?.code || 'REQUEST_FAILED';
      throw err;
    }
    return json.data;
  }

  // System & Auth
  health() { return this.request('/health'); }
  meta() { return this.request('/meta'); }
  openapi() { return this.fetchImpl(`${this.baseUrl}/openapi.json`).then((r) => r.json()); }
  register(payload) { return this.request('/auth/register', { method: 'POST', body: payload }); }
  async login(username, password) {
    const data = await this.request('/auth/login', { method: 'POST', body: { username, password } });
    this.setToken(data.access_token);
    return data;
  }
  me() { return this.request('/auth/me'); }

  // Core 4 — CRM
  listContacts() { return this.request('/contacts'); }
  createContact(payload) { return this.request('/contacts', { method: 'POST', body: payload }); }
  getContact(id) { return this.request(`/contacts/${id}`); }
  updateContact(id, payload) { return this.request(`/contacts/${id}`, { method: 'PUT', body: payload }); }
  deleteContact(id) { return this.request(`/contacts/${id}`, { method: 'DELETE' }); }
  getCustomerLedger(id) { return this.request(`/contacts/${id}/ledger`); }
  setContactAccess(id, payload) { return this.request(`/contacts/${id}/access`, { method: 'POST', body: payload }); }

  // Core 4 — Catalog
  listCategories() { return this.request('/categories'); }
  createCategory(payload) { return this.request('/categories', { method: 'POST', body: payload }); }
  listProducts() { return this.request('/products'); }
  searchProducts(q) { return this.request(`/products/search?q=${encodeURIComponent(q)}`); }
  createProduct(payload) { return this.request('/products', { method: 'POST', body: payload }); }
  listVariants(productId) { return this.request(`/products/${productId}/variants`); }
  createVariant(productId, payload) { return this.request(`/products/${productId}/variants`, { method: 'POST', body: payload }); }
  listBatches(variantId) { return this.request(`/variants/${variantId}/batches`); }
  createBatch(variantId, payload) { return this.request(`/variants/${variantId}/batches`, { method: 'POST', body: payload }); }

  // Core 4 — Billing & Sales
  calculateBill(items) { return this.request('/billing/calculate', { method: 'POST', body: { items } }); }
  listInvoices() { return this.request('/invoices'); }
  createInvoice(payload) { return this.request('/invoices', { method: 'POST', body: payload }); }
  listInvoiceItems(invoiceId) { return this.request(`/invoices/${invoiceId}/items`); }
  createInvoiceItem(invoiceId, payload) { return this.request(`/invoices/${invoiceId}/items`, { method: 'POST', body: payload }); }
  listPayments() { return this.request('/payments'); }
  createPayment(payload) { return this.request('/payments', { method: 'POST', body: payload }); }
  listOrders() { return this.request('/orders'); }
  createOrder(payload) { return this.request('/orders', { method: 'POST', body: payload }); }
  convertOrderToInvoice(orderId) { return this.request(`/orders/${orderId}/convert-to-invoice`, { method: 'POST' }); }
  listEstimates() { return this.request('/estimates'); }
  createEstimate(payload) { return this.request('/estimates', { method: 'POST', body: payload }); }
  convertEstimateToOrder(estimateId) { return this.request(`/estimates/${estimateId}/convert-to-order`, { method: 'POST' }); }

  // Core 4 — Analytics
  getAnalyticsSummary() { return this.request('/analytics/summary'); }
  getAgingReport() { return this.request('/analytics/aging'); }

  // Medium — Manufacturing, Directory, Settings
  listRawMaterials() { return this.request('/manufacturing/raw-materials'); }
  createRawMaterial(payload) { return this.request('/manufacturing/raw-materials', { method: 'POST', body: payload }); }
  listBmr() { return this.request('/manufacturing/bmr'); }
  createBmr(payload) { return this.request('/manufacturing/bmr', { method: 'POST', body: payload }); }
  listFormulas() { return this.request('/manufacturing/formulas'); }
  createFormula(payload) { return this.request('/manufacturing/formulas', { method: 'POST', body: payload }); }
  listPurchaseOrders() { return this.request('/manufacturing/purchase-orders'); }
  createPurchaseOrder(payload) { return this.request('/manufacturing/purchase-orders', { method: 'POST', body: payload }); }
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
