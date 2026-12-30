import { toId } from '../client.js';

export function createInvoicesResource(http) {
  return {
    list: (params) => http.get('/invoices', params),
    get: (id) => http.get(`/invoices/${encodeURIComponent(String(id))}`),
    create: (payload) => http.post('/invoices', payload),
    update: (id, patch) => http.put(`/invoices/${encodeURIComponent(String(id))}`, patch),
    updateStatus: (id, status) =>
      http.put(`/invoices/${encodeURIComponent(String(id))}/status`, { status }),
    remove: (id) => http.delete(`/invoices/${encodeURIComponent(String(id))}`),
    summary: (params) => http.get('/invoices/summary', params),
    itemCount: (id) => http.get(`/invoices/${encodeURIComponent(String(id))}/item-count`),
    items: (id) => http.get(`/invoices/${encodeURIComponent(String(id))}/items`),
    addItem: (id, item) => http.post(`/invoices/${encodeURIComponent(String(id))}/items`, item),
    outstanding: (params) => http.get('/invoices/customers/outstanding', params),
    recalculateLedger: () => http.post('/invoices/ledger/recalculate'),
    normalizeId: toId,
  };
}
