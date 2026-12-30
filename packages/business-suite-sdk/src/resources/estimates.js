export function createEstimatesResource(http) {
  return {
    list: (params) => http.get('/estimates', params),
    create: (payload) => http.post('/estimates', payload),
    convertToOrder: (id, payload) =>
      http.post(`/estimates/${encodeURIComponent(String(id))}/convert-to-order`, payload),
  };
}
