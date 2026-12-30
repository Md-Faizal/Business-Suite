/**
 * Core HTTP transport for @business-suite/sdk.
 * - Zero runtime dependencies
 * - Works in browsers (Vanilla JS, React, Vue, etc.) and Node.js
 * - Automatically unwraps Business Suite `{ ok, data, error }` envelopes
 * - Provides ID/number coercion helpers so string DOM attributes never break typed Rust APIs
 */

export class BusinessSuiteApiError extends Error {
  /**
   * @param {number} status
   * @param {string} code
   * @param {string} message
   * @param {unknown} [details]
   */
  constructor(status, code, message, details = null) {
    super(message || `HTTP ${status}`);
    this.name = 'BusinessSuiteApiError';
    this.status = status;
    this.code = code || `HTTP_${status}`;
    this.details = details;
  }
}

/**
 * Coerce a numeric ID from a number or numeric string.
 * @param {number | string | null | undefined} value
 * @returns {number | undefined}
 */
export function toId(value) {
  if (value === null || value === undefined || value === '') return undefined;
  const num = Number(value);
  return Number.isInteger(num) && num > 0 ? num : undefined;
}

/**
 * Build a URL query string ignoring null/undefined/empty values.
 * @param {Record<string, unknown>} [params]
 * @returns {string}
 */
export function toQueryString(params = {}) {
  const sp = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v === undefined || v === null || v === '') continue;
    sp.set(k, String(v));
  }
  const str = sp.toString();
  return str ? `?${str}` : '';
}

/**
 * Unwrap a standard `{ ok: true, data }` envelope if present.
 * @template T
 * @param {unknown} payload
 * @returns {T}
 */
export function unwrapEnvelope(payload) {
  if (
    payload &&
    typeof payload === 'object' &&
    !Array.isArray(payload) &&
    'ok' in payload &&
    'data' in payload
  ) {
    return /** @type {T} */ (payload.data);
  }
  return /** @type {T} */ (payload);
}

/**
 * Create a lightweight HTTP transport bound to a base URL and optional bearer token.
 * @param {{
 *   baseUrl?: string,
 *   token?: string | (() => string | null | undefined) | null,
 *   credentials?: RequestCredentials,
 *   fetchImpl?: typeof fetch,
 * }} [options]
 */
export function createTransport(options = {}) {
  const baseUrl = String(options.baseUrl ?? '/api/v1').replace(/\/+$/, '');
  const fetchFn = options.fetchImpl || globalThis.fetch?.bind(globalThis);
  const credentials = options.credentials ?? 'same-origin';

  if (typeof fetchFn !== 'function') {
    throw new Error('@business-suite/sdk requires a fetch implementation.');
  }

  function resolveHeaders(extra = {}, isJsonBody = false) {
    /** @type {Record<string, string>} */
    const headers = { ...extra };
    if (isJsonBody && !headers['Content-Type']) {
      headers['Content-Type'] = 'application/json';
    }
    const rawToken =
      typeof options.token === 'function' ? options.token() : options.token;
    if (rawToken && !headers['Authorization']) {
      headers['Authorization'] = `Bearer ${rawToken}`;
    }
    return headers;
  }

  function buildUrl(path, query) {
    const cleanPath = path.startsWith('/') ? path : `/${path}`;
    return `${baseUrl}${cleanPath}${toQueryString(query)}`;
  }

  /**
   * Perform a JSON API request and unwrap `{ ok, data }`.
   * @template T
   * @param {string} method
   * @param {string} path
   * @param {{ query?: Record<string, unknown>, body?: unknown, headers?: Record<string, string>, raw?: boolean }} [req]
   * @returns {Promise<T>}
   */
  async function request(method, path, req = {}) {
    const hasBody = req.body !== undefined;
    const response = await fetchFn(buildUrl(path, req.query), {
      method,
      credentials,
      headers: resolveHeaders(req.headers, hasBody),
      body: hasBody ? JSON.stringify(req.body) : undefined,
    });

    const contentType = response.headers?.get?.('content-type') || '';
    const isJson = contentType.includes('application/json');
    const payload = isJson
      ? await response.json().catch(() => null)
      : await response.text().catch(() => '');

    if (!response.ok || (isJson && payload && payload.ok === false)) {
      const errObj = payload && typeof payload === 'object' ? payload.error : null;
      const code =
        (errObj && typeof errObj === 'object' && errObj.code) ||
        `HTTP_${response.status}`;
      const message =
        (errObj && typeof errObj === 'object' && errObj.message) ||
        (typeof errObj === 'string' && errObj) ||
        (typeof payload === 'string' && payload.trim()) ||
        `Request failed with HTTP ${response.status}`;
      throw new BusinessSuiteApiError(response.status, code, message, errObj);
    }

    if (req.raw) return /** @type {T} */ (payload);
    return unwrapEnvelope(payload);
  }

  /**
   * Perform a binary/PDF request and return a Blob.
   * @param {string} method
   * @param {string} path
   * @param {{ query?: Record<string, unknown>, body?: unknown, headers?: Record<string, string> }} [req]
   * @returns {Promise<Blob>}
   */
  async function requestBlob(method, path, req = {}) {
    const hasBody = req.body !== undefined;
    const response = await fetchFn(buildUrl(path, req.query), {
      method,
      credentials,
      headers: resolveHeaders(req.headers, hasBody),
      body: hasBody ? JSON.stringify(req.body) : undefined,
    });

    if (!response.ok) {
      const contentType = response.headers?.get?.('content-type') || '';
      if (contentType.includes('application/json')) {
        const payload = await response.json().catch(() => null);
        const errObj = payload?.error;
        throw new BusinessSuiteApiError(
          response.status,
          errObj?.code || `HTTP_${response.status}`,
          errObj?.message || `PDF request failed with HTTP ${response.status}`,
          errObj
        );
      }
      const text = await response.text().catch(() => '');
      throw new BusinessSuiteApiError(
        response.status,
        `HTTP_${response.status}`,
        text.trim() || `PDF request failed with HTTP ${response.status}`
      );
    }

    return response.blob();
  }

  return {
    baseUrl,
    buildUrl,
    request,
    requestBlob,
    get: (path, query, opts) => request('GET', path, { query, ...opts }),
    post: (path, body, opts) => request('POST', path, { body, ...opts }),
    put: (path, body, opts) => request('PUT', path, { body, ...opts }),
    patch: (path, body, opts) => request('PATCH', path, { body, ...opts }),
    delete: (path, query, opts) => request('DELETE', path, { query, ...opts }),
  };
}
