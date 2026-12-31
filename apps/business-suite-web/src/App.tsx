import React, { useEffect, useState } from 'react';
import { Hammer } from 'lucide-react';
import type { LedgerCustomerRow } from '@business-suite/sdk';
import { PillBadge, SquircleCard, ThemeProvider, WorkspaceProvider } from '@business-suite/ui';
import { sdk } from '@/shared/api/sdk';
import { AppShell } from '@/shell/AppShell';
import { APPS } from '@/shell/navigation';
import { BillingDashboard } from '@/features/billing/BillingDashboard';
import { ThemeSettings } from '@/features/settings/ThemeSettings';
import { WorkspaceSettings } from '@/features/settings/WorkspaceSettings';

const AppInner: React.FC = () => {
  const [path, setPath] = useState<string>(() => {
    const hash = window.location.hash.replace(/^#/, '');
    return hash && hash.startsWith('/') ? hash : '/billing/dashboard';
  });

  const [customers, setCustomers] = useState<LedgerCustomerRow[]>([]);
  const [invoicesCount, setInvoicesCount] = useState(0);
  const [ordersCount, setOrdersCount] = useState(0);
  const [connectionStatus, setConnectionStatus] = useState<'live' | 'offline'>('offline');
  const [editMode, setEditMode] = useState(false);
  const [layoutResetKey, setLayoutResetKey] = useState(0);

  const handleResetLayout = () => {
    window.localStorage.removeItem('bs_dashboard_layout_v1');
    setLayoutResetKey((k) => k + 1);
  };

  const navigate = (nextPath: string) => {
    setPath(nextPath);
    window.location.hash = nextPath;
  };

  useEffect(() => {
    const onHash = () => {
      const next = window.location.hash.replace(/^#/, '');
      if (next && next.startsWith('/')) setPath(next);
    };
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  useEffect(() => {
    let active = true;
    (async () => {
      try {
        const [ledgerRows, invoices, orders] = await Promise.all([
          sdk.ledger.customers(),
          sdk.invoices.list(),
          sdk.orders.list(),
        ]);
        if (!active) return;
        setCustomers(Array.isArray(ledgerRows) ? ledgerRows : []);
        setInvoicesCount(Array.isArray(invoices) ? invoices.length : 0);
        setOrdersCount(Array.isArray(orders) ? orders.length : 0);
        setConnectionStatus('live');
      } catch {
        if (active) setConnectionStatus('offline');
      }
    })();
    return () => {
      active = false;
    };
  }, []);

  const currentApp = APPS.find((a) => path.startsWith(`/${a.id}`)) || APPS[0];
  const currentSub =
    currentApp.subpages.find((s) => s.path === path) || currentApp.subpages[0];

  return (
    <AppShell
      currentPath={path}
      onNavigate={navigate}
      connectionStatus={connectionStatus}
      editMode={editMode}
      onToggleEditMode={setEditMode}
      onResetLayout={handleResetLayout}
    >
      {path === '/billing/dashboard' ? (
        <BillingDashboard
          key={layoutResetKey}
          customers={customers}
          invoicesCount={invoicesCount}
          ordersCount={ordersCount}
          isLive={connectionStatus === 'live'}
          editMode={editMode}
          onNavigate={navigate}
        />
      ) : path === '/settings/appearance' ? (
        <ThemeSettings />
      ) : path === '/settings/workspace' || path === '/settings/billing' ? (
        <WorkspaceSettings />
      ) : (
        <div className="flex h-full min-h-[360px] flex-col items-center justify-center p-6 text-center bs-animate-in">
          <SquircleCard variant="surface" className="max-w-md p-8">
            <div
              style={{ background: 'var(--bs-hero-grad)' }}
              className="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl text-white shadow-md"
            >
              <Hammer className="h-5 w-5" />
            </div>
            <div className="mt-4">
              <PillBadge tone="sand">{currentApp.label}</PillBadge>
            </div>
            <h2 className="mt-3 text-xl font-extrabold text-[var(--bs-ink)]">
              {currentSub.label}
            </h2>
            <p className="mt-2 text-xs text-[var(--bs-muted)] leading-relaxed">
              This route is wired inside the Dune shell and ready to build directly on top of{' '}
              <code className="font-semibold text-[var(--bs-spice)]">@business-suite/sdk</code>.
            </p>
            <button
              type="button"
              onClick={() => navigate('/billing/dashboard')}
              className="mt-5 rounded-full bg-[var(--bs-ink)] px-4 py-2 text-xs font-bold text-[var(--bs-card)] cursor-pointer hover:opacity-90"
            >
              Back to Billing Report
            </button>
          </SquircleCard>
        </div>
      )}
    </AppShell>
  );
};

export const App: React.FC = () => (
  <ThemeProvider>
    <WorkspaceProvider>
      <AppInner />
    </WorkspaceProvider>
  </ThemeProvider>
);
