export function createCreditNotesResource(http) {
  return {
    list: (params) => http.get('/invoices/creditnotes', params),
    create: (payload) => http.post('/invoices/creditnotes', payload),
    update: (id, patch) => http.put(`/invoices/creditnotes/${encodeURIComponent(String(id))}`, patch),
    remove: (id) => http.delete(`/invoices/creditnotes/${encodeURIComponent(String(id))}`),
  };
}
