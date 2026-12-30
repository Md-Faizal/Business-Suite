export function createPublicPortalResource(http) {
  return {
    ledger: (token) => http.get(`/public/ledger/${encodeURIComponent(String(token))}`),
    items: (token) => http.get(`/public/ledger/${encodeURIComponent(String(token))}/items`),
    submitOrder: (payload) => http.post('/public/orders', payload),
    trackEvent: (payload) => http.post('/public/ledger/events', payload),
    paymentLink: (code) => http.get(`/public/payments/${encodeURIComponent(String(code))}`),
    confirmPayment: (code, payload) =>
      http.post(`/public/payments/${encodeURIComponent(String(code))}/confirm`, payload),
    receiptPdfUrl: (code) =>
      http.buildUrl(`/public/payments/${encodeURIComponent(String(code))}/receipt.pdf`),
  };
}
