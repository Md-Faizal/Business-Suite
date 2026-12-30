import test from 'node:test';
import assert from 'node:assert/strict';
import { createBusinessSuiteClient, BusinessSuiteApiError, toId } from './index.js';

function mockFetch(handler) {
  return async (url, init) => {
    const res = await handler(url, init);
    return {
      ok: res.status >= 200 && res.status < 300,
      status: res.status,
      headers: {
        get: (name) => (name.toLowerCase() === 'content-type' ? res.contentType || 'application/json' : null),
      },
      json: async () => res.body,
      text: async () => (typeof res.body === 'string' ? res.body : JSON.stringify(res.body)),
      blob: async () => res.blob || new Blob(['%PDF-1.4'], { type: 'application/pdf' }),
    };
  };
}

test('unwraps { ok, data } envelope and maps settings to flat object', async () => {
  const sdk = createBusinessSuiteClient({
    baseUrl: 'https://example.test/api/v1',
    fetchImpl: mockFetch(() => ({
      status: 200,
      body: {
        ok: true,
        data: [
          { setting_key: 'payment_upi_id', setting_value: 'shop@upi' },
          { setting_key: 'invoice_duplex_print', setting_value: 'true' },
        ],
      },
    })),
  });

  const map = await sdk.settings.getMap();
  assert.deepEqual(map, {
    payment_upi_id: 'shop@upi',
    invoice_duplex_print: 'true',
  });
});

test('coerces string paymentId to integer for previewPaymentPdf', async () => {
  let capturedBody = null;
  let capturedUrl = null;
  const sdk = createBusinessSuiteClient({
    baseUrl: '/api/v1',
    fetchImpl: mockFetch((url, init) => {
      capturedUrl = url;
      capturedBody = JSON.parse(init.body);
      return { status: 200, contentType: 'application/pdf' };
    }),
  });

  const blob = await sdk.documents.previewPaymentPdf('215');
  assert.equal(capturedUrl, '/api/v1/documents/payment/preview-pdf');
  assert.deepEqual(capturedBody, { paymentId: 215 });
  assert.equal(blob.type, 'application/pdf');
});

test('throws BusinessSuiteApiError on API failure envelope', async () => {
  const sdk = createBusinessSuiteClient({
    fetchImpl: mockFetch(() => ({
      status: 400,
      body: { ok: false, error: { code: 'VALIDATION_ERROR', message: 'Invalid invoice' } },
    })),
  });

  await assert.rejects(
    () => sdk.invoices.get(999),
    (err) => {
      assert.ok(err instanceof BusinessSuiteApiError);
      assert.equal(err.status, 400);
      assert.equal(err.code, 'VALIDATION_ERROR');
      assert.equal(err.message, 'Invalid invoice');
      return true;
    }
  );
});

test('toId handles valid numbers, numeric strings, and invalid values', () => {
  assert.equal(toId(42), 42);
  assert.equal(toId('215'), 215);
  assert.equal(toId(''), undefined);
  assert.equal(toId('INV-01'), undefined);
  assert.equal(toId(null), undefined);
});
