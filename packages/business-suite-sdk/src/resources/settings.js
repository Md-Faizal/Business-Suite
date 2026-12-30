export function createSettingsResource(http) {
  return {
    list: () => http.get('/settings'),
    /**
     * Fetch all business settings as a clean flat `{ [key]: value }` map.
     */
    async getMap() {
      const rows = await http.get('/settings');
      /** @type {Record<string, string>} */
      const map = {};
      if (Array.isArray(rows)) {
        for (const row of rows) {
          if (row && row.setting_key) {
            map[row.setting_key] = row.setting_value ?? '';
          }
        }
      } else if (rows && typeof rows === 'object') {
        Object.assign(map, rows);
      }
      return map;
    },
    /**
     * Save one setting `{ setting_key, setting_value }` or a map `{ settings: { ... } }`.
     */
    save: (settingsMap) => http.post('/settings', { settings: settingsMap }),
    saveOne: (settingKey, settingValue, settingType) =>
      http.put('/settings', {
        setting_key: settingKey,
        setting_value: settingValue,
        setting_type: settingType,
      }),
  };
}
