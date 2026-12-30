export class BusinessSuiteApiError extends Error {
  status: number;
  code: string;
  details: unknown;
  constructor(status: number, code: string, message: string, details?: unknown);
}

export interface BusinessSuiteClientOptions {
  baseUrl?: string;
  token?: string | (() => string | null | undefined) | null;
  credentials?: RequestCredentials;
  fetchImpl?: typeof fetch;
}

export interface InvoiceRecord {
  id: number;
  customer_id: number;
  customer_name?: string;
  invoice_no: string;
  invoice_date?: string | null;
  due_date?: string | null;
  total_amount: number;
  total_discount: number;
  total_gst: number;
  round_off: number;
  grand_total: number;
  previous_due: number;
  notes?: string | null;
  status?: string;
  items?: Record<string, unknown>[];
  created_at: string;
  updated_at: string;
}

export interface PaymentRecord {
  id: number;
  customer_id: number;
  type: 'PAYMENT' | 'CREDIT_NOTE' | string;
  amount: number;
  credit_amount: number;
  reason?: string | null;
  payment_medium?: string | null;
  reference_number?: string | null;
  payment_date?: string | null;
  invoice_id?: number | null;
  notes?: string | null;
  created_at: string;
}

export interface LedgerCustomerRow {
  id: number;
  customer_id: number;
  name: string;
  phone?: string | null;
  email?: string | null;
  exclude_from_stats?: number | boolean;
  opening_balance: number;
  total_bills: number;
  total_debit: number;
  total_payments: number;
  total_credit: number;
  amountDue: number;
  bills: Record<string, unknown>[];
  payments: Record<string, unknown>[];
}

export interface BusinessSuiteClient {
  baseUrl: string;
  http: {
    baseUrl: string;
    buildUrl: (path: string, query?: Record<string, unknown>) => string;
    request: <T = unknown>(method: string, path: string, req?: Record<string, unknown>) => Promise<T>;
    requestBlob: (method: string, path: string, req?: Record<string, unknown>) => Promise<Blob>;
    get: <T = unknown>(path: string, query?: Record<string, unknown>, opts?: Record<string, unknown>) => Promise<T>;
    post: <T = unknown>(path: string, body?: unknown, opts?: Record<string, unknown>) => Promise<T>;
    put: <T = unknown>(path: string, body?: unknown, opts?: Record<string, unknown>) => Promise<T>;
    patch: <T = unknown>(path: string, body?: unknown, opts?: Record<string, unknown>) => Promise<T>;
    delete: <T = unknown>(path: string, query?: Record<string, unknown>, opts?: Record<string, unknown>) => Promise<T>;
  };
  invoices: {
    list: (params?: Record<string, unknown>) => Promise<InvoiceRecord[]>;
    get: (id: number | string) => Promise<InvoiceRecord>;
    create: (payload: Record<string, unknown>) => Promise<InvoiceRecord>;
    update: (id: number | string, patch: Record<string, unknown>) => Promise<InvoiceRecord>;
    updateStatus: (id: number | string, status: string) => Promise<Record<string, unknown>>;
    remove: (id: number | string) => Promise<{ ok: boolean; deleted_id: number }>;
    summary: (params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
    itemCount: (id: number | string) => Promise<{ count: number }>;
    items: (id: number | string) => Promise<Record<string, unknown>[]>;
    addItem: (id: number | string, item: Record<string, unknown>) => Promise<Record<string, unknown>>;
    outstanding: (params?: Record<string, unknown>) => Promise<Record<string, unknown>[]>;
    recalculateLedger: () => Promise<Record<string, unknown>>;
    normalizeId: (value: number | string | null | undefined) => number | undefined;
  };
  payments: {
    list: (params?: Record<string, unknown>) => Promise<PaymentRecord[]>;
    get: (id: number | string) => Promise<PaymentRecord>;
    create: (payload: Record<string, unknown>) => Promise<PaymentRecord>;
    update: (id: number | string, patch: Record<string, unknown>) => Promise<PaymentRecord>;
    remove: (id: number | string) => Promise<{ ok: boolean; deleted_id: number }>;
    nextReference: (params?: Record<string, unknown>) => Promise<{ reference: string; nextReference: string }>;
    nextCreditReference: (params?: Record<string, unknown>) => Promise<{ reference: string; nextReference: string }>;
    totalCollected: (params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
    summary: (params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
  };
  creditNotes: {
    list: (params?: Record<string, unknown>) => Promise<PaymentRecord[]>;
    create: (payload: Record<string, unknown>) => Promise<PaymentRecord>;
    update: (id: number | string, patch: Record<string, unknown>) => Promise<PaymentRecord>;
    remove: (id: number | string) => Promise<{ ok: boolean; deleted_id: number }>;
  };
  orders: {
    list: (params?: Record<string, unknown>) => Promise<Record<string, unknown>[]>;
    get: (id: number | string) => Promise<Record<string, unknown>>;
    create: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    update: (id: number | string, patch: Record<string, unknown>) => Promise<Record<string, unknown>>;
    remove: (id: number | string) => Promise<{ ok: boolean; deleted_id: number }>;
    nextNumber: (params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
    convertToInvoice: (id: number | string, payload?: Record<string, unknown>) => Promise<Record<string, unknown>>;
    resolveInvoiceQr: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    rollingList: {
      counts: () => Promise<Record<string, unknown>>;
      listAll: () => Promise<Record<string, unknown>[]>;
      listByCustomer: (customerId: number | string) => Promise<Record<string, unknown>[]>;
      add: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
      update: (itemId: number | string, patch: Record<string, unknown>) => Promise<Record<string, unknown>>;
      remove: (itemId: number | string, permanent?: boolean) => Promise<Record<string, unknown>>;
      addNote: (itemId: number | string, payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    };
    manifests: {
      list: (params?: Record<string, unknown>) => Promise<Record<string, unknown>[]>;
      get: (id: number | string) => Promise<Record<string, unknown>>;
      createOrAppend: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
      update: (id: number | string, patch: Record<string, unknown>) => Promise<Record<string, unknown>>;
      remove: (id: number | string) => Promise<Record<string, unknown>>;
      getPublic: (token: string) => Promise<Record<string, unknown>>;
      submitPublic: (token: string, payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    };
  };
  estimates: {
    list: (params?: Record<string, unknown>) => Promise<Record<string, unknown>[]>;
    create: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    convertToOrder: (id: number | string, payload?: Record<string, unknown>) => Promise<Record<string, unknown>>;
  };
  ledger: {
    customers: (params?: Record<string, unknown>) => Promise<LedgerCustomerRow[]>;
    recalculate: () => Promise<Record<string, unknown>>;
    exportPdfUrl: (params?: Record<string, unknown>) => string;
    exportPdfBlob: (params?: Record<string, unknown>) => Promise<Blob>;
    calculate: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    getPreference: (customer: string, product: string) => Promise<Record<string, unknown>>;
    savePreference: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    customerItems: (customer: string) => Promise<Record<string, unknown>[]>;
    paymentLinks: {
      list: (params?: Record<string, unknown>) => Promise<Record<string, unknown>[]>;
      create: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
      update: (id: number | string, patch: Record<string, unknown>) => Promise<Record<string, unknown>>;
      remove: (id: number | string) => Promise<Record<string, unknown>>;
      settle: (id: number | string, payload?: Record<string, unknown>) => Promise<Record<string, unknown>>;
    };
  };
  documents: {
    previewInvoicePdf: (params?: { invoiceId?: number | string; invoiceNo?: string | number }) => Promise<Blob>;
    getInvoicePdfUrl: (params?: { invoiceId?: number | string; invoiceNo?: string | number }) => string;
    previewEstimatePdf: (estimatePayload: Record<string, unknown>) => Promise<Blob>;
    previewPaymentPdf: (paymentId: number | string) => Promise<Blob>;
    getPaymentPdfUrl: (paymentId: number | string) => string;
    previewOpeningBalancePdf: (params?: { customerId?: number | string; customerName?: string }) => Promise<Blob>;
    getOpeningBalancePdfUrl: (params?: { customerId?: number | string; customerName?: string }) => string;
  };
  settings: {
    list: () => Promise<Array<{ setting_key: string; setting_value: string; setting_type?: string }>>;
    getMap: () => Promise<Record<string, string>>;
    save: (settingsMap: Record<string, unknown>) => Promise<Record<string, unknown>>;
    saveOne: (settingKey: string, settingValue: string, settingType?: string) => Promise<Record<string, unknown>>;
  };
  contacts: {
    list: (params?: Record<string, unknown>) => Promise<Record<string, unknown>[]>;
    search: (query: string) => Promise<Record<string, unknown>[]>;
    get: (id: number | string) => Promise<Record<string, unknown>>;
    create: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    update: (id: number | string, patch: Record<string, unknown>) => Promise<Record<string, unknown>>;
    remove: (id: number | string) => Promise<Record<string, unknown>>;
    ledger: (id: number | string) => Promise<Record<string, unknown>>;
    tracking: (identifier: number | string) => Promise<Record<string, unknown>>;
    updateAllActivity: () => Promise<Record<string, unknown>>;
  };
  publicPortal: {
    ledger: (token: string) => Promise<Record<string, unknown>>;
    items: (token: string) => Promise<Record<string, unknown>[]>;
    submitOrder: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    trackEvent: (payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    paymentLink: (code: string) => Promise<Record<string, unknown>>;
    confirmPayment: (code: string, payload: Record<string, unknown>) => Promise<Record<string, unknown>>;
    receiptPdfUrl: (code: string) => string;
  };
}

export function createBusinessSuiteClient(options?: BusinessSuiteClientOptions): BusinessSuiteClient;
export function toId(value: number | string | null | undefined): number | undefined;
export function toQueryString(params?: Record<string, unknown>): string;
export function unwrapEnvelope<T = unknown>(payload: unknown): T;
