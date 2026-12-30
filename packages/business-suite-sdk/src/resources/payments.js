export function createPaymentsResource(http) {
  return {
    list: (params) => http.get('/payments', params),
    get: (id) => http.get(`/payments/${encodeURIComponent(String(id))}`),
    create: (payload) => http.post('/payments', payload),
    update: (id, patch) => http.put(`/payments/${encodeURIComponent(String(id))}`, patch),
    remove: (id) => http.delete(`/payments/${encodeURIComponent(String(id))}`),
    nextReference: (params) => http.get('/payments/next-reference', params),
    nextCreditReference: (params) => http.get('/payments/next-credit-reference', params),
    totalCollected: (params) => http.get('/payments/total-collected', params),
    summary: (params) => http.get('/payments/summary', params),
  };
}
