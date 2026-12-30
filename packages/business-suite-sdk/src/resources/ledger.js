export function createLedgerResource(http) {
  return {
    customers: (params) => http.get('/billing/ledger/customers', params),
    recalculate: () => http.post('/billing/ledger/recalculate'),
    exportPdfUrl: (params) => http.buildUrl('/billing/ledger/export-pdf', params),
    exportPdfBlob: (params) => http.requestBlob('GET', '/billing/ledger/export-pdf', { query: params }),
    calculate: (payload) => http.post('/billing/calculate', payload),
    getPreference: (customer, product) =>
      http.get(
        `/billing/preference/${encodeURIComponent(String(customer))}/${encodeURIComponent(String(product))}`
      ),
    savePreference: (payload) => http.post('/billing/preference', payload),
    customerItems: (customer) =>
      http.get(`/billing/customer-items/${encodeURIComponent(String(customer))}`),
    paymentLinks: {
      list: (params) => http.get('/billing/payment-links', params),
      create: (payload) => http.post('/billing/payment-links', payload),
      update: (id, patch) =>
        http.put(`/billing/payment-links/${encodeURIComponent(String(id))}`, patch),
      remove: (id) => http.delete(`/billing/payment-links/${encodeURIComponent(String(id))}`),
      settle: (id, payload) =>
        http.post(`/billing/payment-links/${encodeURIComponent(String(id))}/settle`, payload),
    },
  };
}
