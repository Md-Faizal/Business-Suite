import React, { useMemo, useState } from 'react';
import {
  ArrowUpRight,
  ChevronDown,
  ChevronUp,
  Columns2,
  Download,
  ExternalLink,
  FilePlus2,
  GripVertical,
  Maximize2,
  SlidersHorizontal,
  Star,
} from 'lucide-react';
import type { LedgerCustomerRow } from '@business-suite/sdk';
import { PillBadge, SegmentedTabs, SquircleCard } from '@/shared/ui/Primitives';
import { formatCompactINR, formatINR, initials, splitINR } from '@/shared/ui/format';

interface BillingDashboardProps {
  customers: LedgerCustomerRow[];
  invoicesCount: number;
  ordersCount: number;
  isLive: boolean;
  editMode?: boolean;
  onNavigate: (path: string) => void;
}

type TileId = 'accounts' | 'distribution' | 'trend' | 'customers';

interface DashboardLayoutState {
  order: TileId[];
  spans: Record<TileId, 'half' | 'full'>;
}

const LAYOUT_KEY = 'bs_dashboard_layout_v1';
const DEFAULT_LAYOUT: DashboardLayoutState = {
  order: ['accounts', 'distribution', 'trend', 'customers'],
  spans: {
    accounts: 'half',
    distribution: 'half',
    trend: 'half',
    customers: 'half',
  },
};

const AVATAR_TONES = [
  'linear-gradient(135deg, var(--bs-spice), var(--bs-spice-2))',
  'linear-gradient(135deg, var(--bs-sand), var(--bs-spice))',
  'linear-gradient(135deg, var(--bs-spice-2), var(--bs-sand))',
  'var(--bs-rail-grad, var(--bs-rail))',
];

const FALLBACK_CUSTOMERS: LedgerCustomerRow[] = [
  {
    id: 1,
    customer_id: 1,
    name: 'Alpha Pharma Distributors',
    opening_balance: 12000,
    total_bills: 209633,
    total_debit: 209633,
    total_payments: 194500,
    total_credit: 194500,
    amountDue: 27133,
    bills: [{}, {}, {}, {}],
    payments: [{}, {}, {}],
  },
  {
    id: 2,
    customer_id: 2,
    name: 'Dacca Ayurvedic Stores',
    opening_balance: 0,
    total_bills: 156841,
    total_debit: 156841,
    total_payments: 141200,
    total_credit: 141200,
    amountDue: 15641,
    bills: [{}, {}, {}],
    payments: [{}, {}, {}],
  },
  {
    id: 3,
    customer_id: 3,
    name: 'Kalinga Medical Hall',
    opening_balance: 4500,
    total_bills: 117115,
    total_debit: 117115,
    total_payments: 115000,
    total_credit: 115000,
    amountDue: 6615,
    bills: [{}, {}],
    payments: [{}, {}],
  },
  {
    id: 4,
    customer_id: 4,
    name: 'Utkal Wellness Hub',
    opening_balance: 0,
    total_bills: 45386,
    total_debit: 45386,
    total_payments: 45386,
    total_credit: 45386,
    amountDue: 0,
    bills: [{}],
    payments: [{}],
  },
];

export const BillingDashboard: React.FC<BillingDashboardProps> = ({
  customers,
  invoicesCount,
  ordersCount,
  isLive,
  editMode = false,
  onNavigate,
}) => {
  const rows = customers.length > 0 ? customers : FALLBACK_CUSTOMERS;
  const [expandedId, setExpandedId] = useState<number | null>(rows[1]?.id ?? rows[0]?.id ?? null);
  const [chartTab, setChartTab] = useState<'revenue' | 'collected' | 'orders'>('revenue');
  const [quarterOnly, setQuarterOnly] = useState(true);
  const [dragTile, setDragTile] = useState<TileId | null>(null);
  const [layout, setLayout] = useState<DashboardLayoutState>(() => {
    try {
      const saved = JSON.parse(window.localStorage.getItem(LAYOUT_KEY) || 'null');
      if (saved && Array.isArray(saved.order) && saved.spans) {
        const valid = saved.order.filter((id: string) =>
          DEFAULT_LAYOUT.order.includes(id as TileId)
        ) as TileId[];
        const missing = DEFAULT_LAYOUT.order.filter((id) => !valid.includes(id));
        return {
          order: [...valid, ...missing],
          spans: { ...DEFAULT_LAYOUT.spans, ...saved.spans },
        };
      }
    } catch {
      // ignore
    }
    return DEFAULT_LAYOUT;
  });

  const persistLayout = (next: DashboardLayoutState) => {
    setLayout(next);
    window.localStorage.setItem(LAYOUT_KEY, JSON.stringify(next));
  };

  const moveTile = (from: TileId, to: TileId) => {
    if (from === to) return;
    const nextOrder = [...layout.order];
    const fromIdx = nextOrder.indexOf(from);
    const toIdx = nextOrder.indexOf(to);
    if (fromIdx === -1 || toIdx === -1) return;
    const [moved] = nextOrder.splice(fromIdx, 1);
    nextOrder.splice(toIdx, 0, moved);
    persistLayout({ ...layout, order: nextOrder });
  };

  const toggleSpan = (id: TileId) => {
    persistLayout({
      ...layout,
      spans: {
        ...layout.spans,
        [id]: layout.spans[id] === 'full' ? 'half' : 'full',
      },
    });
  };

  const stats = useMemo(() => {
    const active = rows.filter((c) => !c.exclude_from_stats);
    const list = active.length > 0 ? active : rows;
    const totalSales = list.reduce((s, c) => s + (c.total_bills ?? c.total_debit ?? 0), 0);
    const totalCollected = list.reduce((s, c) => s + (c.total_credit ?? c.total_payments ?? 0), 0);
    const totalDue = list.reduce((s, c) => s + (c.amountDue ?? 0), 0);
    const sorted = [...list].sort(
      (a, b) => (b.total_bills ?? b.total_debit ?? 0) - (a.total_bills ?? a.total_debit ?? 0)
    );
    return {
      list: sorted,
      totalSales,
      totalCollected,
      totalDue,
      topCustomer: sorted[0],
      collectionRate: totalSales > 0 ? Math.min(100, (totalCollected / totalSales) * 100) : 0,
    };
  }, [rows]);

  const heroSplit = splitINR(stats.totalSales);

  const monthlyBars = useMemo(() => {
    const base =
      chartTab === 'revenue'
        ? [52, 68, 44, 92, 76, 61, 84, 58, 79]
        : chartTab === 'collected'
        ? [48, 62, 55, 86, 70, 66, 80, 52, 75]
        : [38, 54, 46, 78, 65, 58, 72, 61, 82];
    return base.map((h, i) => ({
      id: i,
      heightPct: h,
      label: ['Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][i],
      hatched: i % 3 === 0,
    }));
  }, [chartTab]);

  return (
    <div className="space-y-5 bs-animate-in">
      {/* Header Row */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 flex-wrap">
          <h1 className="text-2xl font-extrabold tracking-tight text-[var(--bs-ink)]">
            Billing Report
          </h1>
          <PillBadge tone={isLive ? 'emerald' : 'sand'}>
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                isLive ? 'bg-emerald-500' : 'bg-[var(--bs-spice)]'
              }`}
            />
            {isLive ? 'Live Rust Data' : 'Preview Sample'}
          </PillBadge>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <button
            type="button"
            onClick={() => setQuarterOnly((v) => !v)}
            className="inline-flex items-center gap-2 rounded-full bg-[var(--bs-surface)] px-3 py-1.5 text-xs font-semibold text-[var(--bs-ink)] border border-[var(--bs-border)] cursor-pointer transition hover:border-[var(--bs-spice)]"
          >
            <span
              className={`relative h-4 w-7 rounded-full transition ${
                quarterOnly ? 'bg-[var(--bs-spice)]' : 'bg-[var(--bs-border)]'
              }`}
            >
              <span
                className={`absolute top-0.5 h-3 w-3 rounded-full bg-white transition-all ${
                  quarterOnly ? 'left-3.5' : 'left-0.5'
                }`}
              />
            </span>
            {quarterOnly ? 'Last 90 Days' : 'All Time'}
          </button>

          <button
            type="button"
            onClick={() => onNavigate('/billing/ledger')}
            className="bs-card inline-flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold text-[var(--bs-ink)] cursor-pointer hover:text-[var(--bs-spice)]"
          >
            <Download className="h-3.5 w-3.5" />
            Ledger
          </button>

          <button
            type="button"
            onClick={() => onNavigate('/billing/new-bill')}
            style={{ background: 'var(--bs-hero-grad)' }}
            className="inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold text-white shadow-sm cursor-pointer transition hover:opacity-95"
          >
            <FilePlus2 className="h-3.5 w-3.5" />
            New Bill
          </button>
        </div>
      </div>

      {/* Hero KPI Row (Prototype-inspired asymmetry) */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="xl:col-span-5 flex flex-col justify-center">
          <div className="text-xs font-bold uppercase tracking-wider text-[var(--bs-muted)]">
            Total Revenue
          </div>
          <div className="mt-1 flex flex-wrap items-baseline gap-2">
            <div className="text-3xl sm:text-4xl font-extrabold tracking-tight text-[var(--bs-ink)]">
              {heroSplit.whole}
              <span className="text-[var(--bs-subtle)]">{heroSplit.decimals}</span>
            </div>
            <PillBadge tone="spice">↗ {stats.collectionRate.toFixed(1)}%</PillBadge>
            <PillBadge tone="sand">{formatCompactINR(stats.totalCollected)} collected</PillBadge>
          </div>
          <div className="mt-2 text-xs text-[var(--bs-muted)]">
            Outstanding due:{' '}
            <span className="font-bold text-[var(--bs-ink)]">{formatINR(stats.totalDue)}</span> across{' '}
            <span className="font-bold text-[var(--bs-ink)]">{stats.list.length}</span> active accounts
          </div>
        </div>

        <div className="xl:col-span-7 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <SquircleCard className="p-3.5 flex flex-col justify-between">
            <div className="text-[11px] font-semibold text-[var(--bs-muted)]">Top Customer</div>
            <div className="mt-2 text-base font-extrabold text-[var(--bs-ink)] truncate">
              {stats.topCustomer ? formatCompactINR(stats.topCustomer.total_bills) : '₹0'}
            </div>
            <div className="mt-2 flex items-center gap-1.5 min-w-0">
              <span
                style={{ background: AVATAR_TONES[0] }}
                className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[9px] font-bold text-white"
              >
                {initials(stats.topCustomer?.name)}
              </span>
              <span className="truncate text-[11px] font-semibold text-[var(--bs-muted)]">
                {stats.topCustomer?.name || '—'}
              </span>
            </div>
          </SquircleCard>

          <SquircleCard variant="obsidian" className="p-3.5 flex flex-col justify-between">
            <div className="flex items-center justify-between text-[11px] font-semibold text-white/65">
              <span>Amount Due</span>
              <Star className="h-3.5 w-3.5 text-[var(--bs-spice-2)]" />
            </div>
            <div className="mt-2 text-base font-extrabold text-white">
              {formatCompactINR(stats.totalDue)}
            </div>
            <div className="mt-2 flex items-center justify-between text-[11px] text-white/70">
              <span>Open balance</span>
              <ArrowUpRight className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
            </div>
          </SquircleCard>

          <SquircleCard className="p-3.5 flex flex-col justify-between border border-[var(--bs-spice)]/50">
            <div className="text-[11px] font-semibold text-[var(--bs-muted)]">Invoices</div>
            <div className="mt-2 inline-flex w-fit rounded-full bg-[var(--bs-spice)] px-2.5 py-0.5 text-xs font-bold text-white">
              {isLive ? invoicesCount : stats.list.reduce((s, c) => s + (c.bills?.length || 0), 0)}
            </div>
            <div className="mt-2 text-[11px] font-medium text-[var(--bs-muted)]">Total issued</div>
          </SquircleCard>

          <SquircleCard className="p-3.5 flex flex-col justify-between">
            <div className="text-[11px] font-semibold text-[var(--bs-muted)]">Orders</div>
            <div className="mt-2 inline-flex w-fit rounded-full bg-[var(--bs-sand-soft)] px-2.5 py-0.5 text-xs font-bold text-[var(--bs-ink)]">
              {isLive ? ordersCount : 14}
            </div>
            <div className="mt-2 text-[11px] font-medium text-[var(--bs-muted)]">In pipeline</div>
          </SquircleCard>
        </div>
      </div>

      {/* Proportional Customer Share Strip */}
      <div className="flex flex-col gap-2 rounded-2xl sm:flex-row sm:items-center sm:rounded-full bg-[var(--bs-surface)] p-1.5 border border-[var(--bs-border)]">
        <div className="flex min-w-0 flex-1 flex-wrap gap-1.5">
          {stats.list.slice(0, 4).map((c, idx) => {
            const share =
              stats.totalSales > 0 ? ((c.total_bills ?? 0) / stats.totalSales) * 100 : 25;
            return (
              <button
                key={c.id}
                type="button"
                onClick={() => setExpandedId(c.id)}
                style={{ flexGrow: Math.max(12, Math.round(share)) }}
                className="bs-card flex min-w-[115px] flex-1 sm:flex-initial items-center justify-between gap-2 rounded-full px-2.5 py-1 text-left transition hover:ring-1 hover:ring-[var(--bs-spice)] cursor-pointer"
              >
                <span className="flex items-center gap-1.5 min-w-0">
                  <span
                    style={{ background: AVATAR_TONES[idx % AVATAR_TONES.length] }}
                    className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[9px] font-bold text-white"
                  >
                    {initials(c.name)}
                  </span>
                  <span className="truncate text-[11px] font-bold text-[var(--bs-ink)]">
                    {formatCompactINR(c.total_bills ?? 0)}
                  </span>
                </span>
                <span className="text-[10px] font-semibold text-[var(--bs-muted)]">
                  {share.toFixed(1)}%
                </span>
              </button>
            );
          })}
        </div>
        <button
          type="button"
          onClick={() => onNavigate('/billing/ledger')}
          className="rounded-full bg-[var(--bs-ink)] px-3.5 py-1.5 text-[11px] font-bold text-[var(--bs-card)] cursor-pointer hover:opacity-90"
        >
          Details
        </button>
      </div>

      {/* Tiling Bento Grid: Drag to reorder + Half/Full width in Edit Mode */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {layout.order.map((tileId) => {
          const isFull = layout.spans[tileId] === 'full';
          const spanClass = isFull ? 'xl:col-span-12' : 'xl:col-span-6';
          const tileLabel: Record<TileId, string> = {
            accounts: 'Top Accounts',
            distribution: 'Monthly Distribution',
            trend: 'Monthly Trend',
            customers: 'Customers Ledger',
          };

          const renderTileBody = () => {
            if (tileId === 'accounts') {
              return (
                <SquircleCard variant="surface" className="h-full p-4">
                  <div className="mb-3 flex items-center justify-between">
                    <span className="text-xs font-bold text-[var(--bs-ink)]">Top Accounts</span>
                    <SlidersHorizontal className="h-3.5 w-3.5 text-[var(--bs-muted)]" />
                  </div>
                  <div className="space-y-2">
                    {stats.list.slice(0, 4).map((c, idx) => {
                      const pct =
                        stats.totalSales > 0
                          ? (((c.total_bills ?? 0) / stats.totalSales) * 100).toFixed(0)
                          : '0';
                      return (
                        <div
                          key={c.id}
                          className="bs-card flex items-center justify-between gap-2 rounded-xl px-3 py-2"
                        >
                          <div className="flex items-center gap-2 min-w-0">
                            <span
                              style={{ background: AVATAR_TONES[idx % AVATAR_TONES.length] }}
                              className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[10px] font-bold text-white"
                            >
                              {initials(c.name)}
                            </span>
                            <span className="truncate text-xs font-semibold text-[var(--bs-ink)]">
                              {c.name}
                            </span>
                          </div>
                          <div className="flex items-center gap-2 shrink-0">
                            <span className="text-xs font-extrabold text-[var(--bs-ink)]">
                              {formatCompactINR(c.total_bills ?? 0)}
                            </span>
                            <span className="rounded-full bg-[var(--bs-surface)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--bs-muted)]">
                              {pct}%
                            </span>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </SquircleCard>
              );
            }

            if (tileId === 'distribution') {
              return (
                <SquircleCard variant="surface" className="flex h-full flex-col justify-between p-4">
                  <div className="text-xs font-bold text-[var(--bs-ink)]">Monthly Distribution</div>
                  <div className="mt-4 flex h-44 items-end justify-between gap-2 px-1">
                    {monthlyBars.slice(0, 5).map((b, idx) => (
                      <div key={b.id} className="flex flex-1 flex-col items-center gap-1.5 h-full justify-end">
                        <div
                          style={{ height: `${b.heightPct}%` }}
                          className={`w-full rounded-lg transition-all duration-300 ${
                            idx === 3
                              ? 'bs-hatch-bar border border-[var(--bs-spice)]/40'
                              : idx === 1
                              ? 'bg-[var(--bs-spice)]'
                              : 'bs-card'
                          }`}
                        />
                        <span className="text-[10px] font-semibold text-[var(--bs-muted)]">
                          {b.label}
                        </span>
                      </div>
                    ))}
                  </div>
                </SquircleCard>
              );
            }

            if (tileId === 'trend') {
              return (
                <SquircleCard variant="surface" className="h-full p-4">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <div className="text-[11px] font-semibold text-[var(--bs-muted)]">
                        Platform Performance
                      </div>
                      <div className="text-sm font-extrabold text-[var(--bs-ink)]">
                        Monthly Trend
                      </div>
                    </div>
                    <SegmentedTabs
                      value={chartTab}
                      onChange={(v) => setChartTab(v as 'revenue' | 'collected' | 'orders')}
                      options={[
                        { id: 'revenue', label: 'Revenue' },
                        { id: 'collected', label: 'Collected' },
                        { id: 'orders', label: 'Orders' },
                      ]}
                    />
                  </div>

                  <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-12">
                    <SquircleCard variant="spice" className="sm:col-span-4 p-4 flex flex-col justify-between">
                      <div className="text-[10px] font-bold uppercase tracking-wider opacity-80">
                        Monthly Avg
                      </div>
                      <div className="mt-3 space-y-2.5">
                        <div>
                          <div className="text-[10px] opacity-80">Revenue</div>
                          <div className="text-sm font-extrabold">
                            {formatCompactINR(stats.totalSales / 9)}
                          </div>
                        </div>
                        <div>
                          <div className="text-[10px] opacity-80">Collected</div>
                          <div className="text-sm font-extrabold">
                            {formatCompactINR(stats.totalCollected / 9)}
                          </div>
                        </div>
                        <div>
                          <div className="text-[10px] opacity-80">Recovery</div>
                          <div className="text-sm font-extrabold">
                            {stats.collectionRate.toFixed(1)}%
                          </div>
                        </div>
                      </div>
                    </SquircleCard>

                    <div className="sm:col-span-8 flex h-40 items-end justify-between gap-2 rounded-2xl bg-[var(--bs-card)] p-3 border border-[var(--bs-border)]">
                      {monthlyBars.map((b) => (
                        <div
                          key={b.id}
                          className="flex flex-1 flex-col items-center justify-end gap-1 h-full"
                        >
                          <div
                            style={{ height: `${b.heightPct}%` }}
                            className={`w-full rounded-md transition-all duration-300 ${
                              b.hatched
                                ? 'bs-hatch-bar border border-[var(--bs-spice)]/30'
                                : 'bg-[var(--bs-sand)]/55'
                            }`}
                          />
                          <span className="text-[9px] font-semibold text-[var(--bs-muted)]">
                            {b.label}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                </SquircleCard>
              );
            }

            return (
              <div className="space-y-2.5">
                <div className="grid grid-cols-12 px-3 text-[11px] font-bold uppercase tracking-wider text-[var(--bs-muted)]">
                  <div className="col-span-5">Customer</div>
                  <div className="col-span-3 text-right">Billed</div>
                  <div className="col-span-3 text-right">Due</div>
                  <div className="col-span-1" />
                </div>

                {stats.list.slice(0, 6).map((c, idx) => {
                  const isOpen = expandedId === c.id;
                  const due = c.amountDue ?? 0;
                  return (
                    <div
                      key={c.id}
                      className={`squircle-sm transition-all duration-200 ${
                        isOpen ? 'bs-expand-row p-4' : 'bs-card px-3.5 py-2.5'
                      }`}
                    >
                      <button
                        type="button"
                        onClick={() => setExpandedId(isOpen ? null : c.id)}
                        className="grid w-full grid-cols-12 items-center gap-2 text-left cursor-pointer"
                      >
                        <div className="col-span-5 flex items-center gap-2.5 min-w-0">
                          <span
                            style={{ background: AVATAR_TONES[idx % AVATAR_TONES.length] }}
                            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[10px] font-bold text-white"
                          >
                            {initials(c.name)}
                          </span>
                          <span className="truncate text-xs font-bold text-[var(--bs-ink)]">
                            {c.name}
                          </span>
                        </div>
                        <div className="col-span-3 text-right text-xs font-semibold text-[var(--bs-ink)]">
                          {formatCompactINR(c.total_bills ?? 0)}
                        </div>
                        <div className="col-span-3 text-right">
                          <PillBadge tone={due > 0.01 ? 'spice' : 'emerald'}>
                            {due > 0.01 ? formatCompactINR(due) : 'Settled'}
                          </PillBadge>
                        </div>
                        <div className="col-span-1 flex justify-end text-[var(--bs-muted)]">
                          {isOpen ? (
                            <ChevronUp className="h-4 w-4 text-[var(--bs-spice)]" />
                          ) : (
                            <ChevronDown className="h-4 w-4" />
                          )}
                        </div>
                      </button>

                      {isOpen && (
                        <div className="mt-4 space-y-3 border-t border-[var(--bs-border)]/70 pt-3 bs-animate-in">
                          <div className="flex flex-wrap gap-1.5">
                            <PillBadge tone="sand">Opening: {formatINR(c.opening_balance ?? 0, false)}</PillBadge>
                            <PillBadge tone="surface">Paid: {formatINR(c.total_payments ?? 0, false)}</PillBadge>
                            <PillBadge tone="surface">{c.bills?.length || 0} Bills</PillBadge>
                            <PillBadge tone="surface">{c.payments?.length || 0} Payments</PillBadge>
                          </div>

                          <svg viewBox="0 0 320 56" className="h-14 w-full overflow-visible">
                            <defs>
                              <linearGradient id={`dune-spark-${c.id}`} x1="0" y1="0" x2="1" y2="0">
                                <stop offset="0%" stopColor="var(--bs-sand)" />
                                <stop offset="55%" stopColor="var(--bs-spice)" />
                                <stop offset="100%" stopColor="var(--bs-spice-2)" />
                              </linearGradient>
                            </defs>
                            <path
                              d="M0 40 L45 34 L90 42 L135 20 L180 28 L225 14 L270 22 L320 10"
                              fill="none"
                              stroke={`url(#dune-spark-${c.id})`}
                              strokeWidth="2.5"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                            />
                          </svg>

                          <div className="flex flex-wrap gap-2">
                            <button
                              type="button"
                              onClick={() => onNavigate('/billing/ledger')}
                              className="rounded-full bg-[var(--bs-ink)] px-3 py-1.5 text-[11px] font-bold text-[var(--bs-card)] cursor-pointer hover:opacity-90"
                            >
                              Open Ledger
                            </button>
                            <button
                              type="button"
                              onClick={() => onNavigate('/billing/new-bill')}
                              className="rounded-full bg-[var(--bs-spice)] px-3 py-1.5 text-[11px] font-bold text-[var(--bs-on-accent,#ffffff)] cursor-pointer hover:opacity-90"
                            >
                              New Bill
                            </button>
                            <a
                              href="https://uca.faizal.uk/"
                              target="_blank"
                              rel="noreferrer"
                              className="inline-flex items-center gap-1 rounded-full border border-[var(--bs-border)] bg-[var(--bs-card)] px-3 py-1.5 text-[11px] font-semibold text-[var(--bs-ink)] hover:border-[var(--bs-spice)]"
                            >
                              Portal
                              <ExternalLink className="h-3 w-3" />
                            </a>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            );
          };

          return (
            <div
              key={tileId}
              draggable={editMode}
              onDragStart={() => setDragTile(tileId)}
              onDragOver={(e) => {
                if (editMode) e.preventDefault();
              }}
              onDrop={() => {
                if (editMode && dragTile) moveTile(dragTile, tileId);
                setDragTile(null);
              }}
              onDragEnd={() => setDragTile(null)}
              className={`${spanClass} ${editMode ? 'bs-jiggle-tile rounded-2xl ring-1 ring-dashed ring-[var(--bs-spice)]/60 p-1.5' : ''}`}
            >
              {editMode && (
                <div className="mb-1.5 flex items-center justify-between gap-2 px-1">
                  <span className="inline-flex items-center gap-1 text-[10px] font-bold uppercase tracking-wider text-[var(--bs-spice)]">
                    <GripVertical className="h-3.5 w-3.5" />
                    {tileLabel[tileId]}
                  </span>
                  <button
                    type="button"
                    onClick={() => toggleSpan(tileId)}
                    className="inline-flex items-center gap-1 rounded-full bg-[var(--bs-surface)] px-2.5 py-0.5 text-[10px] font-bold text-[var(--bs-ink)] border border-[var(--bs-border)] hover:border-[var(--bs-spice)] cursor-pointer"
                  >
                    {isFull ? (
                      <>
                        <Columns2 className="h-3 w-3" />
                        Half Width
                      </>
                    ) : (
                      <>
                        <Maximize2 className="h-3 w-3" />
                        Full Width
                      </>
                    )}
                  </button>
                </div>
              )}
              {renderTileBody()}
            </div>
          );
        })}
      </div>
    </div>
  );
};
