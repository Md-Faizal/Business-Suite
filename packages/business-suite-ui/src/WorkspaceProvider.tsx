import React, { createContext, useContext, useMemo, useState } from 'react';

export interface WorkspaceConfig {
  appName: string;
  orgName: string;
  orgShortCode: string;
  ownerName: string;
  ownerRole: string;
  logoDataUrl: string | null;
  isDefaultLogo: boolean;
}

export interface FiscalYearRecord {
  id: string;
  label: string;
  startDate: string;
  endDate: string;
  status: 'open' | 'locked';
  lockedAt?: string;
  unlockedReason?: string;
}

interface WorkspaceContextValue {
  workspace: WorkspaceConfig;
  ownerInitials: string;
  fiscalYearStartMonth: number;
  fiscalYears: FiscalYearRecord[];
  activeFiscalYearId: string;
  activeFiscalYear: FiscalYearRecord;
  isActiveFiscalYearLocked: boolean;
  updateWorkspace: (patch: Partial<WorkspaceConfig>) => void;
  setCustomLogo: (dataUrl: string) => void;
  resetLogoToDefault: () => void;
  clearLogoToMonogram: () => void;
  setActiveFiscalYear: (id: string) => void;
  setFiscalYearStartMonth: (month: number) => void;
  advanceToNextFiscalYear: () => FiscalYearRecord;
  lockFiscalYear: (id: string) => void;
  unlockFiscalYear: (id: string, reason: string) => void;
}

const WORKSPACE_KEY = 'bs_workspace_config_v1';
const FY_START_MONTH_KEY = 'bs_fy_start_month_v1';
const FY_LIST_KEY = 'bs_fiscal_years_v1';
const FY_ACTIVE_KEY = 'bs_active_fy_v1';

export const DEFAULT_LOGO_URL = '/brand-logo.svg';

const DEFAULT_WORKSPACE: WorkspaceConfig = {
  appName: 'Business Suite',
  orgName: '',
  orgShortCode: 'BS',
  ownerName: 'Administrator',
  ownerRole: 'Owner',
  logoDataUrl: DEFAULT_LOGO_URL,
  isDefaultLogo: true,
};

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function lastDayOfMonth(year: number, month1Based: number): number {
  return new Date(year, month1Based, 0).getDate();
}

export function computeFiscalYearForDate(date: Date, startMonth: number): FiscalYearRecord {
  const m = date.getMonth() + 1;
  const y = date.getFullYear();
  const startYear = startMonth === 1 ? y : m >= startMonth ? y : y - 1;
  const endYear = startMonth === 1 ? startYear : startYear + 1;
  const endMonth = startMonth === 1 ? 12 : startMonth - 1;
  const endDay = lastDayOfMonth(endYear, endMonth);
  const shortEnd = String(endYear).slice(-2);
  const id = startMonth === 1 ? `${startYear}` : `${startYear}-${shortEnd}`;
  return {
    id,
    label: `FY ${id}`,
    startDate: `${startYear}-${pad2(startMonth)}-01`,
    endDate: `${endYear}-${pad2(endMonth)}-${pad2(endDay)}`,
    status: 'open',
  };
}

function buildNextFiscalYear(current: FiscalYearRecord, startMonth: number): FiscalYearRecord {
  const currentStartYear = parseInt(current.startDate.slice(0, 4), 10) || new Date().getFullYear();
  const nextStart = new Date(currentStartYear + 1, startMonth - 1, 1);
  return computeFiscalYearForDate(nextStart, startMonth);
}

function buildInitialFiscalYears(startMonth: number): FiscalYearRecord[] {
  const current = computeFiscalYearForDate(new Date(), startMonth);
  const currentStartYear = parseInt(current.startDate.slice(0, 4), 10);
  const prev = {
    ...computeFiscalYearForDate(new Date(currentStartYear - 1, startMonth - 1, 1), startMonth),
    status: 'locked' as const,
    lockedAt: `${current.startDate}T00:00:00.000Z`,
  };
  return [current, prev];
}

function getInitials(name: string, fallback = 'AD'): string {
  const parts = (name || '').trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return fallback;
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

const WorkspaceContext = createContext<WorkspaceContextValue>({
  workspace: DEFAULT_WORKSPACE,
  ownerInitials: 'AD',
  fiscalYearStartMonth: 4,
  fiscalYears: buildInitialFiscalYears(4),
  activeFiscalYearId: computeFiscalYearForDate(new Date(), 4).id,
  activeFiscalYear: computeFiscalYearForDate(new Date(), 4),
  isActiveFiscalYearLocked: false,
  updateWorkspace: () => {},
  setCustomLogo: () => {},
  resetLogoToDefault: () => {},
  clearLogoToMonogram: () => {},
  setActiveFiscalYear: () => {},
  setFiscalYearStartMonth: () => {},
  advanceToNextFiscalYear: () => computeFiscalYearForDate(new Date(), 4),
  lockFiscalYear: () => {},
  unlockFiscalYear: () => {},
});

export const WorkspaceProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [workspace, setWorkspace] = useState<WorkspaceConfig>(() => {
    if (typeof window === 'undefined') return DEFAULT_WORKSPACE;
    try {
      const saved = JSON.parse(window.localStorage.getItem(WORKSPACE_KEY) || 'null');
      if (saved && typeof saved === 'object') {
        return { ...DEFAULT_WORKSPACE, ...saved };
      }
    } catch {
      // ignore
    }
    return DEFAULT_WORKSPACE;
  });

  const [fiscalYearStartMonth, setFiscalYearStartMonthState] = useState<number>(() => {
    if (typeof window === 'undefined') return 4;
    const saved = Number(window.localStorage.getItem(FY_START_MONTH_KEY));
    return saved >= 1 && saved <= 12 ? saved : 4;
  });

  const [fiscalYears, setFiscalYears] = useState<FiscalYearRecord[]>(() => {
    if (typeof window === 'undefined') return buildInitialFiscalYears(4);
    try {
      const saved = JSON.parse(window.localStorage.getItem(FY_LIST_KEY) || 'null');
      if (Array.isArray(saved) && saved.length > 0) return saved;
    } catch {
      // ignore
    }
    return buildInitialFiscalYears(fiscalYearStartMonth);
  });

  const [activeFiscalYearId, setActiveFiscalYearId] = useState<string>(() => {
    if (typeof window === 'undefined') return computeFiscalYearForDate(new Date(), 4).id;
    return (
      window.localStorage.getItem(FY_ACTIVE_KEY) ||
      computeFiscalYearForDate(new Date(), fiscalYearStartMonth).id
    );
  });

  const persistWorkspace = (next: WorkspaceConfig) => {
    setWorkspace(next);
    try {
      window.localStorage.setItem(WORKSPACE_KEY, JSON.stringify(next));
    } catch {
      // ignore quota errors
    }
  };

  const persistFiscalYears = (next: FiscalYearRecord[]) => {
    setFiscalYears(next);
    try {
      window.localStorage.setItem(FY_LIST_KEY, JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const updateWorkspace = (patch: Partial<WorkspaceConfig>) => {
    persistWorkspace({ ...workspace, ...patch });
  };

  const setCustomLogo = (dataUrl: string) => {
    persistWorkspace({ ...workspace, logoDataUrl: dataUrl, isDefaultLogo: false });
  };

  const resetLogoToDefault = () => {
    persistWorkspace({ ...workspace, logoDataUrl: DEFAULT_LOGO_URL, isDefaultLogo: true });
  };

  const clearLogoToMonogram = () => {
    persistWorkspace({ ...workspace, logoDataUrl: null, isDefaultLogo: false });
  };

  const setActiveFiscalYear = (id: string) => {
    setActiveFiscalYearId(id);
    try {
      window.localStorage.setItem(FY_ACTIVE_KEY, id);
    } catch {
      // ignore
    }
  };

  const setFiscalYearStartMonth = (month: number) => {
    const safe = Math.max(1, Math.min(12, Math.round(month)));
    setFiscalYearStartMonthState(safe);
    try {
      window.localStorage.setItem(FY_START_MONTH_KEY, String(safe));
    } catch {
      // ignore
    }
    const rebuilt = buildInitialFiscalYears(safe);
    persistFiscalYears(rebuilt);
    setActiveFiscalYear(rebuilt[0].id);
  };

  const advanceToNextFiscalYear = () => {
    const sorted = [...fiscalYears].sort((a, b) => b.startDate.localeCompare(a.startDate));
    const latest = sorted[0] || computeFiscalYearForDate(new Date(), fiscalYearStartMonth);
    const nextFy = buildNextFiscalYear(latest, fiscalYearStartMonth);
    const nowIso = new Date().toISOString();
    const lockedExisting = fiscalYears.map((fy) =>
      fy.status === 'open' ? { ...fy, status: 'locked' as const, lockedAt: nowIso } : fy
    );
    const exists = lockedExisting.some((fy) => fy.id === nextFy.id);
    const nextList = exists
      ? lockedExisting.map((fy) => (fy.id === nextFy.id ? { ...fy, status: 'open' as const } : fy))
      : [nextFy, ...lockedExisting];
    persistFiscalYears(nextList);
    setActiveFiscalYear(nextFy.id);
    return nextFy;
  };

  const lockFiscalYear = (id: string) => {
    const nowIso = new Date().toISOString();
    persistFiscalYears(
      fiscalYears.map((fy) =>
        fy.id === id ? { ...fy, status: 'locked', lockedAt: nowIso, unlockedReason: undefined } : fy
      )
    );
  };

  const unlockFiscalYear = (id: string, reason: string) => {
    persistFiscalYears(
      fiscalYears.map((fy) =>
        fy.id === id
          ? {
              ...fy,
              status: 'open',
              unlockedReason: reason.trim() || 'Manual override from settings',
            }
          : fy
      )
    );
  };

  const activeFiscalYear = useMemo(
    () => fiscalYears.find((fy) => fy.id === activeFiscalYearId) || fiscalYears[0],
    [fiscalYears, activeFiscalYearId]
  );

  const ownerInitials = useMemo(
    () => getInitials(workspace.ownerName, workspace.orgShortCode.slice(0, 2).toUpperCase() || 'BS'),
    [workspace.ownerName, workspace.orgShortCode]
  );

  return (
    <WorkspaceContext.Provider
      value={{
        workspace,
        ownerInitials,
        fiscalYearStartMonth,
        fiscalYears,
        activeFiscalYearId: activeFiscalYear?.id || activeFiscalYearId,
        activeFiscalYear,
        isActiveFiscalYearLocked: activeFiscalYear?.status === 'locked',
        updateWorkspace,
        setCustomLogo,
        resetLogoToDefault,
        clearLogoToMonogram,
        setActiveFiscalYear,
        setFiscalYearStartMonth,
        advanceToNextFiscalYear,
        lockFiscalYear,
        unlockFiscalYear,
      }}
    >
      {children}
    </WorkspaceContext.Provider>
  );
};

export const useWorkspace = () => useContext(WorkspaceContext);
