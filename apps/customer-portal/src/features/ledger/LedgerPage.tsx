import React, { useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  ArrowUpRight,
  Calendar,
  ChevronDown,
  ChevronRight,
  Download,
  ExternalLink,
  Eye,
  FileText,
  Package,
  Search,
  ShoppingBag,
  X,
} from 'lucide-react';
import { LedgerResponse } from '../../shared/api/types';
import { portalApi } from '../../shared/api/portalApi';
import { downloadCsv, formatINR, formatShortDate } from '../../shared/ui/format';
import { AnimatedNumber } from '../../shared/ui/AnimatedNumber';
import { AnimatedSegmentedSlider } from '../../shared/ui/AnimatedSegmentedSlider';

interface LedgerPageProps {
  ledger: LedgerResponse;
  token: string;
  onGoToOrder: () => void;
  onGoToPay: (amount?: number) => void;
}

type TableTab = 'invoices' | 'payments' | 'orders';
type SortField = 'ref' | 'date' | 'status' | 'amount';
type DateRangePreset =
  | 'all'
  | 'this_month'
  | 'last_month'
  | 'this_quarter'
  | 'last_quarter'
  | 'this_year'
  | 'last_year'
  | 'custom';

interface PdfModalState {
  title: string;
  url: string | null;
  downloadName: string;
  loading: boolean;
  error: string | null;
}

const FrostedPdfThumbnail: React.FC<{
  pdfUrl: string;
  title: string;
  label: string;
  accent: 'indigo' | 'emerald';
  onClick: () => void;
}> = ({ pdfUrl, title, label, accent, onClick }) => {
  const [blobUrl, setBlobUrl] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let created: string | null = null;
    fetch(pdfUrl)
      .then((res) => (res.ok ? res.blob() : null))
      .then((blob) => {
        if (!active || !blob) return;
        const pdfBlob =
          blob.type === 'application/pdf' ? blob : new Blob([blob], { type: 'application/pdf' });
        created = URL.createObjectURL(pdfBlob);
        setBlobUrl(created);
      })
      .catch(() => {});
    return () => {
      active = false;
      if (created) URL.revokeObjectURL(created);
    };
  }, [pdfUrl]);

  const hoverBorder = accent === 'emerald' ? 'hover:border-emerald-400' : 'hover:border-indigo-400';
  const iconColor = accent === 'emerald' ? 'text-emerald-500' : 'text-indigo-500';
  const barColor = accent === 'emerald' ? 'bg-emerald-500/60' : 'bg-indigo-500/60';

  return (
    <button
      type="button"
      onClick={onClick}
      className={`group relative flex h-28 w-44 shrink-0 flex-col items-center justify-center overflow-hidden rounded-xl border border-slate-200/80 bg-white/60 shadow-xs transition ${hoverBorder} dark:border-white/15 dark:bg-white/5`}
    >
      {blobUrl ? (
        <iframe
          src={`${blobUrl}#toolbar=0&navpanes=0&scrollbar=0&view=FitH`}
          title={title}
          tabIndex={-1}
          className="pointer-events-none absolute -top-2 -left-2 h-[220%] w-[220%] origin-top-left scale-[0.48] border-0 opacity-85 blur-[1.5px]"
        />
      ) : (
        <div className="pointer-events-none absolute inset-3 space-y-1.5 blur-[2px] opacity-55">
          <div className={`h-2 w-14 rounded ${barColor}`} />
          <div className="h-1.5 w-full rounded bg-slate-300 dark:bg-white/20" />
          <div className="h-1.5 w-5/6 rounded bg-slate-300 dark:bg-white/20" />
          <div className="h-1.5 w-3/4 rounded bg-slate-300 dark:bg-white/20" />
        </div>
      )}
      <div className="pointer-events-none absolute inset-0 bg-white/30 backdrop-blur-[2px] transition group-hover:bg-white/15 group-hover:backdrop-blur-[1px] dark:bg-slate-950/35" />
      <div className="relative z-10 inline-flex items-center gap-1.5 rounded-full bg-white/95 px-3 py-1 text-[11px] font-semibold text-slate-900 shadow-sm dark:bg-slate-900/95 dark:text-white">
        <ExternalLink className={`h-3 w-3 ${iconColor}`} />
        <span>{label}</span>
      </div>
    </button>
  );
};

function formatDaysAgo(raw?: string | null): string {
  const ms = parseDateMs(raw);
  if (!ms) return '';
  const days = Math.max(0, Math.floor((Date.now() - ms) / 86_400_000));
  if (days === 0) return 'Today';
  if (days === 1) return '1 day ago';
  return `${days} days ago`;
}

function getDateBounds(
  preset: DateRangePreset,
  customStart: string,
  customEnd: string
): { start: number | null; end: number | null } {
  if (preset === 'all') return { start: null, end: null };
  const now = new Date();
  const y = now.getFullYear();
  const m = now.getMonth();
  const q = Math.floor(m / 3);
  const startOf = (yr: number, mo: number, day = 1) => new Date(yr, mo, day, 0, 0, 0, 0).getTime();
  const endOf = (yr: number, mo: number, day: number) =>
    new Date(yr, mo, day, 23, 59, 59, 999).getTime();

  switch (preset) {
    case 'this_month':
      return { start: startOf(y, m), end: endOf(y, m + 1, 0) };
    case 'last_month':
      return { start: startOf(y, m - 1), end: endOf(y, m, 0) };
    case 'this_quarter':
      return { start: startOf(y, q * 3), end: endOf(y, q * 3 + 3, 0) };
    case 'last_quarter':
      return { start: startOf(y, q * 3 - 3), end: endOf(y, q * 3, 0) };
    case 'this_year':
      return { start: startOf(y, 0), end: endOf(y, 11, 31) };
    case 'last_year':
      return { start: startOf(y - 1, 0), end: endOf(y - 1, 11, 31) };
    case 'custom':
      return {
        start: customStart ? new Date(`${customStart}T00:00:00`).getTime() : null,
        end: customEnd ? new Date(`${customEnd}T23:59:59.999`).getTime() : null,
      };
  }
}

interface PdfPreviewState {
  title: string;
  url: string;
}

function parseDateMs(raw?: string | null): number {
  if (!raw) return 0;
  const ms = new Date(raw).getTime();
  return Number.isNaN(ms) ? 0 : ms;
}

function getPaymentAmount(p: any): number {
  const isCredit = String(p.type || '').toUpperCase() === 'CREDIT_NOTE';
  if (isCredit) {
    return Number(Number(p.credit_amount || 0) > 0 ? p.credit_amount : p.amount || 0);
  }
  return Number(p.amount || 0);
}

function formatPaymentMethod(raw?: string | null, type?: string | null): string {
  const isCredit = String(type || '').toUpperCase() === 'CREDIT_NOTE';
  if (isCredit) return 'Credit Note';
  const cleaned = String(raw || '')
    .replace(/[_-]+/g, ' ')
    .trim();
  if (!cleaned) return 'Payment';
  const upper = cleaned.toUpperCase();
  if (['UPI', 'NEFT', 'RTGS', 'IMPS', 'CASH', 'CARD'].includes(upper)) {
    return upper === 'CASH' ? 'Cash' : upper === 'CARD' ? 'Card' : upper;
  }
  return cleaned
    .toLowerCase()
    .split(/\s+/)
    .map((w) => (['upi', 'neft', 'rtgs', 'imps'].includes(w) ? w.toUpperCase() : w[0].toUpperCase() + w.slice(1)))
    .join(' ');
}

function formatOrderStatus(order: any): { label: string; cls: string } {
  const stage = String(order.current_stage || '').toLowerCase();
  const status = String(order.status || '').toLowerCase();
  if (status === 'complete' || status === 'completed' || status === 'delivered' || stage === 'stage3') {
    return {
      label: 'Delivered',
      cls: 'bg-emerald-500/10 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300',
    };
  }
  if (stage === 'stage2' || status === 'processing' || status === 'dispatched') {
    return {
      label: 'Processing',
      cls: 'bg-indigo-500/10 text-indigo-700 dark:bg-indigo-400/15 dark:text-indigo-300',
    };
  }
  return {
    label: 'Pending',
    cls: 'bg-amber-500/10 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300',
  };
}

function formatYearMonth(raw?: string | null): { year: string; monthKey: string; monthLabel: string } {
  const ms = parseDateMs(raw);
  if (!ms) return { year: 'Undated', monthKey: 'Undated', monthLabel: 'Undated' };
  const d = new Date(ms);
  const year = String(d.getFullYear());
  const monthLabel = d.toLocaleDateString('en-IN', { month: 'long', year: 'numeric' });
  const monthKey = `${year}-${String(d.getMonth() + 1).padStart(2, '0')}`;
  return { year, monthKey, monthLabel };
}

export const LedgerPage: React.FC<LedgerPageProps> = ({
  ledger,
  token,
  onGoToOrder,
  onGoToPay,
}) => {
  const [tableTab, setTableTab] = useState<TableTab>('invoices');
  const [search, setSearch] = useState('');
  const [datePreset, setDatePreset] = useState<DateRangePreset>('all');
  const [customStart, setCustomStart] = useState('');
  const [customEnd, setCustomEnd] = useState('');
  const [sortField, setSortField] = useState<SortField>('date');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('desc');
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [highlightedRef, setHighlightedRef] = useState<string | null>(null);
  const [expandedRowKey, setExpandedRowKey] = useState<string | null>(null);
  const [orderModal, setOrderModal] = useState<any | null>(null);
  const [pdfModal, setPdfModal] = useState<PdfModalState | null>(null);

  useEffect(() => {
    if (!orderModal && !pdfModal) return;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.body.style.overflow = prevOverflow;
    };
  }, [orderModal, pdfModal]);

  const toggleExpand = (key: string) => {
    setExpandedRowKey((prev) => (prev === key ? null : key));
  };

  const closePdfModal = () => {
    if (pdfModal?.url && pdfModal.url.startsWith('blob:')) {
      URL.revokeObjectURL(pdfModal.url);
    }
    setPdfModal(null);
  };

  const openPdfInModal = async (
    title: string,
    fetchUrl: string,
    downloadName: string,
    postBody?: unknown
  ) => {
    setPdfModal({ title, url: null, downloadName, loading: true, error: null });
    try {
      const res = await fetch(
        fetchUrl,
        postBody
          ? {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify(postBody),
            }
          : { method: 'GET' }
      );
      if (!res.ok) throw new Error(`Unable to load PDF (HTTP ${res.status})`);
      const blob = await res.blob();
      const pdfBlob =
        blob.type === 'application/pdf' ? blob : new Blob([blob], { type: 'application/pdf' });
      const blobUrl = URL.createObjectURL(pdfBlob);
      setPdfModal({ title, url: blobUrl, downloadName, loading: false, error: null });
    } catch (err) {
      setPdfModal({
        title,
        url: null,
        downloadName,
        loading: false,
        error: err instanceof Error ? err.message : 'Unable to load PDF',
      });
    }
  };

  const computed = useMemo(() => {
    const rawInvoices = ledger.bills || [];
    const rawPayments = ledger.payments || [];
    const rawOrders = ledger.orders || [];
    const opening = Number(ledger.customer.opening_balance || 0);

    const totalPurchases = rawInvoices.reduce(
      (sum, b) => sum + Number(b.amount ?? b.grand_total ?? 0),
      0
    );
    const totalPaid = rawPayments.reduce((sum, p) => sum + getPaymentAmount(p), 0);
    const outstanding = Math.max(0, opening + totalPurchases - totalPaid);
    const totalBilledWithOpening = Math.max(0, opening + totalPurchases);
    const paidPct =
      totalBilledWithOpening > 0
        ? Math.min(100, Math.round((totalPaid / totalBilledWithOpening) * 100))
        : 100;

    // Sort oldest -> newest for FIFO invoice settlement & interlinking
    const sortedInvoicesAsc = [...rawInvoices].sort(
      (a, b) =>
        parseDateMs(a.invoice_date || a.created_at) -
        parseDateMs(b.invoice_date || b.created_at)
    );
    const sortedPaymentsAsc = [...rawPayments].sort(
      (a, b) =>
        parseDateMs(a.payment_date || a.created_at) -
        parseDateMs(b.payment_date || b.created_at)
    );

    const invoiceMeta = new Map<
      number,
      {
        status: 'Paid' | 'Partial' | 'Overdue' | 'Pending';
        paid: number;
        due: number;
        ageDays: number;
        linkedPaymentRefs: string[];
        linkedOrderRefs: string[];
      }
    >();
    const paymentLinkedInvoices = new Map<number, string[]>();

    // FIFO settlement pool tracking remaining amount on each payment
    let openingRemaining = Math.max(0, opening);
    const paymentPool = sortedPaymentsAsc.map((p) => ({
      id: p.id,
      ref: p.reference_number || `PMT-${p.id}`,
      dateMs: parseDateMs(p.payment_date || p.created_at),
      remaining: getPaymentAmount(p),
    }));

    // Consume opening balance first
    for (const p of paymentPool) {
      if (openingRemaining <= 0) break;
      if (p.remaining <= 0) continue;
      const used = Math.min(openingRemaining, p.remaining);
      openingRemaining -= used;
      p.remaining -= used;
    }

    let bucket0to30 = 0;
    let bucket31to60 = 0;
    let bucket61to90 = 0;
    let bucket90plus = 0;
    let settlementDaysTotal = 0;
    let settlementCount = 0;

    for (const inv of sortedInvoicesAsc) {
      const amt = Number(inv.amount ?? inv.grand_total ?? 0);
      const invDateMs = parseDateMs(inv.invoice_date || inv.created_at);
      const ageDays =
        typeof inv.age_days === 'number'
          ? inv.age_days
          : invDateMs
          ? Math.max(0, Math.floor((Date.now() - invDateMs) / 86_400_000))
          : 0;
      let invDue = amt;
      let invPaid = 0;
      const linkedPaymentRefs: string[] = [];

      for (const p of paymentPool) {
        if (invDue <= 0.01) break;
        if (p.remaining <= 0.01) continue;
        const used = Math.min(invDue, p.remaining);
        invDue -= used;
        invPaid += used;
        p.remaining -= used;
        linkedPaymentRefs.push(p.ref);

        const prev = paymentLinkedInvoices.get(p.id) || [];
        if (!prev.includes(inv.invoice_no)) {
          prev.push(inv.invoice_no);
          paymentLinkedInvoices.set(p.id, prev);
        }

        if (invDue <= 0.01 && invDateMs > 0 && p.dateMs >= invDateMs) {
          settlementDaysTotal += Math.round((p.dateMs - invDateMs) / 86_400_000);
          settlementCount += 1;
        }
      }

      const linkedOrderRefs = rawOrders
        .filter((o) => o.bill_reference && o.bill_reference === inv.invoice_no)
        .map((o) => o.order_number);

      let status: 'Paid' | 'Partial' | 'Overdue' | 'Pending' = 'Pending';
      if (invDue <= 0.01) status = 'Paid';
      else if (invPaid > 0.01) status = 'Partial';
      else if (ageDays > 30) status = 'Overdue';

      if (invDue > 0.01) {
        if (ageDays <= 30) bucket0to30 += invDue;
        else if (ageDays <= 60) bucket31to60 += invDue;
        else if (ageDays <= 90) bucket61to90 += invDue;
        else bucket90plus += invDue;
      }

      invoiceMeta.set(inv.id, {
        status,
        paid: invPaid,
        due: Math.max(0, invDue),
        ageDays,
        linkedPaymentRefs,
        linkedOrderRefs,
      });
    }

    // Period purchase totals
    const now = new Date();
    const curYear = now.getFullYear();
    const curMonth = now.getMonth();
    const curQuarter = Math.floor(curMonth / 3);
    let thisMonth = 0;
    let thisQuarter = 0;
    let thisYear = 0;
    for (const inv of rawInvoices) {
      const ms = parseDateMs(inv.invoice_date || inv.created_at);
      if (!ms) continue;
      const d = new Date(ms);
      const amt = Number(inv.amount ?? inv.grand_total ?? 0);
      if (d.getFullYear() === curYear) {
        thisYear += amt;
        if (Math.floor(d.getMonth() / 3) === curQuarter) thisQuarter += amt;
        if (d.getMonth() === curMonth) thisMonth += amt;
      }
    }

    // Last invoice, last payment & last order
    const lastInvoice = sortedInvoicesAsc[sortedInvoicesAsc.length - 1] || null;
    const lastPayment = sortedPaymentsAsc[sortedPaymentsAsc.length - 1] || null;
    const sortedOrdersAsc = [...rawOrders].sort(
      (a, b) => parseDateMs(a.order_date) - parseDateMs(b.order_date)
    );
    const lastOrder = sortedOrdersAsc[sortedOrdersAsc.length - 1] || null;

    // Averages & cadence
    const avgInvoice = rawInvoices.length > 0 ? totalPurchases / rawInvoices.length : 0;
    const avgPayment = rawPayments.length > 0 ? totalPaid / rawPayments.length : 0;
    let cadenceDays: number | null = null;
    if (sortedInvoicesAsc.length >= 2) {
      let gapSum = 0;
      let gapCount = 0;
      for (let i = 1; i < sortedInvoicesAsc.length; i++) {
        const prev = parseDateMs(sortedInvoicesAsc[i - 1].invoice_date || sortedInvoicesAsc[i - 1].created_at);
        const curr = parseDateMs(sortedInvoicesAsc[i].invoice_date || sortedInvoicesAsc[i].created_at);
        if (prev > 0 && curr >= prev) {
          gapSum += (curr - prev) / 86_400_000;
          gapCount += 1;
        }
      }
      if (gapCount > 0) cadenceDays = Math.round(gapSum / gapCount);
    }
    const avgSettlementDays =
      settlementCount > 0 ? Math.round(settlementDaysTotal / settlementCount) : null;

    // Migrated dynamic credit limit formula from customer-pattern-engine.js
    let creditLimit = Number(ledger.customer.credit_limit) || 0;
    if (creditLimit <= 0) {
      if (avgInvoice > 0) {
        const interval = Math.max(1, cadenceDays ?? 12);
        const settlement = avgSettlementDays ?? 14;
        const pipelineRatio = Math.max(1.0, settlement / interval);
        const multiplier = Math.min(2.5, Math.max(1.5, pipelineRatio * 1.25));
        creditLimit = Math.max(25000, Math.round((avgInvoice * multiplier) / 5000) * 5000);
      } else {
        creditLimit = 50000;
      }
    }
    const buyingPower = Math.max(0, creditLimit - outstanding);
    const limitUsedPct =
      creditLimit > 0 ? Math.min(100, Math.round((outstanding / creditLimit) * 100)) : 0;

    return {
      totalPurchases,
      totalPaid,
      outstanding,
      creditLimit,
      buyingPower,
      limitUsedPct,
      paidPct,
      thisMonth,
      thisQuarter,
      thisYear,
      lastInvoice,
      lastPayment,
      lastOrder,
      avgInvoice,
      avgPayment,
      cadenceDays,
      avgSettlementDays,
      aging: { bucket0to30, bucket31to60, bucket61to90, bucket90plus },
      invoiceMeta,
      paymentLinkedInvoices,
    };
  }, [ledger]);

  const toggleSort = (field: SortField) => {
    if (sortField === field) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortField(field);
      setSortDir(field === 'date' || field === 'amount' ? 'desc' : 'asc');
    }
  };

  const renderSortIcon = (field: SortField) => {
    if (sortField !== field) return <ArrowUpDown className="h-3 w-3 opacity-40" />;
    return sortDir === 'asc' ? (
      <ArrowUp className="h-3 w-3 text-indigo-500" />
    ) : (
      <ArrowDown className="h-3 w-3 text-indigo-500" />
    );
  };

  const filteredRows = useMemo(() => {
    const q = search.trim().toLowerCase();
    const dir = sortDir === 'asc' ? 1 : -1;
    const bounds = getDateBounds(datePreset, customStart, customEnd);
    const inDateRange = (raw?: string | null) => {
      if (bounds.start === null && bounds.end === null) return true;
      const ms = parseDateMs(raw);
      if (!ms) return false;
      if (bounds.start !== null && ms < bounds.start) return false;
      if (bounds.end !== null && ms > bounds.end) return false;
      return true;
    };

    if (tableTab === 'invoices') {
      return [...(ledger.bills || [])]
        .filter((b) => {
          if (!inDateRange(b.invoice_date || b.created_at)) return false;
          if (!q) return true;
          const meta = computed.invoiceMeta.get(b.id);
          return (
            String(b.invoice_no).toLowerCase().includes(q) ||
            String(meta?.status || '').toLowerCase().includes(q) ||
            (meta?.linkedPaymentRefs || []).some((r) => r.toLowerCase().includes(q))
          );
        })
        .sort((a, b) => {
          if (sortField === 'ref') return String(a.invoice_no).localeCompare(String(b.invoice_no)) * dir;
          if (sortField === 'amount') {
            return (Number(a.amount ?? a.grand_total ?? 0) - Number(b.amount ?? b.grand_total ?? 0)) * dir;
          }
          if (sortField === 'status') {
            const sa = computed.invoiceMeta.get(a.id)?.status || '';
            const sb = computed.invoiceMeta.get(b.id)?.status || '';
            return sa.localeCompare(sb) * dir;
          }
          return (
            (parseDateMs(a.invoice_date || a.created_at) -
              parseDateMs(b.invoice_date || b.created_at)) *
            dir
          );
        });
    }

    if (tableTab === 'payments') {
      return [...(ledger.payments || [])]
        .filter((p) => {
          if (!inDateRange(p.payment_date || p.created_at)) return false;
          if (!q) return true;
          const ref = p.reference_number || `PMT-${p.id}`;
          const method = formatPaymentMethod(p.payment_medium, p.type);
          return (
            ref.toLowerCase().includes(q) ||
            method.toLowerCase().includes(q) ||
            (computed.paymentLinkedInvoices.get(p.id) || []).some((r) =>
              r.toLowerCase().includes(q)
            )
          );
        })
        .sort((a, b) => {
          if (sortField === 'ref') {
            return (
              String(a.reference_number || `PMT-${a.id}`).localeCompare(
                String(b.reference_number || `PMT-${b.id}`)
              ) * dir
            );
          }
          if (sortField === 'amount') return (getPaymentAmount(a) - getPaymentAmount(b)) * dir;
          if (sortField === 'status') {
            return (
              formatPaymentMethod(a.payment_medium, a.type).localeCompare(
                formatPaymentMethod(b.payment_medium, b.type)
              ) * dir
            );
          }
          return (
            (parseDateMs(a.payment_date || a.created_at) -
              parseDateMs(b.payment_date || b.created_at)) *
            dir
          );
        });
    }

    return [...(ledger.orders || [])]
      .filter((o) => {
        if (!inDateRange(o.order_date)) return false;
        if (!q) return true;
        return (
          String(o.order_number).toLowerCase().includes(q) ||
          formatOrderStatus(o).label.toLowerCase().includes(q) ||
          String(o.bill_reference || '').toLowerCase().includes(q)
        );
      })
      .sort((a, b) => {
        if (sortField === 'ref') return String(a.order_number).localeCompare(String(b.order_number)) * dir;
        if (sortField === 'amount') return (Number(a.total_amount || 0) - Number(b.total_amount || 0)) * dir;
        if (sortField === 'status') {
          return formatOrderStatus(a).label.localeCompare(formatOrderStatus(b).label) * dir;
        }
        return (parseDateMs(a.order_date) - parseDateMs(b.order_date)) * dir;
      });
  }, [ledger, tableTab, search, datePreset, customStart, customEnd, sortField, sortDir, computed]);

  const jumpToRecord = (tab: TableTab, ref: string) => {
    setTableTab(tab);
    setSearch('');
    setSelectedIds(new Set());
    setHighlightedRef(ref);
    setTimeout(() => {
      const el = document.querySelector(`[data-ref-id="${CSS.escape(ref)}"]`);
      el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }, 80);
    setTimeout(() => setHighlightedRef(null), 2600);
  };

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleSelectAll = () => {
    const allIds = filteredRows.map((r: any) => String(r.id));
    if (allIds.length > 0 && allIds.every((id) => selectedIds.has(id))) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(allIds));
    }
  };

  const handleBatchDownload = async () => {
    const chosenIds = Array.from(selectedIds)
      .map((s) => Number(s))
      .filter((n) => Number.isFinite(n) && n > 0);
    if (chosenIds.length === 0) return;

    if (tableTab === 'orders') {
      openLedgerPdf(`Account Statement — ${ledger.customer.name}`);
      return;
    }

    const body =
      tableTab === 'invoices'
        ? { invoice_ids: chosenIds, payment_ids: [] }
        : { invoice_ids: [], payment_ids: chosenIds };

    await openPdfInModal(
      `Merged ${tableTab === 'invoices' ? 'Invoices' : 'Payments'} (${chosenIds.length})`,
      `/api/portal/ledger/${encodeURIComponent(token)}/merged-pdf`,
      `merged_${tableTab}.pdf`,
      body
    );
  };

  const handleExportCsv = () => {
    const safeName = ledger.customer.name.replace(/\s+/g, '_');
    const sourceRows =
      selectedIds.size > 0
        ? filteredRows.filter((r: any) => selectedIds.has(String(r.id)))
        : filteredRows;

    if (tableTab === 'invoices') {
      const rows = sourceRows.map((b: any) => [
        b.invoice_no,
        formatShortDate(b.invoice_date || b.created_at),
        Number(b.amount ?? b.grand_total ?? 0).toFixed(2),
        computed.invoiceMeta.get(b.id)?.status || 'Pending',
      ]);
      downloadCsv(`invoices_${safeName}.csv`, ['Invoice', 'Date', 'Amount (INR)', 'Status'], rows);
      return;
    }

    if (tableTab === 'payments') {
      const rows = sourceRows.map((p: any) => [
        p.reference_number || `PMT-${p.id}`,
        formatShortDate(p.payment_date || p.created_at),
        formatPaymentMethod(p.payment_medium, p.type),
        getPaymentAmount(p).toFixed(2),
      ]);
      downloadCsv(`payments_${safeName}.csv`, ['Reference', 'Date', 'Method', 'Amount (INR)'], rows);
      return;
    }

    const rows = sourceRows.map((o: any) => [
      o.order_number,
      formatShortDate(o.order_date),
      formatOrderStatus(o).label,
      Number(o.total_amount || 0).toFixed(2),
      o.bill_reference || '',
    ]);
    downloadCsv(
      `orders_${safeName}.csv`,
      ['Order', 'Date', 'Status', 'Amount (INR)', 'Linked Invoice'],
      rows
    );
  };

  const openLedgerPdf = (autoTitle?: string) => {
    openPdfInModal(
      autoTitle || `Account Statement — ${ledger.customer.name}`,
      portalApi.getLedgerPdfUrl(token),
      `statement_${ledger.customer.name.replace(/\s+/g, '_')}.pdf`
    );
  };

  let lastYearSeen = '';
  let lastMonthSeen = '';

  return (
    <div className="space-y-6">
      {/* Primary Squircle Summary Surface */}
      <section className="squircle-surface p-4 sm:p-6 lg:p-8">
        <div className="flex flex-col justify-between gap-5 lg:flex-row lg:items-center lg:gap-6">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="inline-flex items-center rounded-full bg-emerald-500/10 px-2.5 py-1 text-xs font-medium text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300">
                {computed.outstanding <= 0.01
                  ? 'Settled'
                  : computed.aging.bucket90plus > 0
                  ? 'Action Needed'
                  : 'Active Account'}
              </span>
              {ledger.customer.vip_tier && (
                <span className="inline-flex items-center rounded-full bg-indigo-500/10 px-2.5 py-1 text-xs font-medium text-indigo-700 dark:bg-indigo-400/15 dark:text-indigo-300">
                  {ledger.customer.vip_tier} Tier
                </span>
              )}
            </div>
            <p className="mt-3 text-sm text-slate-500 dark:text-slate-400">
              Total Outstanding Due
            </p>
            <h1 className="mt-1 text-3xl font-semibold tracking-tight text-slate-950 dark:text-white sm:text-4xl lg:text-5xl">
              <AnimatedNumber value={computed.outstanding} />
            </h1>
          </div>

          <div className="no-print grid grid-cols-2 gap-2.5 sm:flex sm:flex-wrap sm:items-center sm:gap-3">
            <button
              type="button"
              onClick={() => onGoToPay(computed.outstanding)}
              className="col-span-2 inline-flex items-center justify-center gap-2 rounded-2xl bg-slate-900 px-5 py-3 text-sm font-medium text-white transition hover:bg-slate-800 dark:bg-white dark:text-slate-950 dark:hover:bg-slate-100 sm:col-span-1"
            >
              <span>Pay Balance</span>
              <ArrowUpRight className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={onGoToOrder}
              className="inline-flex items-center justify-center gap-2 rounded-2xl border border-slate-200 bg-white px-4 py-2.5 text-sm font-medium text-slate-900 transition hover:bg-slate-50 dark:border-white/10 dark:bg-white/5 dark:text-white dark:hover:bg-white/10 sm:px-5 sm:py-3"
            >
              <ShoppingBag className="h-4 w-4 shrink-0" />
              <span>Place Order</span>
            </button>
            <button
              type="button"
              onClick={() => openLedgerPdf(`Account Statement — ${ledger.customer.name}`)}
              title="Open the complete consolidated account statement PDF (includes built-in print & download)"
              className="inline-flex items-center justify-center gap-2 rounded-2xl border border-slate-200 bg-white px-4 py-2.5 text-sm font-medium text-slate-700 transition hover:bg-slate-50 dark:border-white/10 dark:bg-white/5 dark:text-slate-200 dark:hover:bg-white/10 sm:py-3"
            >
              <FileText className="h-4 w-4 shrink-0" />
              <span>Statement</span>
            </button>
          </div>
        </div>

        {/* Row 1: Credit Limit / Buying Power, Payment Progress, Due Aging Analysis */}
        <div className="mt-7 grid grid-cols-1 gap-4 lg:grid-cols-3">
          <div className="accent-tile p-4">
            <div className="flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
              <span>Buying Power (Available Limit)</span>
              <span className="tabular-nums font-medium text-slate-700 dark:text-slate-300">
                Limit {formatINR(computed.creditLimit)}
              </span>
            </div>
            <div className="mt-1.5 text-xl font-semibold text-slate-900 dark:text-white">
              <AnimatedNumber value={computed.buyingPower} />
            </div>
            <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-slate-100 dark:bg-white/10">
              <div
                className="h-full rounded-full bg-emerald-500 transition-all duration-300"
                style={{ width: `${Math.max(0, 100 - computed.limitUsedPct)}%` }}
              />
            </div>
            <div className="mt-1.5 flex justify-between text-[11px] text-slate-500 dark:text-slate-400">
              <span>Used: {computed.limitUsedPct}%</span>
              <span>Available: {100 - computed.limitUsedPct}%</span>
            </div>
          </div>

          <div className="accent-tile p-4">
            <div className="flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
              <span>Payment Progress</span>
              <span className="tabular-nums font-medium text-emerald-600 dark:text-emerald-400">
                <AnimatedNumber value={computed.paidPct} format="percent" />
              </span>
            </div>
            <div className="mt-1.5 text-xl font-semibold text-slate-900 dark:text-white">
              {formatINR(computed.totalPaid)}
              <span className="ml-1.5 text-xs font-normal text-slate-400">
                of {formatINR(computed.totalPurchases + Number(ledger.customer.opening_balance || 0))}
              </span>
            </div>
            <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-slate-100 dark:bg-white/10">
              <div
                className="h-full rounded-full bg-indigo-500 transition-all duration-300"
                style={{ width: `${computed.paidPct}%` }}
              />
            </div>
            <div className="mt-1.5 flex justify-between text-[11px] text-slate-500 dark:text-slate-400">
              <span>Total Paid</span>
              <span>Due: {formatINR(computed.outstanding)}</span>
            </div>
          </div>

          <div className="accent-tile p-4">
            <div className="text-xs text-slate-500 dark:text-slate-400">Due Aging Analysis</div>
            <div className="mt-2.5 grid grid-cols-2 gap-x-4 gap-y-1.5 text-xs">
              <div className="flex justify-between">
                <span className="text-slate-500 dark:text-slate-400">0–30d</span>
                <span className="tabular-nums font-medium">{formatINR(computed.aging.bucket0to30)}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500 dark:text-slate-400">31–60d</span>
                <span className="tabular-nums font-medium text-amber-600 dark:text-amber-400">
                  {formatINR(computed.aging.bucket31to60)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500 dark:text-slate-400">61–90d</span>
                <span className="tabular-nums font-medium text-orange-600 dark:text-orange-400">
                  {formatINR(computed.aging.bucket61to90)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500 dark:text-slate-400">90+d</span>
                <span className="tabular-nums font-medium text-rose-600 dark:text-rose-400">
                  {formatINR(computed.aging.bucket90plus)}
                </span>
              </div>
            </div>
          </div>
        </div>

        {/* Row 2: Detailed Account Insights */}
        <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
          <div className="accent-tile p-3.5">
            <div className="text-[11px] text-slate-500 dark:text-slate-400">Last Invoice</div>
            <div className="mt-1 text-sm font-semibold tabular-nums text-slate-900 dark:text-white">
              {computed.lastInvoice
                ? formatINR(Number(computed.lastInvoice.amount ?? computed.lastInvoice.grand_total ?? 0))
                : '—'}
            </div>
            <div className="text-[11px] text-slate-400">
              {computed.lastInvoice
                ? formatShortDate(computed.lastInvoice.invoice_date || computed.lastInvoice.created_at)
                : 'No invoices'}
            </div>
            {computed.lastInvoice && (
              <div className="mt-0.5 text-[10px] font-medium text-indigo-600 dark:text-indigo-400">
                {formatDaysAgo(computed.lastInvoice.invoice_date || computed.lastInvoice.created_at)}
              </div>
            )}
          </div>

          <div className="accent-tile p-3.5">
            <div className="text-[11px] text-slate-500 dark:text-slate-400">Last Payment</div>
            <div className="mt-1 text-sm font-semibold tabular-nums text-emerald-600 dark:text-emerald-400">
              {computed.lastPayment ? formatINR(getPaymentAmount(computed.lastPayment)) : '—'}
            </div>
            <div className="text-[11px] text-slate-400">
              {computed.lastPayment
                ? formatShortDate(computed.lastPayment.payment_date || computed.lastPayment.created_at)
                : 'No payments'}
            </div>
            {computed.lastPayment && (
              <div className="mt-0.5 text-[10px] font-medium text-emerald-600 dark:text-emerald-400">
                {formatDaysAgo(computed.lastPayment.payment_date || computed.lastPayment.created_at)}
              </div>
            )}
          </div>

          <div className="accent-tile p-3.5">
            <div className="text-[11px] text-slate-500 dark:text-slate-400">Last Order</div>
            <div className="mt-1 text-sm font-semibold tabular-nums text-slate-900 dark:text-white">
              {computed.lastOrder ? formatINR(Number(computed.lastOrder.total_amount || 0)) : '—'}
            </div>
            <div className="text-[11px] text-slate-400">
              {computed.lastOrder ? formatShortDate(computed.lastOrder.order_date) : 'No orders'}
            </div>
            {computed.lastOrder && (
              <div className="mt-0.5 text-[10px] font-medium text-indigo-600 dark:text-indigo-400">
                {formatDaysAgo(computed.lastOrder.order_date)}
              </div>
            )}
          </div>

          <div className="accent-tile p-3.5">
            <div className="text-[11px] text-slate-500 dark:text-slate-400">Avg Invoice</div>
            <div className="mt-1 text-sm font-semibold tabular-nums text-slate-900 dark:text-white">
              {formatINR(computed.avgInvoice)}
            </div>
            <div className="text-[11px] text-slate-400">
              Cadence: {computed.cadenceDays !== null ? `~${computed.cadenceDays}d` : '—'}
            </div>
          </div>

          <div className="accent-tile p-3.5">
            <div className="text-[11px] text-slate-500 dark:text-slate-400">Avg Payment</div>
            <div className="mt-1 text-sm font-semibold tabular-nums text-slate-900 dark:text-white">
              {formatINR(computed.avgPayment)}
            </div>
            <div className="text-[11px] text-slate-400">
              Settlement: {computed.avgSettlementDays !== null ? `~${computed.avgSettlementDays}d` : '—'}
            </div>
          </div>

          <div className="accent-tile col-span-2 p-3.5 sm:col-span-3 lg:col-span-1">
            <div className="text-[11px] text-slate-500 dark:text-slate-400">Purchases Period</div>
            <div className="mt-1 space-y-0.5 text-[11px]">
              <div className="flex justify-between">
                <span className="text-slate-400">Month</span>
                <span className="tabular-nums font-medium">{formatINR(computed.thisMonth)}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400">Quarter</span>
                <span className="tabular-nums font-medium">{formatINR(computed.thisQuarter)}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-400">Year</span>
                <span className="tabular-nums font-medium">{formatINR(computed.thisYear)}</span>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* Transactions Squircle Surface */}
      <section className="squircle-surface overflow-hidden">
        <div className="flex flex-col justify-between gap-3 border-b border-slate-200/70 px-4 py-3.5 dark:border-white/10 sm:px-6 sm:py-4 lg:flex-row lg:items-center">
          <div className="max-w-full overflow-x-auto pb-0.5 lg:pb-0">
            <AnimatedSegmentedSlider
              value={tableTab}
              onChange={(next) => {
                setTableTab(next);
                setSelectedIds(new Set());
                setExpandedRowKey(null);
              }}
              options={[
                { id: 'invoices', label: `Invoices (${ledger.bills.length})` },
                { id: 'payments', label: `Payments (${ledger.payments.length})` },
                { id: 'orders', label: `Orders (${ledger.orders.length})` },
              ]}
            />
          </div>

          <div className="no-print flex flex-wrap items-center gap-2">
            <div className="relative flex items-center gap-1.5">
              <Calendar className="pointer-events-none h-3.5 w-3.5 text-slate-400" />
              <select
                value={datePreset}
                onChange={(e) => {
                  setDatePreset(e.target.value as DateRangePreset);
                  setSelectedIds(new Set());
                }}
                aria-label="Filter by date range"
                className="rounded-full border border-slate-200 bg-transparent px-3 py-1.5 text-xs font-medium text-slate-700 outline-none transition focus:border-indigo-500 dark:border-white/10 dark:bg-slate-900 dark:text-slate-200"
              >
                <option value="all">All Time</option>
                <option value="this_month">This Month</option>
                <option value="last_month">Last Month</option>
                <option value="this_quarter">This Quarter</option>
                <option value="last_quarter">Last Quarter</option>
                <option value="this_year">This Year</option>
                <option value="last_year">Last Year</option>
                <option value="custom">Custom Range</option>
              </select>
            </div>

            {datePreset === 'custom' && (
              <div className="flex flex-wrap items-center gap-1.5 text-xs">
                <input
                  type="date"
                  value={customStart}
                  onChange={(e) => setCustomStart(e.target.value)}
                  className="rounded-full border border-slate-200 bg-transparent px-2.5 py-1 text-xs outline-none dark:border-white/10"
                />
                <span className="text-slate-400">to</span>
                <input
                  type="date"
                  value={customEnd}
                  onChange={(e) => setCustomEnd(e.target.value)}
                  className="rounded-full border border-slate-200 bg-transparent px-2.5 py-1 text-xs outline-none dark:border-white/10"
                />
              </div>
            )}

            <div className="relative min-w-[140px] flex-1 sm:flex-none">
              <Search className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search reference..."
                className="w-full rounded-full border border-slate-200 bg-transparent py-1.5 pr-3 pl-8 text-xs outline-none transition focus:border-indigo-500 dark:border-white/10 sm:w-40"
              />
            </div>

            <button
              type="button"
              onClick={handleExportCsv}
              title={
                selectedIds.size > 0
                  ? `Export the ${selectedIds.size} selected ${tableTab} rows to CSV`
                  : `Export all shown ${tableTab} rows to CSV`
              }
              className="inline-flex items-center gap-1.5 rounded-full border border-slate-200 px-3 py-1.5 text-xs font-medium text-slate-600 transition hover:bg-slate-50 dark:border-white/10 dark:text-slate-300 dark:hover:bg-white/5"
            >
              <Download className="h-3.5 w-3.5" />
              <span>
                {selectedIds.size > 0
                  ? `Export Selected (${selectedIds.size})`
                  : `Export CSV`}
              </span>
            </button>
          </div>
        </div>

        {/* Batch selection bar */}
        {selectedIds.size > 0 && (
          <div className="no-print flex items-center justify-between border-b border-indigo-500/20 bg-indigo-500/5 px-6 py-2.5 text-xs">
            <span className="font-medium text-indigo-700 dark:text-indigo-300">
              {selectedIds.size} selected
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={handleBatchDownload}
                className="inline-flex items-center gap-1.5 rounded-full bg-indigo-600 px-3 py-1 font-medium text-white hover:bg-indigo-700"
              >
                <Download className="h-3 w-3" />
                <span>View Merged PDF</span>
              </button>
              <button
                type="button"
                onClick={() => setSelectedIds(new Set())}
                className="rounded-full px-2.5 py-1 text-slate-500 hover:text-slate-900 dark:hover:text-white"
              >
                Clear
              </button>
            </div>
          </div>
        )}

        <div key={tableTab} className="animate-content-in overflow-x-auto">
          <table className="w-full min-w-[600px] text-left text-sm">
            <thead>
              <tr className="border-b border-slate-200/60 text-xs font-medium text-slate-500 dark:border-white/10 dark:text-slate-400">
                <th className="w-10 px-4 py-3.5">
                  <input
                    type="checkbox"
                    aria-label="Select all"
                    checked={
                      filteredRows.length > 0 &&
                      filteredRows.every((r: any) => selectedIds.has(String(r.id)))
                    }
                    onChange={toggleSelectAll}
                    className="h-3.5 w-3.5 rounded border-slate-300"
                  />
                </th>
                <th className="px-4 py-3.5">
                  <button
                    type="button"
                    onClick={() => toggleSort('ref')}
                    className="inline-flex items-center gap-1 hover:text-slate-900 dark:hover:text-white"
                  >
                    Reference {renderSortIcon('ref')}
                  </button>
                </th>
                <th className="px-4 py-3.5">
                  <button
                    type="button"
                    onClick={() => toggleSort('date')}
                    className="inline-flex items-center gap-1 hover:text-slate-900 dark:hover:text-white"
                  >
                    Date {renderSortIcon('date')}
                  </button>
                </th>
                <th className="px-4 py-3.5">
                  <button
                    type="button"
                    onClick={() => toggleSort('status')}
                    className="inline-flex items-center gap-1 hover:text-slate-900 dark:hover:text-white"
                  >
                    Status {renderSortIcon('status')}
                  </button>
                </th>
                <th className="px-4 py-3.5 text-right">
                  <button
                    type="button"
                    onClick={() => toggleSort('amount')}
                    className="inline-flex items-center gap-1 hover:text-slate-900 dark:hover:text-white"
                  >
                    Amount {renderSortIcon('amount')}
                  </button>
                </th>
                <th className="no-print w-[148px] px-4 py-3.5 text-right">
                  <div className="inline-grid grid-cols-[72px_56px] gap-2 text-center">
                    <span>View</span>
                    <span>{tableTab === 'invoices' ? 'Pay' : ''}</span>
                  </div>
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200/60 dark:divide-white/5">
              {filteredRows.length === 0 ? (
                <tr>
                  <td colSpan={6} className="px-6 py-10 text-center text-sm text-slate-400">
                    No matching records found.
                  </td>
                </tr>
              ) : (
                filteredRows.map((row: any) => {
                  const rawDate =
                    tableTab === 'invoices'
                      ? row.invoice_date || row.created_at
                      : tableTab === 'payments'
                      ? row.payment_date || row.created_at
                      : row.order_date;
                  const { year, monthKey, monthLabel } = formatYearMonth(rawDate);
                  const showYear = sortField === 'date' && year !== lastYearSeen;
                  const showMonth = sortField === 'date' && monthKey !== lastMonthSeen;
                  if (sortField === 'date') {
                    lastYearSeen = year;
                    lastMonthSeen = monthKey;
                  }

                  const idStr = String(row.id);
                  const isChecked = selectedIds.has(idStr);

                  const breakRows = (
                    <>
                      {showYear && (
                        <tr className="bg-slate-100/80 dark:bg-white/[0.06]">
                          <td
                            colSpan={6}
                            className="px-6 py-1.5 text-[11px] font-bold tracking-wider text-slate-600 uppercase dark:text-slate-300"
                          >
                            {year}
                          </td>
                        </tr>
                      )}
                      {showMonth && (
                        <tr className="bg-slate-50/70 dark:bg-white/[0.025]">
                          <td
                            colSpan={6}
                            className="px-6 py-1 text-[11px] font-medium text-slate-500 dark:text-slate-400"
                          >
                            {monthLabel}
                          </td>
                        </tr>
                      )}
                    </>
                  );

                  if (tableTab === 'invoices') {
                    const amt = Number(row.amount ?? row.grand_total ?? 0);
                    const meta = computed.invoiceMeta.get(row.id);
                    const status = meta?.status || 'Pending';
                    const isHighlighted = highlightedRef === row.invoice_no;
                    const rowKey = `inv-${row.id}`;
                    const isExpanded = expandedRowKey === rowKey;
                    const pdfUrl = portalApi.getInvoicePdfUrl(token, row.id);
                    const statusCls =
                      status === 'Paid'
                        ? 'bg-emerald-500/10 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300'
                        : status === 'Partial'
                        ? 'bg-sky-500/10 text-sky-700 dark:bg-sky-400/15 dark:text-sky-300'
                        : status === 'Overdue'
                        ? 'bg-rose-500/10 text-rose-700 dark:bg-rose-400/15 dark:text-rose-300'
                        : 'bg-amber-500/10 text-amber-700 dark:bg-amber-400/15 dark:text-amber-300';

                    return (
                      <React.Fragment key={rowKey}>
                        {breakRows}
                        <tr
                          data-ref-id={row.invoice_no}
                          onClick={() => toggleExpand(rowKey)}
                          className={`cursor-pointer transition hover:bg-slate-50/70 dark:hover:bg-white/[0.02] ${
                            isHighlighted ? 'bg-indigo-500/10 ring-1 ring-indigo-500/40' : ''
                          }`}
                        >
                          <td className="px-4 py-4" onClick={(e) => e.stopPropagation()}>
                            <input
                              type="checkbox"
                              checked={isChecked}
                              onChange={() => toggleSelect(idStr)}
                              className="h-3.5 w-3.5 rounded border-slate-300"
                            />
                          </td>
                          <td className="px-4 py-4">
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => toggleExpand(rowKey)}
                                aria-label="Toggle invoice details"
                                className="rounded p-0.5 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 dark:hover:bg-white/10 dark:hover:text-white"
                              >
                                {isExpanded ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
                              </button>
                              <button
                                type="button"
                                onClick={() => toggleExpand(rowKey)}
                                className="font-mono-code text-xs font-medium text-slate-900 hover:text-indigo-600 dark:text-white dark:hover:text-indigo-300"
                              >
                                {row.invoice_no}
                              </button>
                            </div>
                            {(meta?.linkedPaymentRefs.length || meta?.linkedOrderRefs.length) ? (
                              <div className="mt-1 ml-6 flex flex-wrap gap-1">
                                {meta?.linkedPaymentRefs.map((ref) => (
                                  <button
                                    key={ref}
                                    type="button"
                                    onClick={() => jumpToRecord('payments', ref)}
                                    className="rounded bg-emerald-500/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-700 hover:bg-emerald-500/20 dark:text-emerald-300"
                                  >
                                    Pay: {ref}
                                  </button>
                                ))}
                                {meta?.linkedOrderRefs.map((ref) => (
                                  <button
                                    key={ref}
                                    type="button"
                                    onClick={() => jumpToRecord('orders', ref)}
                                    className="rounded bg-indigo-500/10 px-1.5 py-0.5 text-[10px] font-medium text-indigo-700 hover:bg-indigo-500/20 dark:text-indigo-300"
                                  >
                                    Order: {ref}
                                  </button>
                                ))}
                              </div>
                            ) : null}
                          </td>
                          <td className="tabular-nums px-4 py-4 text-xs text-slate-500 dark:text-slate-400">
                            {formatShortDate(rawDate)}
                          </td>
                          <td className="px-4 py-4">
                            <span className={`inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ${statusCls}`}>
                              {status}
                            </span>
                          </td>
                          <td className="tabular-nums px-4 py-4 text-right font-medium text-slate-900 dark:text-white">
                            {formatINR(amt)}
                            {status === 'Partial' && meta && (
                              <div className="text-[10px] font-normal text-amber-600 dark:text-amber-400">
                                Due {formatINR(meta.due)}
                              </div>
                            )}
                          </td>
                          <td className="no-print w-[148px] px-4 py-4 text-right" onClick={(e) => e.stopPropagation()}>
                            <div className="inline-grid grid-cols-[72px_56px] items-center gap-2">
                              <button
                                type="button"
                                onClick={() =>
                                  openPdfInModal(
                                    tableTab === 'invoices'
                                      ? `Invoice ${row.invoice_no}`
                                      : `${formatPaymentMethod(row.payment_medium, row.type)} — ${row.reference_number || `PMT-${row.id}`}`,
                                    pdfUrl,
                                    tableTab === 'invoices'
                                      ? `Invoice_${row.invoice_no}.pdf`
                                      : `Receipt_${row.reference_number || `PMT-${row.id}`}.pdf`
                                  )
                                }
                                className="inline-flex h-7 w-[72px] items-center justify-center gap-1 rounded-full border border-slate-200 text-xs font-medium text-slate-600 hover:bg-slate-50 dark:border-white/10 dark:text-slate-300"
                              >
                                <Eye className="h-3 w-3" />
                                <span>View</span>
                              </button>
                              <div className="flex w-[56px] justify-center">
                                {status !== 'Paid' && (
                                  <button
                                    type="button"
                                    onClick={() => onGoToPay(meta?.due ?? amt)}
                                    className="h-7 w-[56px] rounded-full bg-indigo-500/10 text-xs font-medium text-indigo-600 transition hover:bg-indigo-500/20 dark:bg-indigo-400/15 dark:text-indigo-300"
                                  >
                                    Pay
                                  </button>
                                )}
                              </div>
                            </div>
                          </td>
                        </tr>
                        {isExpanded && (
                          <tr className="bg-slate-50/80 dark:bg-white/[0.02]">
                            <td colSpan={6} className="px-6 py-4">
                              <div className="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
                                <div className="grid flex-1 grid-cols-2 gap-3 text-xs sm:grid-cols-4">
                                  <div>
                                    <div className="text-[10px] text-slate-400">Subtotal</div>
                                    <div className="tabular-nums font-medium">{formatINR(Number(row.total_amount ?? amt))}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Discount</div>
                                    <div className="tabular-nums font-medium">{formatINR(Number(row.total_discount ?? 0))}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">GST</div>
                                    <div className="tabular-nums font-medium">{formatINR(Number(row.total_gst ?? 0))}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Balance Due</div>
                                    <div className="tabular-nums font-semibold text-amber-600 dark:text-amber-400">{formatINR(meta?.due ?? amt)}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Amount Paid</div>
                                    <div className="tabular-nums font-medium text-emerald-600 dark:text-emerald-400">{formatINR(meta?.paid ?? 0)}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Age</div>
                                    <div className="tabular-nums font-medium">{meta?.ageDays ?? 0} days</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Due Date</div>
                                    <div className="font-medium">{row.due_date ? formatShortDate(row.due_date) : '—'}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Items</div>
                                    <div className="font-medium">{Array.isArray(row.items) ? row.items.length : 0} lines</div>
                                  </div>
                                </div>
                                <FrostedPdfThumbnail
                                  pdfUrl={pdfUrl}
                                  title={`Preview ${row.invoice_no}`}
                                  label="View PDF"
                                  accent="indigo"
                                  onClick={() =>
                                    openPdfInModal(
                                      `Invoice ${row.invoice_no}`,
                                      pdfUrl,
                                      `Invoice_${row.invoice_no}.pdf`
                                    )
                                  }
                                />
                              </div>
                              {/* Related Payments & Orders */}
                              <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
                                <div className="rounded-xl border border-slate-200/70 bg-white/70 p-3 dark:border-white/10 dark:bg-white/[0.03]">
                                  <div className="mb-2 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
                                    Related Payments ({meta?.linkedPaymentRefs.length || 0})
                                  </div>
                                  {meta?.linkedPaymentRefs.length ? (
                                    <div className="space-y-1.5">
                                      {meta.linkedPaymentRefs.map((ref) => {
                                        const p = (ledger.payments || []).find(
                                          (x) => (x.reference_number || `PMT-${x.id}`) === ref
                                        );
                                        return (
                                          <button
                                            key={ref}
                                            type="button"
                                            onClick={() => jumpToRecord('payments', ref)}
                                            className="flex w-full items-center justify-between rounded-lg bg-emerald-500/10 px-2.5 py-1.5 text-left text-xs transition hover:bg-emerald-500/20"
                                          >
                                            <div>
                                              <div className="font-mono-code font-medium text-emerald-800 dark:text-emerald-300">
                                                {ref}
                                              </div>
                                              {p && (
                                                <div className="text-[10px] text-emerald-700/80 dark:text-emerald-300/70">
                                                  {formatPaymentMethod(p.payment_medium, p.type)} · {formatShortDate(p.payment_date || p.created_at)}
                                                </div>
                                              )}
                                            </div>
                                            {p && (
                                              <span className="tabular-nums font-semibold text-emerald-700 dark:text-emerald-300">
                                                {formatINR(getPaymentAmount(p))}
                                              </span>
                                            )}
                                          </button>
                                        );
                                      })}
                                    </div>
                                  ) : (
                                    <div className="text-xs text-slate-400">No payments allocated yet.</div>
                                  )}
                                </div>
                                <div className="rounded-xl border border-slate-200/70 bg-white/70 p-3 dark:border-white/10 dark:bg-white/[0.03]">
                                  <div className="mb-2 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
                                    Related Orders ({meta?.linkedOrderRefs.length || 0})
                                  </div>
                                  {meta?.linkedOrderRefs.length ? (
                                    <div className="space-y-1.5">
                                      {meta.linkedOrderRefs.map((ref) => {
                                        const o = (ledger.orders || []).find((x) => x.order_number === ref);
                                        return (
                                          <button
                                            key={ref}
                                            type="button"
                                            onClick={() => (o ? setOrderModal(o) : jumpToRecord('orders', ref))}
                                            className="flex w-full items-center justify-between rounded-lg bg-indigo-500/10 px-2.5 py-1.5 text-left text-xs transition hover:bg-indigo-500/20"
                                          >
                                            <div>
                                              <div className="font-mono-code font-medium text-indigo-800 dark:text-indigo-300">
                                                {ref}
                                              </div>
                                              {o && (
                                                <div className="text-[10px] text-indigo-700/80 dark:text-indigo-300/70">
                                                  {formatOrderStatus(o).label} · {formatShortDate(o.order_date)}
                                                </div>
                                              )}
                                            </div>
                                            {o && (
                                              <span className="tabular-nums font-semibold text-indigo-700 dark:text-indigo-300">
                                                {formatINR(Number(o.total_amount || 0))}
                                              </span>
                                            )}
                                          </button>
                                        );
                                      })}
                                    </div>
                                  ) : (
                                    <div className="text-xs text-slate-400">No linked orders.</div>
                                  )}
                                </div>
                              </div>
                            </td>
                          </tr>
                        )}
                      </React.Fragment>
                    );
                  }

                  if (tableTab === 'payments') {
                    const ref = row.reference_number || `PMT-${row.id}`;
                    const amt = getPaymentAmount(row);
                    const methodLabel = formatPaymentMethod(row.payment_medium, row.type);
                    const isCredit = String(row.type || '').toUpperCase() === 'CREDIT_NOTE';
                    const linkedInvs = computed.paymentLinkedInvoices.get(row.id) || [];
                    const isHighlighted = highlightedRef === ref;
                    const rowKey = `pmt-${row.id}`;
                    const isExpanded = expandedRowKey === rowKey;
                    const pdfUrl = portalApi.getPaymentPdfUrl(token, row.id);

                    return (
                      <React.Fragment key={rowKey}>
                        {breakRows}
                        <tr
                          data-ref-id={ref}
                          onClick={() => toggleExpand(rowKey)}
                          className={`cursor-pointer transition hover:bg-slate-50/70 dark:hover:bg-white/[0.02] ${
                            isHighlighted ? 'bg-indigo-500/10 ring-1 ring-indigo-500/40' : ''
                          }`}
                        >
                          <td className="px-4 py-4" onClick={(e) => e.stopPropagation()}>
                            <input
                              type="checkbox"
                              checked={isChecked}
                              onChange={() => toggleSelect(idStr)}
                              className="h-3.5 w-3.5 rounded border-slate-300"
                            />
                          </td>
                          <td className="px-4 py-4">
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => toggleExpand(rowKey)}
                                aria-label="Toggle payment details"
                                className="rounded p-0.5 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 dark:hover:bg-white/10 dark:hover:text-white"
                              >
                                {isExpanded ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
                              </button>
                              <button
                                type="button"
                                onClick={() => toggleExpand(rowKey)}
                                className="font-mono-code text-xs font-medium text-slate-900 hover:text-indigo-600 dark:text-white dark:hover:text-indigo-300"
                              >
                                {ref}
                              </button>
                            </div>
                            {linkedInvs.length > 0 && (
                              <div className="mt-1 ml-6 flex flex-wrap gap-1">
                                {linkedInvs.map((invNo) => (
                                  <button
                                    key={invNo}
                                    type="button"
                                    onClick={() => jumpToRecord('invoices', invNo)}
                                    className="rounded bg-indigo-500/10 px-1.5 py-0.5 text-[10px] font-medium text-indigo-700 hover:bg-indigo-500/20 dark:text-indigo-300"
                                  >
                                    Invoice: {invNo}
                                  </button>
                                ))}
                              </div>
                            )}
                          </td>
                          <td className="tabular-nums px-4 py-4 text-xs text-slate-500 dark:text-slate-400">
                            {formatShortDate(rawDate)}
                          </td>
                          <td className="px-4 py-4">
                            <span
                              className={`inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ${
                                isCredit
                                  ? 'bg-purple-500/10 text-purple-700 dark:bg-purple-400/15 dark:text-purple-300'
                                  : 'bg-emerald-500/10 text-emerald-700 dark:bg-emerald-400/15 dark:text-emerald-300'
                              }`}
                            >
                              {methodLabel}
                            </span>
                          </td>
                          <td className="tabular-nums px-4 py-4 text-right font-medium text-emerald-600 dark:text-emerald-400">
                            −{formatINR(amt)}
                          </td>
                          <td className="no-print w-[148px] px-4 py-4 text-right" onClick={(e) => e.stopPropagation()}>
                            <div className="inline-grid grid-cols-[72px_56px] items-center gap-2">
                              <button
                                type="button"
                                onClick={() =>
                                  openPdfInModal(
                                    tableTab === 'invoices'
                                      ? `Invoice ${row.invoice_no}`
                                      : `${formatPaymentMethod(row.payment_medium, row.type)} — ${row.reference_number || `PMT-${row.id}`}`,
                                    pdfUrl,
                                    tableTab === 'invoices'
                                      ? `Invoice_${row.invoice_no}.pdf`
                                      : `Receipt_${row.reference_number || `PMT-${row.id}`}.pdf`
                                  )
                                }
                                className="inline-flex h-7 w-[72px] items-center justify-center gap-1 rounded-full border border-slate-200 text-xs font-medium text-slate-600 hover:bg-slate-50 dark:border-white/10 dark:text-slate-300"
                              >
                                <Eye className="h-3 w-3" />
                                <span>View</span>
                              </button>
                              <div className="w-[56px]" />
                            </div>
                          </td>
                        </tr>
                        {isExpanded && (
                          <tr className="bg-slate-50/80 dark:bg-white/[0.02]">
                            <td colSpan={6} className="px-6 py-4">
                              <div className="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
                                <div className="grid flex-1 grid-cols-2 gap-3 text-xs sm:grid-cols-3">
                                  <div>
                                    <div className="text-[10px] text-slate-400">Method / Type</div>
                                    <div className="font-medium">{methodLabel}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Reference</div>
                                    <div className="font-mono-code font-medium">{ref}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Date</div>
                                    <div className="font-medium">{formatShortDate(rawDate)}</div>
                                  </div>
                                  <div>
                                    <div className="text-[10px] text-slate-400">Amount</div>
                                    <div className="tabular-nums font-semibold text-emerald-600 dark:text-emerald-400">{formatINR(amt)}</div>
                                  </div>
                                  <div className="col-span-2">
                                    <div className="text-[10px] text-slate-400">Notes / Reason</div>
                                    <div className="font-medium">{row.notes || row.reason || 'Recorded payment receipt'}</div>
                                  </div>
                                </div>
                                <FrostedPdfThumbnail
                                  pdfUrl={pdfUrl}
                                  title={`Preview ${ref}`}
                                  label="View Receipt"
                                  accent="emerald"
                                  onClick={() =>
                                    openPdfInModal(
                                      `${methodLabel} — ${ref}`,
                                      pdfUrl,
                                      `Receipt_${ref}.pdf`
                                    )
                                  }
                                />
                              </div>
                              {/* Related Invoices */}
                              <div className="mt-4 rounded-xl border border-slate-200/70 bg-white/70 p-3 dark:border-white/10 dark:bg-white/[0.03]">
                                <div className="mb-2 text-[10px] font-semibold tracking-wider text-slate-500 uppercase">
                                  Related Invoices ({linkedInvs.length})
                                </div>
                                {linkedInvs.length > 0 ? (
                                  <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                                    {linkedInvs.map((invNo) => {
                                      const inv = (ledger.bills || []).find((b) => b.invoice_no === invNo);
                                      const metaInv = inv ? computed.invoiceMeta.get(inv.id) : null;
                                      return (
                                        <button
                                          key={invNo}
                                          type="button"
                                          onClick={() => jumpToRecord('invoices', invNo)}
                                          className="flex items-center justify-between rounded-lg bg-indigo-500/10 px-2.5 py-1.5 text-left text-xs transition hover:bg-indigo-500/20"
                                        >
                                          <div>
                                            <div className="font-mono-code font-medium text-indigo-800 dark:text-indigo-300">
                                              {invNo}
                                            </div>
                                            {inv && (
                                              <div className="text-[10px] text-indigo-700/80 dark:text-indigo-300/70">
                                                {metaInv?.status || 'Pending'} · {formatShortDate(inv.invoice_date || inv.created_at)}
                                              </div>
                                            )}
                                          </div>
                                          {inv && (
                                            <span className="tabular-nums font-semibold text-indigo-700 dark:text-indigo-300">
                                              {formatINR(Number(inv.amount ?? inv.grand_total ?? 0))}
                                            </span>
                                          )}
                                        </button>
                                      );
                                    })}
                                  </div>
                                ) : (
                                  <div className="text-xs text-slate-400">Applied to opening balance / account credit.</div>
                                )}
                              </div>
                            </td>
                          </tr>
                        )}
                      </React.Fragment>
                    );
                  }

                  const orderStatus = formatOrderStatus(row);
                  const isHighlighted = highlightedRef === row.order_number;
                  const rowKey = `ord-${row.id}`;
                  const isExpanded = expandedRowKey === rowKey;
                  return (
                    <React.Fragment key={rowKey}>
                      {breakRows}
                      <tr
                        data-ref-id={row.order_number}
                        onClick={() => toggleExpand(rowKey)}
                        className={`cursor-pointer transition hover:bg-slate-50/70 dark:hover:bg-white/[0.02] ${
                          isHighlighted ? 'bg-indigo-500/10 ring-1 ring-indigo-500/40' : ''
                        }`}
                      >
                        <td className="px-4 py-4" onClick={(e) => e.stopPropagation()}>
                          <input
                            type="checkbox"
                            checked={isChecked}
                            onChange={() => toggleSelect(idStr)}
                            className="h-3.5 w-3.5 rounded border-slate-300"
                          />
                        </td>
                        <td className="px-4 py-4">
                          <div className="flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() => toggleExpand(rowKey)}
                              aria-label="Toggle order details"
                              className="rounded p-0.5 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 dark:hover:bg-white/10 dark:hover:text-white"
                            >
                              {isExpanded ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
                            </button>
                            <button
                              type="button"
                              onClick={() => toggleExpand(rowKey)}
                              className="font-mono-code text-xs font-medium text-slate-900 hover:text-indigo-600 dark:text-white dark:hover:text-indigo-300"
                            >
                              {row.order_number}
                            </button>
                          </div>
                          {row.bill_reference && (
                            <div className="mt-1 ml-6">
                              <button
                                type="button"
                                onClick={() => jumpToRecord('invoices', row.bill_reference)}
                                className="rounded bg-indigo-500/10 px-1.5 py-0.5 text-[10px] font-medium text-indigo-700 hover:bg-indigo-500/20 dark:text-indigo-300"
                              >
                                Invoice: {row.bill_reference}
                              </button>
                            </div>
                          )}
                        </td>
                        <td className="tabular-nums px-4 py-4 text-xs text-slate-500 dark:text-slate-400">
                          {formatShortDate(rawDate)}
                        </td>
                        <td className="px-4 py-4">
                          <span className={`inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ${orderStatus.cls}`}>
                            {orderStatus.label}
                          </span>
                        </td>
                        <td className="tabular-nums px-4 py-4 text-right font-medium text-slate-900 dark:text-white">
                          {formatINR(row.total_amount)}
                        </td>
                        <td className="no-print w-[148px] px-4 py-4 text-right" onClick={(e) => e.stopPropagation()}>
                          <div className="inline-grid grid-cols-[72px_56px] items-center gap-2">
                            <button
                              type="button"
                              onClick={() => setOrderModal(row)}
                              className="inline-flex h-7 w-[72px] items-center justify-center gap-1 rounded-full border border-slate-200 text-xs font-medium text-slate-600 hover:bg-slate-50 dark:border-white/10 dark:text-slate-300"
                            >
                              <Eye className="h-3 w-3" />
                              <span>View</span>
                            </button>
                            <div className="w-[56px]" />
                          </div>
                        </td>
                      </tr>
                      {isExpanded && (
                        <tr className="bg-slate-50/80 dark:bg-white/[0.02]">
                          <td colSpan={6} className="px-6 py-4">
                            <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                              <div className="grid flex-1 grid-cols-2 gap-3 text-xs sm:grid-cols-4">
                                <div>
                                  <div className="text-[10px] text-slate-400">Status</div>
                                  <div className="font-medium">{orderStatus.label}</div>
                                </div>
                                <div>
                                  <div className="text-[10px] text-slate-400">Order Date</div>
                                  <div className="font-medium">{formatShortDate(rawDate)}</div>
                                </div>
                                <div>
                                  <div className="text-[10px] text-slate-400">Items</div>
                                  <div className="font-medium">{row.item_count || row.items?.length || 0} items</div>
                                </div>
                                <div>
                                  <div className="text-[10px] text-slate-400">Linked Invoice</div>
                                  <div className="font-medium">{row.bill_reference || 'Not billed yet'}</div>
                                </div>
                              </div>
                              <button
                                type="button"
                                onClick={() => setOrderModal(row)}
                                className="inline-flex items-center gap-1.5 rounded-full bg-indigo-600 px-4 py-2 text-xs font-medium text-white shadow-sm hover:bg-indigo-700"
                              >
                                <Package className="h-3.5 w-3.5" />
                                <span>Order Details</span>
                              </button>
                            </div>
                          </td>
                        </tr>
                      )}
                    </React.Fragment>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </section>

      {/* Order Details Modal (portaled to body so transform parents don't trap fixed/z-index) */}
      {orderModal && createPortal(
        <div
          className="fixed inset-0 z-[100] flex items-center justify-center bg-black/60 p-2 backdrop-blur-sm sm:p-4"
          onClick={() => setOrderModal(null)}
        >
          <div
            className="w-full max-w-2xl overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-white/10 dark:bg-slate-950 sm:rounded-3xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between gap-2 border-b border-slate-200 px-4 py-3.5 dark:border-white/10 sm:px-6 sm:py-4">
              <div>
                <div className="font-mono-code text-sm font-semibold text-slate-900 dark:text-white">
                  {orderModal.order_number}
                </div>
                <div className="text-xs text-slate-500 dark:text-slate-400">
                  Placed {formatShortDate(orderModal.order_date)}
                </div>
              </div>
              <div className="flex items-center gap-2">
                <span className={`inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ${formatOrderStatus(orderModal).cls}`}>
                  {formatOrderStatus(orderModal).label}
                </span>
                <button
                  type="button"
                  onClick={() => setOrderModal(null)}
                  aria-label="Close order details"
                  className="rounded-full p-1.5 text-slate-500 hover:bg-slate-100 dark:hover:bg-white/10"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>
            <div className="max-h-[75vh] space-y-4 overflow-y-auto p-6">
              {/* Order Timeline */}
              <div className="grid grid-cols-3 gap-2.5 text-xs">
                <div className="accent-tile p-3">
                  <div className="text-[10px] font-medium text-slate-400 uppercase">Ordered</div>
                  <div className="mt-1 font-semibold text-slate-900 dark:text-white">
                    {orderModal.order_date ? formatShortDate(orderModal.order_date) : '—'}
                  </div>
                </div>
                <div className="accent-tile p-3">
                  <div className="text-[10px] font-medium text-slate-400 uppercase">Processed / QC</div>
                  <div className="mt-1 font-semibold text-slate-900 dark:text-white">
                    {orderModal.qc_date ? formatShortDate(orderModal.qc_date) : 'Pending'}
                  </div>
                </div>
                <div className="accent-tile p-3">
                  <div className="text-[10px] font-medium text-slate-400 uppercase">Delivered</div>
                  <div className="mt-1 font-semibold text-emerald-600 dark:text-emerald-400">
                    {orderModal.delivery_date ? formatShortDate(orderModal.delivery_date) : 'Pending'}
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3 text-xs sm:grid-cols-3">
                <div className="accent-tile p-3">
                  <div className="text-[10px] text-slate-400">Order Total</div>
                  <div className="mt-1 text-base font-semibold tabular-nums text-slate-900 dark:text-white">
                    {formatINR(Number(orderModal.total_amount || 0))}
                  </div>
                </div>
                <div className="accent-tile p-3">
                  <div className="text-[10px] text-slate-400">Total Items</div>
                  <div className="mt-1 text-base font-semibold tabular-nums text-slate-900 dark:text-white">
                    {orderModal.item_count || orderModal.items?.length || 0}
                  </div>
                </div>
                <div className="accent-tile col-span-2 p-3 sm:col-span-1">
                  <div className="text-[10px] text-slate-400">Linked Invoice</div>
                  {orderModal.bill_reference ? (
                    <button
                      type="button"
                      onClick={() => {
                        const ref = orderModal.bill_reference;
                        setOrderModal(null);
                        jumpToRecord('invoices', ref);
                      }}
                      className="mt-1 font-mono-code text-xs font-semibold text-indigo-600 hover:underline dark:text-indigo-400"
                    >
                      {orderModal.bill_reference}
                    </button>
                  ) : (
                    <div className="mt-1 text-xs text-slate-400">Not billed yet</div>
                  )}
                </div>
              </div>

              {/* Dispatch Details */}
              {(orderModal.transport || orderModal.lr_no || orderModal.cases) && (
                <div className="grid grid-cols-2 gap-3 rounded-xl border border-slate-200/70 bg-slate-50/70 p-3 text-xs dark:border-white/10 dark:bg-white/5 sm:grid-cols-4">
                  <div>
                    <div className="text-[10px] text-slate-400">Transport</div>
                    <div className="font-medium">{orderModal.transport || '—'}</div>
                  </div>
                  <div>
                    <div className="text-[10px] text-slate-400">LR Number</div>
                    <div className="font-mono-code font-medium">{orderModal.lr_no || '—'}</div>
                  </div>
                  <div>
                    <div className="text-[10px] text-slate-400">LR Date</div>
                    <div className="font-medium">{orderModal.lr_date ? formatShortDate(orderModal.lr_date) : '—'}</div>
                  </div>
                  <div>
                    <div className="text-[10px] text-slate-400">Cases</div>
                    <div className="tabular-nums font-medium">{orderModal.cases ?? '—'}</div>
                  </div>
                </div>
              )}

              {(orderModal.order_notes || orderModal.delivery_notes) && (
                <div className="space-y-1.5 rounded-xl border border-slate-200/70 bg-slate-50/70 p-3 text-xs text-slate-600 dark:border-white/10 dark:bg-white/5 dark:text-slate-300">
                  {orderModal.order_notes && (
                    <div><span className="font-semibold text-slate-700 dark:text-slate-200">Order Notes:</span> {orderModal.order_notes}</div>
                  )}
                  {orderModal.delivery_notes && (
                    <div><span className="font-semibold text-slate-700 dark:text-slate-200">Delivery Notes:</span> {orderModal.delivery_notes}</div>
                  )}
                </div>
              )}

              {Array.isArray(orderModal.items) && orderModal.items.length > 0 && (
                <div className="overflow-x-auto rounded-xl border border-slate-200/70 dark:border-white/10">
                  <table className="w-full min-w-[460px] text-xs">
                    <thead className="bg-slate-100/70 text-[10px] text-slate-500 dark:bg-white/5">
                      <tr>
                        <th className="px-3 py-2 text-left">Product</th>
                        <th className="px-3 py-2 text-right">Ordered</th>
                        <th className="px-3 py-2 text-right">Delivered</th>
                        <th className="px-3 py-2 text-right">Pending</th>
                        <th className="px-3 py-2 text-right">Rate</th>
                        <th className="px-3 py-2 text-right">Total</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-200/50 dark:divide-white/5">
                      {orderModal.items.map((it: any, idx: number) => {
                        const ordered = Number(it.quantity ?? 0);
                        const delivered = Number(it.received_quantity ?? 0);
                        const pending = Math.max(0, ordered - delivered);
                        const rate = Number(it.unit_price ?? 0);
                        const lineTotal = Number(it.line_total ?? ordered * rate);
                        return (
                          <tr key={idx}>
                            <td className="px-3 py-2">
                              <div className="font-medium text-slate-900 dark:text-white">
                                {it.product_name || 'Item'}
                              </div>
                              {it.pack && <div className="text-[10px] text-slate-400">{it.pack}</div>}
                            </td>
                            <td className="tabular-nums px-3 py-2 text-right">{ordered}</td>
                            <td className="tabular-nums px-3 py-2 text-right text-emerald-600 dark:text-emerald-400">{delivered}</td>
                            <td className="tabular-nums px-3 py-2 text-right text-amber-600 dark:text-amber-400">{pending}</td>
                            <td className="tabular-nums px-3 py-2 text-right">{formatINR(rate)}</td>
                            <td className="tabular-nums px-3 py-2 text-right font-medium">{formatINR(lineTotal)}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </div>
        </div>,
        document.body
      )}
      {/* macOS-style In-Page Blob PDF Viewer Modal (portaled to body above FloatingDock) */}
      {pdfModal && createPortal(
        <div
          className="fixed inset-0 z-[100] flex items-center justify-center bg-black/60 p-2 backdrop-blur-sm sm:p-4"
          onClick={closePdfModal}
        >
          <div
            className="flex h-[92dvh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-white/10 dark:bg-slate-950 sm:h-[90vh] sm:rounded-3xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between gap-2 border-b border-slate-200 px-3.5 py-2.5 dark:border-white/10 sm:px-5 sm:py-3">
              <div className="min-w-0 truncate text-sm font-semibold text-slate-900 dark:text-white">
                {pdfModal.title}
              </div>
              <div className="flex items-center gap-2">
                {pdfModal.url && (
                  <a
                    href={pdfModal.url}
                    download={pdfModal.downloadName}
                    className="inline-flex items-center gap-1.5 rounded-full bg-slate-900 px-3.5 py-1.5 text-xs font-medium text-white dark:bg-white dark:text-slate-950"
                  >
                    <Download className="h-3.5 w-3.5" />
                    <span>Download</span>
                  </a>
                )}
                <button
                  type="button"
                  onClick={closePdfModal}
                  aria-label="Close PDF viewer"
                  className="rounded-full p-1.5 text-slate-500 hover:bg-slate-100 dark:hover:bg-white/10"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>
            <div className="relative flex flex-1 items-center justify-center bg-slate-100 dark:bg-slate-900">
              {pdfModal.loading && (
                <div className="text-sm font-medium text-slate-500">Loading PDF...</div>
              )}
              {pdfModal.error && (
                <div className="text-sm font-medium text-rose-600">{pdfModal.error}</div>
              )}
              {pdfModal.url && (
                <iframe
                  src={pdfModal.url}
                  title={pdfModal.title}
                  className="h-full w-full border-0"
                />
              )}
            </div>
          </div>
        </div>,
        document.body
      )}
    </div>
  );
};
