import { toId } from '../client.js';

export function createDocumentsResource(http) {
  return {
    previewInvoicePdf: ({ invoiceId, invoiceNo } = {}) => {
      const body = {};
      const numId = toId(invoiceId);
      if (numId) body.invoiceId = numId;
      if (invoiceNo !== undefined && invoiceNo !== null && String(invoiceNo).trim()) {
        body.invoiceNo = String(invoiceNo);
      }
      return http.requestBlob('POST', '/documents/invoice/preview-pdf', { body });
    },
    getInvoicePdfUrl: ({ invoiceId, invoiceNo } = {}) =>
      http.buildUrl('/documents/invoice/pdf', {
        invoiceId: toId(invoiceId),
        invoiceNo: invoiceNo !== undefined && invoiceNo !== null ? String(invoiceNo) : undefined,
      }),
    previewEstimatePdf: (estimatePayload) =>
      http.requestBlob('POST', '/documents/estimate/preview-pdf', { body: estimatePayload }),
    previewPaymentPdf: (paymentId) => {
      const numId = toId(paymentId);
      return http.requestBlob('POST', '/documents/payment/preview-pdf', {
        body: { paymentId: numId ?? paymentId },
      });
    },
    getPaymentPdfUrl: (paymentId) =>
      http.buildUrl('/documents/payment/pdf', { paymentId: toId(paymentId) ?? paymentId }),
    previewOpeningBalancePdf: ({ customerId, customerName } = {}) => {
      const body = {};
      const numId = toId(customerId);
      if (numId) body.customerId = numId;
      if (customerName !== undefined && customerName !== null && String(customerName).trim()) {
        body.customerName = String(customerName);
      }
      return http.requestBlob('POST', '/documents/opening-balance/preview-pdf', { body });
    },
    getOpeningBalancePdfUrl: ({ customerId, customerName } = {}) =>
      http.buildUrl('/documents/opening-balance/pdf', {
        customerId: toId(customerId),
        customerName,
      }),
  };
}
