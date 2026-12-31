import React, { useRef, useState } from 'react';
import {
  AlertTriangle,
  Building2,
  CalendarRange,
  ImagePlus,
  Lock,
  LockOpen,
  RotateCcw,
  Trash2,
  X,
} from 'lucide-react';
import {
  type FiscalYearRecord,
  PillBadge,
  SquircleCard,
  useWorkspace,
} from '@business-suite/ui';

const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

type WarningModalState =
  | { type: 'advance' }
  | { type: 'unlock'; fy: FiscalYearRecord }
  | null;

export const WorkspaceSettings: React.FC = () => {
  const {
    workspace,
    ownerInitials,
    fiscalYearStartMonth,
    fiscalYears,
    activeFiscalYearId,
    updateWorkspace,
    setCustomLogo,
    resetLogoToDefault,
    clearLogoToMonogram,
    setActiveFiscalYear,
    setFiscalYearStartMonth,
    advanceToNextFiscalYear,
    lockFiscalYear,
    unlockFiscalYear,
  } = useWorkspace();

  const fileRef = useRef<HTMLInputElement | null>(null);
  const [warningModal, setWarningModal] = useState<WarningModalState>(null);
  const [unlockReason, setUnlockReason] = useState('');

  const handleLogoUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setCustomLogo(reader.result);
      }
    };
    reader.readAsDataURL(file);
    e.target.value = '';
  };

  const confirmModal = () => {
    if (!warningModal) return;
    if (warningModal.type === 'advance') {
      advanceToNextFiscalYear();
    } else if (warningModal.type === 'unlock') {
      unlockFiscalYear(warningModal.fy.id, unlockReason);
      setUnlockReason('');
    }
    setWarningModal(null);
  };

  return (
    <div className="space-y-6 bs-animate-in">
      <div>
        <h1 className="text-2xl font-extrabold tracking-tight text-[var(--bs-ink)]">
          Workspace &amp; Fiscal Year
        </h1>
        <p className="mt-0.5 text-xs text-[var(--bs-muted)]">
          Configure your organization branding, logo, owner identity, and fiscal year period locks. Nothing is hardcoded to a single business.
        </p>
      </div>

      {/* Brand Identity & Logo Upload */}
      <SquircleCard variant="surface" className="p-5 space-y-5">
        <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--bs-muted)]">
          <Building2 className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
          Brand Identity &amp; Logo
        </div>

        <div className="flex flex-col gap-4 sm:flex-row sm:items-center">
          <div
            style={{ background: 'var(--bs-hero-grad)' }}
            className="flex h-20 w-20 shrink-0 items-center justify-center overflow-hidden rounded-full border-2 border-[var(--bs-border)] shadow-lg"
          >
            {workspace.logoDataUrl ? (
              <img
                src={workspace.logoDataUrl}
                alt={workspace.orgName || workspace.appName}
                className={`h-full w-full ${
                  workspace.isDefaultLogo ? 'p-1.5 object-contain brightness-0 invert' : 'object-cover'
                }`}
              />
            ) : (
              <span className="text-xl font-extrabold text-[var(--bs-on-hero,#ffffff)]">
                {workspace.orgShortCode.slice(0, 2).toUpperCase() || ownerInitials}
              </span>
            )}
          </div>

          <div className="space-y-2">
            <div className="text-xs font-bold text-[var(--bs-ink)]">
              Organization Logo
            </div>
            <p className="text-[11px] text-[var(--bs-muted)]">
              Upload a PNG, JPG, SVG, or WEBP logo to replace the default seal in the navigation rail and future documents.
            </p>
            <div className="flex flex-wrap items-center gap-2">
              <input
                ref={fileRef}
                type="file"
                accept="image/*,.svg"
                onChange={handleLogoUpload}
                className="hidden"
              />
              <button
                type="button"
                onClick={() => fileRef.current?.click()}
                className="inline-flex items-center gap-1.5 rounded-full bg-[var(--bs-spice)] px-4 py-1.5 text-xs font-bold text-[var(--bs-on-accent,#ffffff)] shadow cursor-pointer hover:opacity-95"
              >
                <ImagePlus className="h-3.5 w-3.5" />
                Upload Logo
              </button>
              {!workspace.isDefaultLogo && (
                <button
                  type="button"
                  onClick={resetLogoToDefault}
                  className="bs-card inline-flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-semibold text-[var(--bs-ink)] cursor-pointer hover:text-[var(--bs-spice)]"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  Default Seal
                </button>
              )}
              {workspace.logoDataUrl && (
                <button
                  type="button"
                  onClick={clearLogoToMonogram}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[var(--bs-border)] px-3 py-1.5 text-xs font-semibold text-[var(--bs-muted)] hover:text-rose-500 cursor-pointer"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Use Monogram
                </button>
              )}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-4 pt-2 sm:grid-cols-2 lg:grid-cols-3">
          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Platform / Suite Name
            </span>
            <input
              value={workspace.appName}
              onChange={(e) => updateWorkspace({ appName: e.target.value })}
              placeholder="Business Suite"
              className="bs-card w-full rounded-xl px-3 py-2 text-xs text-[var(--bs-ink)] outline-none"
            />
          </label>

          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Organization / Business Name
            </span>
            <input
              value={workspace.orgName}
              onChange={(e) => updateWorkspace({ orgName: e.target.value })}
              placeholder="e.g. Acme Trading Co."
              className="bs-card w-full rounded-xl px-3 py-2 text-xs text-[var(--bs-ink)] outline-none"
            />
          </label>

          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Monogram Fallback (2 chars)
            </span>
            <input
              maxLength={3}
              value={workspace.orgShortCode}
              onChange={(e) => updateWorkspace({ orgShortCode: e.target.value.toUpperCase() })}
              placeholder="BS"
              className="bs-card w-full rounded-xl px-3 py-2 text-xs font-bold uppercase text-[var(--bs-ink)] outline-none"
            />
          </label>

          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Owner / Admin Name
            </span>
            <input
              value={workspace.ownerName}
              onChange={(e) => updateWorkspace({ ownerName: e.target.value })}
              placeholder="Administrator"
              className="bs-card w-full rounded-xl px-3 py-2 text-xs text-[var(--bs-ink)] outline-none"
            />
          </label>

          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Owner Role / Title
            </span>
            <input
              value={workspace.ownerRole}
              onChange={(e) => updateWorkspace({ ownerRole: e.target.value })}
              placeholder="Owner"
              className="bs-card w-full rounded-xl px-3 py-2 text-xs text-[var(--bs-ink)] outline-none"
            />
          </label>
        </div>
      </SquircleCard>

      {/* Fiscal Year Tracking & Period Lock */}
      <SquircleCard variant="surface" className="p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--bs-muted)]">
              <CalendarRange className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
              Fiscal Year &amp; Data Locking
            </div>
            <p className="mt-1 text-[11px] text-[var(--bs-muted)]">
              Track records by fiscal year. When you move to the next fiscal year, the previous period is automatically locked — and can only be edited after confirming a warning.
            </p>
          </div>

          <button
            type="button"
            onClick={() => setWarningModal({ type: 'advance' })}
            style={{ background: 'var(--bs-hero-grad)', color: 'var(--bs-on-hero,#ffffff)' }}
            className="inline-flex shrink-0 items-center gap-1.5 rounded-full px-4 py-2 text-xs font-bold shadow cursor-pointer hover:opacity-95"
          >
            <Lock className="h-3.5 w-3.5" />
            Close &amp; Start Next FY
          </button>
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Fiscal Year Starts In
            </span>
            <select
              value={fiscalYearStartMonth}
              onChange={(e) => setFiscalYearStartMonth(Number(e.target.value))}
              className="bs-card w-full rounded-xl px-3 py-2 text-xs font-semibold text-[var(--bs-ink)] outline-none cursor-pointer"
            >
              {MONTHS.map((m, idx) => (
                <option key={m} value={idx + 1}>
                  {m} {idx === 3 ? '(India standard)' : idx === 0 ? '(Calendar year)' : ''}
                </option>
              ))}
            </select>
          </label>

          <label className="block">
            <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
              Currently Viewing Fiscal Year
            </span>
            <select
              value={activeFiscalYearId}
              onChange={(e) => setActiveFiscalYear(e.target.value)}
              className="bs-card w-full rounded-xl px-3 py-2 text-xs font-semibold text-[var(--bs-ink)] outline-none cursor-pointer"
            >
              {fiscalYears.map((fy) => (
                <option key={fy.id} value={fy.id}>
                  {fy.label} ({fy.startDate} to {fy.endDate}) — {fy.status === 'locked' ? 'Locked' : 'Open'}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="space-y-2 pt-1">
          {fiscalYears.map((fy) => {
            const isActive = fy.id === activeFiscalYearId;
            const isLocked = fy.status === 'locked';
            return (
              <div
                key={fy.id}
                className={`bs-card flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-3 ${
                  isActive ? 'ring-1 ring-[var(--bs-spice)]' : ''
                }`}
              >
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-extrabold text-[var(--bs-ink)]">
                      {fy.label}
                    </span>
                    {isActive && <PillBadge tone="spice">Viewing</PillBadge>}
                    {isLocked ? (
                      <PillBadge tone="danger">
                        <Lock className="h-3 w-3" />
                        Locked
                      </PillBadge>
                    ) : (
                      <PillBadge tone="emerald">
                        <LockOpen className="h-3 w-3" />
                        Open
                      </PillBadge>
                    )}
                  </div>
                  <div className="mt-0.5 text-[11px] text-[var(--bs-muted)]">
                    {fy.startDate} → {fy.endDate}
                    {fy.lockedAt && isLocked && (
                      <span> · Locked {fy.lockedAt.slice(0, 10)}</span>
                    )}
                    {fy.unlockedReason && !isLocked && (
                      <span className="text-amber-600 dark:text-amber-400">
                        {' '}· Unlocked: {fy.unlockedReason}
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  {!isActive && (
                    <button
                      type="button"
                      onClick={() => setActiveFiscalYear(fy.id)}
                      className="rounded-full border border-[var(--bs-border)] px-3 py-1.5 text-[11px] font-semibold text-[var(--bs-ink)] hover:bg-[var(--bs-surface)] cursor-pointer"
                    >
                      Switch
                    </button>
                  )}
                  {isLocked ? (
                    <button
                      type="button"
                      onClick={() => {
                        setUnlockReason('');
                        setWarningModal({ type: 'unlock', fy });
                      }}
                      className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-3 py-1.5 text-[11px] font-bold text-amber-700 dark:text-amber-300 hover:bg-amber-500/25 cursor-pointer"
                    >
                      <LockOpen className="h-3 w-3" />
                      Unlock to Edit
                    </button>
                  ) : (
                    <button
                      type="button"
                      onClick={() => lockFiscalYear(fy.id)}
                      className="inline-flex items-center gap-1 rounded-full border border-[var(--bs-border)] px-3 py-1.5 text-[11px] font-semibold text-[var(--bs-muted)] hover:text-rose-500 hover:border-rose-500/40 cursor-pointer"
                    >
                      <Lock className="h-3 w-3" />
                      Lock Period
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </SquircleCard>

      {/* Confirmation Warning Modal */}
      {warningModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-sm"
          onClick={() => setWarningModal(null)}
        >
          <div
            className="bs-card squircle-sm w-full max-w-md p-5 shadow-2xl bs-animate-in"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl bg-amber-500/15 text-amber-600 dark:text-amber-400">
                  <AlertTriangle className="h-5 w-5" />
                </span>
                <div>
                  <h3 className="text-sm font-extrabold text-[var(--bs-ink)]">
                    {warningModal.type === 'advance'
                      ? 'Close & Start Next Fiscal Year?'
                      : `Unlock ${warningModal.fy.label} for Editing?`}
                  </h3>
                  <p className="text-[11px] text-[var(--bs-muted)]">
                    Please confirm this accounting period action
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setWarningModal(null)}
                className="rounded-lg p-1 text-[var(--bs-muted)] hover:bg-[var(--bs-surface)] cursor-pointer"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="mt-4 rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-xs leading-relaxed text-[var(--bs-ink)]">
              {warningModal.type === 'advance' ? (
                <>
                  Moving to the next fiscal year will <strong>lock all open previous fiscal years</strong> to protect historical invoices, payments, and ledgers from accidental edits. You can still unlock a closed year later with a warning and audit note.
                </>
              ) : (
                <>
                  Editing records inside a closed fiscal year (<strong>{warningModal.fy.label}</strong>) can affect filed tax reports, opening balances, and audit trails. Lock it again as soon as your correction is complete.
                </>
              )}
            </div>

            {warningModal.type === 'unlock' && (
              <label className="mt-4 block">
                <span className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">
                  Audit Reason (optional)
                </span>
                <input
                  value={unlockReason}
                  onChange={(e) => setUnlockReason(e.target.value)}
                  placeholder="e.g. Correcting invoice GST entry for CA audit"
                  className="bs-card w-full rounded-xl px-3 py-2 text-xs text-[var(--bs-ink)] outline-none"
                />
              </label>
            )}

            <div className="mt-5 flex items-center justify-end gap-2">
              <button
                type="button"
                onClick={() => setWarningModal(null)}
                className="rounded-full border border-[var(--bs-border)] px-4 py-2 text-xs font-semibold text-[var(--bs-muted)] hover:text-[var(--bs-ink)] cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={confirmModal}
                className="inline-flex items-center gap-1.5 rounded-full bg-amber-600 px-4 py-2 text-xs font-bold text-white shadow cursor-pointer hover:bg-amber-700"
              >
                <AlertTriangle className="h-3.5 w-3.5" />
                {warningModal.type === 'advance' ? 'Lock & Start Next FY' : 'I Understand, Unlock'}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
