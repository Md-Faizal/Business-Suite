export function createOrdersResource(http) {
  return {
    list: (params) => http.get('/orders', params),
    get: (id) => http.get(`/orders/${encodeURIComponent(String(id))}`),
    create: (payload) => http.post('/orders', payload),
    update: (id, patch) => http.put(`/orders/${encodeURIComponent(String(id))}`, patch),
    remove: (id) => http.delete(`/orders/${encodeURIComponent(String(id))}`),
    nextNumber: (params) => http.get('/orders/next-number', params),
    convertToInvoice: (id, payload) =>
      http.post(`/orders/${encodeURIComponent(String(id))}/convert-to-invoice`, payload),
    resolveInvoiceQr: (payload) => http.post('/orders/resolve-invoice-qr', payload),
    rollingList: {
      counts: () => http.get('/orders/rolling-list/counts'),
      listAll: () => http.get('/orders/rolling-list'),
      listByCustomer: (customerId) =>
        http.get(`/orders/rolling-list/${encodeURIComponent(String(customerId))}`),
      add: (payload) => http.post('/orders/rolling-list', payload),
      update: (itemId, patch) =>
        http.patch(`/orders/rolling-list/${encodeURIComponent(String(itemId))}`, patch),
      remove: (itemId, permanent = false) =>
        http.delete(
          `/orders/rolling-list/${encodeURIComponent(String(itemId))}`,
          permanent ? { permanent: 1 } : undefined
        ),
      addNote: (itemId, payload) =>
        http.post(`/orders/rolling-list/${encodeURIComponent(String(itemId))}/notes`, payload),
    },
    manifests: {
      list: (params) => http.get('/orders/manifests', params),
      get: (id) => http.get(`/orders/manifests/${encodeURIComponent(String(id))}`),
      createOrAppend: (payload) => http.post('/orders/manifest', payload),
      update: (id, patch) =>
        http.put(`/orders/manifests/${encodeURIComponent(String(id))}`, patch),
      remove: (id) => http.delete(`/orders/manifests/${encodeURIComponent(String(id))}`),
      getPublic: (token) =>
        http.get(`/orders/public/manifest/${encodeURIComponent(String(token))}`),
      submitPublic: (token, payload) =>
        http.post(`/orders/public/manifest/${encodeURIComponent(String(token))}/submit`, payload),
    },
  };
}
