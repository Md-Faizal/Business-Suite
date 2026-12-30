export function createContactsResource(http) {
  return {
    list: (params) => http.get('/contacts', params),
    search: (query) => http.get('/contacts', { search: query }),
    get: (id) => http.get(`/contacts/${encodeURIComponent(String(id))}`),
    create: (payload) => http.post('/contacts', payload),
    update: (id, patch) => http.put(`/contacts/${encodeURIComponent(String(id))}`, patch),
    remove: (id) => http.delete(`/contacts/${encodeURIComponent(String(id))}`),
    ledger: (id) => http.get(`/contacts/${encodeURIComponent(String(id))}/ledger`),
    tracking: (identifier) => http.get(`/contacts/${encodeURIComponent(String(identifier))}/tracking`),
    updateAllActivity: () => http.post('/contacts/activity/update-all'),
  };
}
