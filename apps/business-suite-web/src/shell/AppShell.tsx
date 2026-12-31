import React, { useEffect, useRef, useState } from 'react';
import {
  Bell,
  Bot,
  Check,
  ChevronRight,
  LayoutGrid,
  Lock,
  LogOut,
  Menu,
  MessageSquare,
  Monitor,
  Moon,
  Plus,
  RotateCcw,
  Search,
  Sparkles,
  Sun,
  User,
  X,
} from 'lucide-react';
import { AnimatedSegmentedSlider, useTheme, useWorkspace } from '@business-suite/ui';
import { APPS, QUICK_CREATE_ITEMS } from './navigation';
import { CommandPalette } from './CommandPalette';

type RightDrawerTab = 'ai' | 'chat' | 'notifications' | null;

interface AppShellProps {
  currentPath: string;
  onNavigate: (path: string) => void;
  connectionStatus: 'live' | 'offline';
  editMode: boolean;
  onToggleEditMode: (next: boolean) => void;
  onResetLayout: () => void;
  children: React.ReactNode;
}

const RAIL_ORDER_KEY = 'bs_rail_order_v1';
const SUBSIDEBAR_OPEN_KEY = 'bs_subsidebar_open_v1';
const DEFAULT_RAIL_IDS = APPS.slice(0, 6).map((a) => a.id);

export const AppShell: React.FC<AppShellProps> = ({
  currentPath,
  onNavigate,
  connectionStatus,
  editMode,
  onToggleEditMode,
  onResetLayout,
  children,
}) => {
  const {
    mode,
    resolved,
    setMode,
    background,
    subpageNavLayout,
    dockAutoHideOnScroll,
    dockShowAtTop,
    dockShowAtBottom,
  } = useTheme();
  const {
    workspace,
    ownerInitials,
    fiscalYears,
    activeFiscalYear,
    isActiveFiscalYearLocked,
    setActiveFiscalYear,
  } = useWorkspace();
  const [dockScrollHidden, setDockScrollHidden] = useState(false);
  const lastScrollTopRef = useRef(0);
  const mainRef = useRef<HTMLElement | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [quickCreateOpen, setQuickCreateOpen] = useState(false);
  const [themeMenuOpen, setThemeMenuOpen] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const [dockAppMenuOpen, setDockAppMenuOpen] = useState(false);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [rightDrawer, setRightDrawer] = useState<RightDrawerTab>(null);
  const [subSidebarOpen, setSubSidebarOpen] = useState<boolean>(() => {
    try {
      const saved = window.localStorage.getItem(SUBSIDEBAR_OPEN_KEY);
      return saved === null ? true : saved === 'true';
    } catch {
      return true;
    }
  });
  const [dragRailId, setDragRailId] = useState<string | null>(null);
  const [railOrder, setRailOrder] = useState<string[]>(() => {
    try {
      const saved = JSON.parse(window.localStorage.getItem(RAIL_ORDER_KEY) || 'null');
      if (Array.isArray(saved) && saved.length > 0) {
        const valid = saved.filter((id: string) => DEFAULT_RAIL_IDS.includes(id));
        const missing = DEFAULT_RAIL_IDS.filter((id) => !valid.includes(id));
        return [...valid, ...missing];
      }
    } catch {
      // ignore
    }
    return DEFAULT_RAIL_IDS;
  });

  const orderedRailApps = railOrder
    .map((id) => APPS.find((a) => a.id === id))
    .filter((a): a is NonNullable<typeof a> => Boolean(a));

  const moveRailItem = (fromId: string, toId: string) => {
    if (!fromId || fromId === toId) return;
    setRailOrder((prev) => {
      const next = [...prev];
      const fromIdx = next.indexOf(fromId);
      const toIdx = next.indexOf(toId);
      if (fromIdx === -1 || toIdx === -1) return prev;
      const [moved] = next.splice(fromIdx, 1);
      next.splice(toIdx, 0, moved);
      window.localStorage.setItem(RAIL_ORDER_KEY, JSON.stringify(next));
      return next;
    });
  };

  const resetAllLayouts = () => {
    setRailOrder(DEFAULT_RAIL_IDS);
    window.localStorage.removeItem(RAIL_ORDER_KEY);
    onResetLayout();
  };

  const activeApp =
    APPS.find((a) => currentPath.startsWith(`/${a.id}`)) || APPS[0];

  const toggleSubSidebar = (next?: boolean) => {
    setSubSidebarOpen((prev) => {
      const value = typeof next === 'boolean' ? next : !prev;
      try {
        window.localStorage.setItem(SUBSIDEBAR_OPEN_KEY, String(value));
      } catch {
        // ignore
      }
      return value;
    });
  };

  const syncDockVisibilityFromScroll = (el: HTMLElement | null, delta = 0) => {
    if (subpageNavLayout !== 'dock' || !dockAutoHideOnScroll || !el) {
      setDockScrollHidden(false);
      return;
    }
    const current = el.scrollTop;
    const distanceFromBottom = el.scrollHeight - current - el.clientHeight;
    const isScrollable = el.scrollHeight > el.clientHeight + 24;
    const atTop = current <= 24;
    const atBottom = isScrollable && distanceFromBottom <= 32;

    if (atTop) {
      setDockScrollHidden(!dockShowAtTop);
    } else if (atBottom) {
      setDockScrollHidden(!dockShowAtBottom);
    } else if (delta > 6 && current > 40) {
      setDockScrollHidden(true);
    } else if (delta < -6) {
      setDockScrollHidden(false);
    }
  };

  useEffect(() => {
    lastScrollTopRef.current = mainRef.current?.scrollTop ?? 0;
    setDockAppMenuOpen(false);
    syncDockVisibilityFromScroll(mainRef.current, 0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentPath, dockAutoHideOnScroll, dockShowAtTop, dockShowAtBottom, subpageNavLayout]);

  const handleMainScroll = (e: React.UIEvent<HTMLElement>) => {
    const el = e.currentTarget;
    const current = el.scrollTop;
    const delta = current - lastScrollTopRef.current;
    syncDockVisibilityFromScroll(el, delta);
    lastScrollTopRef.current = current;
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'j') {
        e.preventDefault();
        setRightDrawer((prev) => (prev === 'ai' ? null : 'ai'));
      } else if (e.key === 'Escape') {
        setQuickCreateOpen(false);
        setThemeMenuOpen(false);
        setProfileOpen(false);
        setDockAppMenuOpen(false);
        setRightDrawer(null);
        setMobileMenuOpen(false);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <div className="relative flex h-full w-full overflow-hidden bg-[var(--bs-bg)] p-2 sm:p-3 gap-3">
      {/* Custom Background Layer (Gradient or Uploaded Image) */}
      {background.type !== 'none' && (
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 z-0"
          style={
            background.type === 'gradient'
              ? { background: background.value }
              : {
                  backgroundImage: `url(${background.value})`,
                  backgroundSize: 'cover',
                  backgroundPosition: 'center',
                  filter: `blur(${background.blur}px)`,
                  transform: 'scale(1.04)',
                }
          }
        />
      )}
      {background.type === 'image' && background.dim > 0 && (
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 z-0"
          style={{ background: `rgba(0,0,0,${background.dim / 100})` }}
        />
      )}
      {/* Left Floating Theme-Harmonized Rail (Desktop / Tablet) */}
      <aside
        style={{
          background: 'var(--bs-rail-grad, var(--bs-rail))',
          backgroundColor: 'var(--bs-rail)',
          boxShadow: 'var(--bs-shadow-rail)',
        }}
        className="relative z-40 hidden md:flex w-[58px] shrink-0 flex-col items-center justify-between rounded-[26px] py-4 text-white"
      >
        <div className="flex flex-col items-center gap-3">
          {/* Organization Brand Logo (default UCA seal or uploaded logo) */}
          <button
            type="button"
            onClick={() => onNavigate('/billing/dashboard')}
            title={workspace.orgName || workspace.appName}
            style={{ background: 'var(--bs-hero-grad)' }}
            className="flex h-10 w-10 items-center justify-center overflow-hidden rounded-full text-sm font-extrabold tracking-tight text-white shadow-lg cursor-pointer transition hover:scale-105"
          >
            {workspace.logoDataUrl ? (
              <img
                src={workspace.logoDataUrl}
                alt={workspace.orgName || workspace.appName}
                className={`h-full w-full ${
                  workspace.isDefaultLogo ? 'p-1 object-contain brightness-0 invert' : 'object-cover'
                }`}
              />
            ) : (
              workspace.orgShortCode.slice(0, 2).toUpperCase() || ownerInitials
            )}
          </button>

          <nav className="mt-2 flex flex-col items-center gap-2">
            {orderedRailApps.map((app) => {
              const Icon = app.icon;
              const isActive = app.id === activeApp.id;
              return (
                <button
                  key={app.id}
                  type="button"
                  draggable={editMode}
                  onDragStart={() => setDragRailId(app.id)}
                  onDragOver={(e) => {
                    if (editMode) e.preventDefault();
                  }}
                  onDrop={() => {
                    if (editMode && dragRailId) moveRailItem(dragRailId, app.id);
                    setDragRailId(null);
                  }}
                  onDragEnd={() => setDragRailId(null)}
                  title={
                    editMode
                      ? `Drag to reorder ${app.label}`
                      : isActive
                        ? `${app.label} (click to ${subSidebarOpen ? 'hide' : 'show'} ${subpageNavLayout === 'dock' ? 'subpage dock' : 'sidebar'})`
                        : app.label
                  }
                  onClick={() => {
                    if (editMode) return;
                    if (isActive) {
                      toggleSubSidebar();
                    } else {
                      onNavigate(app.path);
                      toggleSubSidebar(true);
                    }
                  }}
                  className={`flex h-10 w-10 items-center justify-center rounded-full transition cursor-pointer ${
                    editMode ? 'bs-jiggle ring-1 ring-white/30' : ''
                  } ${
                    dragRailId === app.id ? 'opacity-50' : ''
                  } ${
                    isActive
                      ? 'bg-[var(--bs-spice)] text-[var(--bs-on-accent,#ffffff)] shadow-md'
                      : 'text-white/65 hover:bg-[var(--bs-rail-hover)] hover:text-white'
                  }`}
                >
                  <Icon className="h-[18px] w-[18px]" />
                </button>
              );
            })}
          </nav>
        </div>

        {/* Bottom Rail: Settings + Profile / Theme Popover */}
        <div className="relative flex flex-col items-center gap-2">
          <button
            type="button"
            title={
              activeApp.id === 'settings'
                ? `Settings (click to ${subSidebarOpen ? 'hide' : 'show'} ${subpageNavLayout === 'dock' ? 'subpage dock' : 'sidebar'})`
                : 'Settings'
            }
            onClick={() => {
              if (activeApp.id === 'settings') {
                toggleSubSidebar();
              } else {
                onNavigate('/settings/billing');
                toggleSubSidebar(true);
              }
            }}
            className={`flex h-10 w-10 items-center justify-center rounded-full transition cursor-pointer ${
              activeApp.id === 'settings'
                ? 'bg-[var(--bs-spice)] text-white'
                : 'text-white/65 hover:bg-[var(--bs-rail-hover)] hover:text-white'
            }`}
          >
            {React.createElement(APPS[6].icon, { className: 'h-[18px] w-[18px]' })}
          </button>

          <button
            type="button"
            title="Account & Theme"
            onClick={() => setProfileOpen((v) => !v)}
            style={{ background: 'var(--bs-avatar-grad, var(--bs-hero-grad))' }}
            className="flex h-10 w-10 items-center justify-center rounded-full border border-white/25 text-xs font-bold text-white cursor-pointer transition hover:scale-105 shadow-md"
          >
            {ownerInitials}
          </button>

          {profileOpen && (
            <>
              <div
                className="fixed inset-0 z-40"
                onClick={() => setProfileOpen(false)}
              />
              <div
                className="bs-card squircle-sm fixed bottom-4 left-[76px] z-50 w-64 p-3 text-[var(--bs-ink)] bs-animate-in shadow-2xl"
                onClick={(e) => e.stopPropagation()}
              >
              <div className="flex items-center gap-2.5 border-b border-[var(--bs-border)] pb-3">
                <div
                  style={{ background: 'var(--bs-avatar-grad, var(--bs-hero-grad))' }}
                  className="flex h-9 w-9 items-center justify-center rounded-full text-xs font-bold text-white"
                >
                  {ownerInitials}
                </div>
                <div className="min-w-0">
                  <div className="truncate text-xs font-bold">{workspace.ownerName || 'Administrator'}</div>
                  <div className="truncate text-[11px] text-[var(--bs-muted)]">
                    {workspace.ownerRole || 'Owner'}
                    {workspace.orgName ? ` · ${workspace.orgName}` : ''}
                  </div>
                </div>
              </div>

              <div className="mt-3">
                <div className="mb-1.5 text-[10px] font-bold uppercase tracking-wider text-[var(--bs-muted)]">
                  Appearance
                </div>
                <div className="grid grid-cols-3 gap-1 rounded-xl bg-[var(--bs-surface)] p-1">
                  {(
                    [
                      ['light', 'Light', Sun],
                      ['dark', 'Dark', Moon],
                      ['system', 'Auto', Monitor],
                    ] as const
                  ).map(([val, label, Icon]) => (
                    <button
                      key={val}
                      type="button"
                      onClick={() => setMode(val)}
                      className={`flex items-center justify-center gap-1 rounded-lg py-1.5 text-[11px] font-semibold transition cursor-pointer ${
                        mode === val
                          ? 'bg-[var(--bs-card)] text-[var(--bs-spice)] shadow-sm'
                          : 'text-[var(--bs-muted)] hover:text-[var(--bs-ink)]'
                      }`}
                    >
                      <Icon className="h-3 w-3" />
                      <span>{label}</span>
                    </button>
                  ))}
                </div>
              </div>

              <div className="mt-2 space-y-0.5 border-t border-[var(--bs-border)] pt-2">
                <button
                  type="button"
                  onClick={() => {
                    onToggleEditMode(!editMode);
                    setProfileOpen(false);
                  }}
                  className={`flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs font-semibold cursor-pointer transition ${
                    editMode
                      ? 'bg-[var(--bs-spice-soft)] text-[var(--bs-spice)]'
                      : 'hover:bg-[var(--bs-surface)] text-[var(--bs-ink)]'
                  }`}
                >
                  <LayoutGrid className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
                  {editMode ? 'Done Editing Layout' : 'Edit Layout'}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onNavigate('/settings/appearance');
                    setProfileOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs font-medium hover:bg-[var(--bs-surface)] cursor-pointer"
                >
                  <Sparkles className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
                  Themes & Backgrounds
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onNavigate('/settings/profile');
                    setProfileOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs font-medium hover:bg-[var(--bs-surface)] cursor-pointer"
                >
                  <User className="h-3.5 w-3.5 text-[var(--bs-muted)]" />
                  Profile & Security
                </button>
                <button
                  type="button"
                  onClick={() => setProfileOpen(false)}
                  className="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs font-medium text-rose-500 hover:bg-rose-500/10 cursor-pointer"
                >
                  <LogOut className="h-3.5 w-3.5" />
                  Sign Out
                </button>
              </div>
            </div>
            </>
          )}
        </div>
      </aside>

      {/* Secondary Collapsible Tree Sidebar (Desktop) */}
      <aside
        aria-hidden={!subSidebarOpen || subpageNavLayout !== 'sidebar'}
        className={`relative z-10 hidden lg:block shrink-0 overflow-hidden transition-[width,opacity,margin] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
          subSidebarOpen && subpageNavLayout === 'sidebar'
            ? 'w-[205px] opacity-100 mr-0'
            : 'w-0 opacity-0 -mr-3 pointer-events-none'
        }`}
      >
        <div
          className={`flex h-full w-[205px] flex-col pt-3 pr-1 transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
            subSidebarOpen && subpageNavLayout === 'sidebar' ? 'translate-x-0' : '-translate-x-3'
          }`}
        >
        <div className="px-2">
          <div className="text-[11px] font-bold uppercase tracking-wider text-[var(--bs-shell-muted,var(--bs-muted))]">
            {workspace.appName || 'Business Suite'}
          </div>
          <div className="mt-0.5 text-lg font-extrabold tracking-tight text-[var(--bs-shell-ink,var(--bs-ink))]">
            {activeApp.label}
          </div>
        </div>

        <nav className="mt-4 flex-1 overflow-y-auto px-1">
          <div className="relative space-y-0.5 border-l border-[var(--bs-shell-border,var(--bs-border))] ml-3 pl-3">
            {activeApp.subpages.map((sub) => {
              const active = currentPath === sub.path;
              return (
                <button
                  key={sub.id}
                  type="button"
                  onClick={() => onNavigate(sub.path)}
                  className={`group relative flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-xs font-semibold transition cursor-pointer ${
                    active
                      ? 'bg-[var(--bs-card)] text-[var(--bs-spice)] shadow-sm ring-1 ring-[var(--bs-border)]'
                      : 'text-[var(--bs-shell-muted,var(--bs-muted))] hover:bg-[var(--bs-shell-hover,var(--bs-surface))] hover:text-[var(--bs-shell-ink,var(--bs-ink))]'
                  }`}
                >
                  <span className="truncate">{sub.label}</span>
                  {active && <ChevronRight className="h-3.5 w-3.5 shrink-0" />}
                </button>
              );
            })}
          </div>
        </nav>

        <div className="mt-3 rounded-2xl border border-[var(--bs-border)] bg-[var(--bs-surface)]/70 p-3 text-[11px]">
          <div className="flex items-center gap-2 font-semibold text-[var(--bs-ink)]">
            <span
              className={`h-2 w-2 rounded-full ${
                connectionStatus === 'live' ? 'bg-emerald-500' : 'bg-amber-500'
              }`}
            />
            {connectionStatus === 'live' ? 'Rust Core Connected' : 'Offline / Sample Mode'}
          </div>
          <div className="mt-1 text-[var(--bs-muted)]">Powered by @business-suite/sdk</div>
        </div>
        </div>
      </aside>

      {/* Main Column: Top Bar + Squircle Workspace */}
      <div className="relative z-10 flex min-w-0 flex-1 flex-col gap-3">
        <header className="flex h-11 sm:h-12 shrink-0 items-center justify-between gap-1.5 sm:gap-2 px-0.5 sm:px-1">
          <div className="flex min-w-0 flex-1 items-center gap-1.5 sm:gap-2">
            <button
              type="button"
              onClick={() => setMobileMenuOpen(true)}
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bs-card md:hidden cursor-pointer"
              aria-label="Open menu"
            >
              <Menu className="h-4 w-4" />
            </button>

            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              className="bs-card flex h-9 sm:h-10 min-w-0 flex-1 max-w-[360px] items-center justify-between gap-2 rounded-full px-3 sm:px-4 text-xs text-[var(--bs-muted)] transition hover:border-[var(--bs-spice)] cursor-pointer overflow-hidden"
            >
              <span className="flex min-w-0 items-center gap-2 truncate">
                <Search className="h-3.5 w-3.5 shrink-0 text-[var(--bs-spice)]" />
                <span className="truncate sm:hidden">Search...</span>
                <span className="hidden truncate sm:inline">Try searching &ldquo;invoices, orders, ledger&rdquo;</span>
              </span>
              <kbd className="hidden sm:inline-flex shrink-0 rounded-md bg-[var(--bs-surface)] px-1.5 py-0.5 text-[10px] font-bold text-[var(--bs-muted)]">
                Ctrl K
              </kbd>
            </button>
          </div>

          <div className="flex shrink-0 items-center gap-1.5 sm:gap-2">
            {/* Active Fiscal Year Switcher */}
            {activeFiscalYear && (
              <div className="hidden sm:flex items-center">
                <label
                  title={
                    isActiveFiscalYearLocked
                      ? `${activeFiscalYear.label} is locked (click Settings to unlock with warning)`
                      : `Active Fiscal Year: ${activeFiscalYear.label}`
                  }
                  className={`bs-card inline-flex h-9 sm:h-10 items-center gap-1.5 rounded-full px-3 text-[11px] font-bold transition ${
                    isActiveFiscalYearLocked
                      ? 'text-amber-600 dark:text-amber-400 ring-1 ring-amber-500/40'
                      : 'text-[var(--bs-ink)]'
                  }`}
                >
                  {isActiveFiscalYearLocked && <Lock className="h-3 w-3 shrink-0" />}
                  <select
                    aria-label="Active fiscal year"
                    value={activeFiscalYear.id}
                    onChange={(e) => setActiveFiscalYear(e.target.value)}
                    className="bg-transparent outline-none cursor-pointer pr-0.5 font-bold"
                  >
                    {fiscalYears.map((fy) => (
                      <option key={fy.id} value={fy.id} className="bg-[var(--bs-card)] text-[var(--bs-ink)]">
                        {fy.label}{fy.status === 'locked' ? ' (Locked)' : ''}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            )}

            {/* Theme switcher (Light / Dark / System) */}
            <div className="relative shrink-0">
              <button
                type="button"
                onClick={() => {
                  setThemeMenuOpen((v) => !v);
                  setQuickCreateOpen(false);
                }}
                title={
                  mode === 'system'
                    ? `Theme: System (${resolved === 'dark' ? 'Dark' : 'Light'})`
                    : `Theme: ${mode === 'dark' ? 'Dark' : 'Light'}`
                }
                aria-expanded={themeMenuOpen}
                aria-haspopup="menu"
                className={`bs-card flex h-9 w-9 sm:h-10 sm:w-10 shrink-0 items-center justify-center rounded-full transition cursor-pointer ${
                  themeMenuOpen
                    ? 'text-[var(--bs-spice)] ring-1 ring-[var(--bs-spice)]'
                    : 'text-[var(--bs-muted)] hover:text-[var(--bs-spice)]'
                }`}
              >
                {mode === 'system' ? (
                  <Monitor className="h-4 w-4" />
                ) : mode === 'dark' ? (
                  <Moon className="h-4 w-4" />
                ) : (
                  <Sun className="h-4 w-4" />
                )}
              </button>

              {themeMenuOpen && (
                <>
                  <div
                    className="fixed inset-0 z-40"
                    onClick={() => setThemeMenuOpen(false)}
                  />
                  <div
                    role="menu"
                    className="bs-card squircle-sm absolute right-0 top-12 z-50 w-40 p-1.5 bs-animate-in shadow-2xl"
                    onClick={(e) => e.stopPropagation()}
                  >
                    {(
                      [
                        ['light', 'Light', Sun],
                        ['dark', 'Dark', Moon],
                        ['system', 'System', Monitor],
                      ] as const
                    ).map(([val, label, Icon]) => {
                      const active = mode === val;
                      return (
                        <button
                          key={val}
                          type="button"
                          role="menuitemradio"
                          aria-checked={active}
                          onClick={() => {
                            setMode(val);
                            setThemeMenuOpen(false);
                          }}
                          className={`flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-xs font-semibold transition cursor-pointer ${
                            active
                              ? 'bg-[var(--bs-spice-soft)] text-[var(--bs-spice)]'
                              : 'text-[var(--bs-ink)] hover:bg-[var(--bs-surface)]'
                          }`}
                        >
                          <span className="flex items-center gap-2">
                            <Icon className="h-3.5 w-3.5" />
                            {label}
                          </span>
                          {active && <Check className="h-3.5 w-3.5" />}
                        </button>
                      );
                    })}
                  </div>
                </>
              )}
            </div>

            {/* Notifications */}
            <button
              type="button"
              title="Notifications & Activity"
              onClick={() => setRightDrawer((d) => (d === 'notifications' ? null : 'notifications'))}
              className={`relative bs-card flex h-9 w-9 sm:h-10 sm:w-10 shrink-0 items-center justify-center rounded-full transition cursor-pointer ${
                rightDrawer === 'notifications'
                  ? 'text-[var(--bs-spice)] ring-1 ring-[var(--bs-spice)]'
                  : 'text-[var(--bs-muted)] hover:text-[var(--bs-ink)]'
              }`}
            >
              <Bell className="h-4 w-4" />
              <span className="absolute right-2 top-2 sm:right-2.5 sm:top-2.5 h-2 w-2 rounded-full bg-[var(--bs-spice)]" />
            </button>

            {/* AI / Chat Drawer Trigger */}
            <button
              type="button"
              title="AI Assistant & Chat (Ctrl+J)"
              onClick={() => setRightDrawer((d) => (d === 'ai' ? null : 'ai'))}
              className={`bs-card flex h-9 w-9 sm:w-auto sm:h-10 shrink-0 items-center justify-center gap-1.5 rounded-full sm:px-3.5 text-xs font-semibold transition cursor-pointer ${
                rightDrawer === 'ai' || rightDrawer === 'chat'
                  ? 'bg-[var(--bs-spice-soft)] text-[var(--bs-spice)] ring-1 ring-[var(--bs-spice)]'
                  : 'text-[var(--bs-ink)] hover:text-[var(--bs-spice)]'
              }`}
            >
              <Sparkles className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
              <span className="hidden sm:inline">Assistant</span>
            </button>

            {/* Spice-Orange Quick Create (+) */}
            <div className="relative shrink-0">
              <button
                type="button"
                title="Quick Create"
                onClick={() => setQuickCreateOpen((v) => !v)}
                style={{ background: 'var(--bs-hero-grad)' }}
                className="flex h-9 w-9 sm:h-10 sm:w-10 items-center justify-center rounded-full text-[var(--bs-on-hero,#ffffff)] shadow-md transition hover:scale-105 cursor-pointer"
              >
                <Plus className="h-4 w-4" />
              </button>

              {quickCreateOpen && (
                <div className="bs-card squircle-sm absolute right-0 top-12 z-50 w-56 p-1.5 bs-animate-in">
                  {QUICK_CREATE_ITEMS.map((item) => (
                    <button
                      key={item.label}
                      type="button"
                      onClick={() => {
                        onNavigate(item.path);
                        setQuickCreateOpen(false);
                      }}
                      className="flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-xs font-semibold text-[var(--bs-ink)] hover:bg-[var(--bs-spice-soft)] cursor-pointer"
                    >
                      <span>{item.label}</span>
                      <span className="text-[10px] font-medium text-[var(--bs-muted)]">{item.hint}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
        </header>

        {/* Tablet Subpage Pill Strip (768px–1023px, when tree sidebar is collapsed) */}
        {subpageNavLayout === 'sidebar' && (
          <nav
            aria-label={`${activeApp.label} subpages`}
            className="no-scrollbar hidden md:flex lg:hidden shrink-0 items-center gap-1.5 overflow-x-auto px-1 pb-0.5"
          >
            {activeApp.subpages.map((sub) => {
              const active = currentPath === sub.path;
              return (
                <button
                  key={sub.id}
                  type="button"
                  onClick={() => onNavigate(sub.path)}
                  className={`shrink-0 whitespace-nowrap rounded-full px-3.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
                    active
                      ? 'bg-[var(--bs-spice)] text-[var(--bs-on-accent,#ffffff)] shadow-sm'
                      : 'bs-card text-[var(--bs-muted)] hover:text-[var(--bs-ink)]'
                  }`}
                >
                  {sub.label}
                </button>
              );
            })}
          </nav>
        )}

        {/* Floating Edit Mode Banner */}
        {editMode && (
          <div className="bs-card flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-full px-4 py-2 text-xs ring-1 ring-[var(--bs-spice)] bs-animate-in">
            <span className="font-semibold text-[var(--bs-ink)]">
              Edit Mode — drag side dock icons or dashboard tiles to reorder, or toggle tile width
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={resetAllLayouts}
                className="inline-flex items-center gap-1 rounded-full border border-[var(--bs-border)] px-3 py-1 text-[11px] font-semibold text-[var(--bs-muted)] hover:text-[var(--bs-ink)] cursor-pointer"
              >
                <RotateCcw className="h-3 w-3" />
                Reset
              </button>
              <button
                type="button"
                onClick={() => onToggleEditMode(false)}
                className="inline-flex items-center gap-1 rounded-full bg-[var(--bs-spice)] px-3.5 py-1 text-[11px] font-bold text-[var(--bs-on-accent,#ffffff)] cursor-pointer"
              >
                <Check className="h-3 w-3" />
                Done
              </button>
            </div>
          </div>
        )}

        {/* Scrollable Main Squircle Workspace */}
        <div className="relative flex min-h-0 flex-1 flex-col">
          <main
            ref={mainRef}
            onScroll={handleMainScroll}
            className={`bs-card squircle min-h-0 flex-1 overflow-y-auto overflow-x-hidden p-3.5 sm:p-5 lg:p-6 pb-24 ${
              subpageNavLayout === 'dock' && subSidebarOpen && !dockScrollHidden
                ? 'md:pb-24'
                : 'md:pb-6'
            }`}
          >
            {isActiveFiscalYearLocked && (
              <div className="mb-4 flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-500/35 bg-amber-500/10 px-4 py-2.5 text-xs text-[var(--bs-ink)]">
                <div className="flex items-center gap-2 font-semibold">
                  <Lock className="h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
                  <span>
                    <strong>{activeFiscalYear.label}</strong> is locked ({activeFiscalYear.startDate} to {activeFiscalYear.endDate}). Records are read-only until unlocked with a warning.
                  </span>
                </div>
                <button
                  type="button"
                  onClick={() => onNavigate('/settings/workspace')}
                  className="shrink-0 rounded-full bg-amber-600 px-3 py-1 text-[11px] font-bold text-white hover:bg-amber-700 cursor-pointer"
                >
                  Unlock in Settings
                </button>
              </div>
            )}
            {children}
          </main>

          {/* Bottom Floating Subpage Dock (Desktop & Tablet when enabled in Settings) */}
          {subpageNavLayout === 'dock' && (
            <>
              {dockAppMenuOpen && (
                <div
                  className="fixed inset-0 z-20"
                  onClick={() => setDockAppMenuOpen(false)}
                />
              )}
              <div
                aria-hidden={!subSidebarOpen || dockScrollHidden}
                className={`pointer-events-none absolute inset-x-4 bottom-4 z-30 hidden md:flex justify-center transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
                  subSidebarOpen && !dockScrollHidden
                    ? 'translate-y-0 opacity-100 scale-100'
                    : 'translate-y-6 opacity-0 scale-95'
                }`}
              >
                <div className="pointer-events-auto relative flex max-w-full flex-col overflow-hidden rounded-[26px] border border-[var(--bs-border)] bg-[var(--bs-card)]/92 shadow-2xl backdrop-blur-md transition-[border-radius,box-shadow,transform] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]">
                  {/* Expandable main-page drawer INSIDE the dock so the dock grows upward */}
                  <div
                    role="menu"
                    aria-hidden={!dockAppMenuOpen || !subSidebarOpen || dockScrollHidden}
                    className={`grid transition-[grid-template-rows,opacity] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
                      dockAppMenuOpen && subSidebarOpen && !dockScrollHidden
                        ? 'grid-rows-[1fr] opacity-100'
                        : 'grid-rows-[0fr] opacity-0 pointer-events-none'
                    }`}
                  >
                    <div className="overflow-hidden">
                      <div
                        className={`px-2.5 pt-2.5 pb-2 border-b border-[var(--bs-border)] transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
                          dockAppMenuOpen ? 'translate-y-0' : 'translate-y-3'
                        }`}
                      >
                        <div className="mb-1.5 flex items-center justify-between px-2">
                          <span className="text-[10px] font-bold uppercase tracking-wider text-[var(--bs-muted)]">
                            {workspace.appName || 'Business Suite'}
                          </span>
                          <span className="text-[10px] font-medium text-[var(--bs-muted)]">
                            Switch App
                          </span>
                        </div>

                        <div className="grid grid-cols-2 sm:grid-cols-3 gap-1">
                          {[...orderedRailApps, ...(APPS[6] ? [APPS[6]] : [])].map((app, idx) => {
                            const Icon = app.icon;
                            const active = app.id === activeApp.id;
                            return (
                              <button
                                key={app.id}
                                type="button"
                                role="menuitem"
                                style={{
                                  transitionDelay: dockAppMenuOpen ? `${Math.min(idx * 25, 140)}ms` : '0ms',
                                }}
                                onClick={() => {
                                  setDockAppMenuOpen(false);
                                  setDockScrollHidden(false);
                                  onNavigate(app.id === 'settings' ? '/settings/billing' : app.path);
                                }}
                                className={`flex items-center gap-2 rounded-xl px-2.5 py-2 text-left text-xs font-semibold transition-all duration-250 ease-[cubic-bezier(0.22,1,0.36,1)] cursor-pointer ${
                                  dockAppMenuOpen ? 'translate-y-0 opacity-100' : 'translate-y-2 opacity-0'
                                } ${
                                  active
                                    ? 'bg-[var(--bs-spice-soft)] text-[var(--bs-spice)]'
                                    : 'text-[var(--bs-ink)] hover:bg-[var(--bs-surface)]'
                                }`}
                              >
                                <Icon className="h-3.5 w-3.5 shrink-0" />
                                <span className="truncate">{app.label}</span>
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    </div>
                  </div>

                  {/* Base dock bar */}
                  <nav
                    aria-label={`${activeApp.label} subpages dock`}
                    className="no-scrollbar flex max-w-full items-center gap-1.5 overflow-x-auto px-2 py-1.5"
                  >
                    <button
                      type="button"
                      aria-expanded={dockAppMenuOpen}
                      aria-haspopup="menu"
                      title="Switch main app"
                      onClick={() => setDockAppMenuOpen((v) => !v)}
                      className={`inline-flex shrink-0 items-center rounded-full px-3 py-1.5 text-[10px] font-extrabold uppercase tracking-wider transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] cursor-pointer border-r border-[var(--bs-border)] pr-3.5 mr-0.5 ${
                        dockAppMenuOpen
                          ? 'bg-[var(--bs-spice)] text-[var(--bs-on-accent,#ffffff)] shadow-sm -translate-y-px border-r-transparent'
                          : 'text-[var(--bs-muted)] hover:bg-[var(--bs-surface)] hover:text-[var(--bs-ink)]'
                      }`}
                    >
                      {activeApp.label}
                    </button>
                    <AnimatedSegmentedSlider
                      ariaLabel={`${activeApp.label} subpages`}
                      options={activeApp.subpages.map((sub) => ({
                        id: sub.path,
                        label: sub.label,
                      }))}
                      value={
                        activeApp.subpages.some((s) => s.path === currentPath)
                          ? currentPath
                          : activeApp.subpages[0]?.path || ''
                      }
                      onChange={(path) => {
                        setDockAppMenuOpen(false);
                        setDockScrollHidden(false);
                        onNavigate(path);
                      }}
                      itemClassName="px-3.5 py-2 text-xs"
                      indicatorClassName="bg-[var(--bs-spice)] shadow-md"
                      activeTextClassName="text-[var(--bs-on-accent,#ffffff)] font-semibold"
                      inactiveTextClassName="text-[var(--bs-muted)] hover:text-[var(--bs-ink)]"
                    />
                  </nav>
                </div>
              </div>
            </>
          )}
        </div>
      </div>

      {/* Permanent Right Slide-Over Drawer: AI Assistant / Chat / Notifications */}
      {rightDrawer && (
        <aside className="bs-card squircle fixed inset-y-3 right-3 z-40 flex w-[340px] max-w-[calc(100vw-24px)] flex-col overflow-hidden bs-animate-in xl:static xl:inset-auto xl:z-auto">
          <div className="flex items-center justify-between border-b border-[var(--bs-border)] px-4 py-3">
            <div className="flex items-center gap-1 rounded-full bg-[var(--bs-surface)] p-1">
              {(
                [
                  ['ai', 'AI', Bot],
                  ['chat', 'Chat', MessageSquare],
                  ['notifications', 'Alerts', Bell],
                ] as const
              ).map(([tab, label, Icon]) => (
                <button
                  key={tab}
                  type="button"
                  onClick={() => setRightDrawer(tab)}
                  className={`flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold transition cursor-pointer ${
                    rightDrawer === tab
                      ? 'bg-[var(--bs-card)] text-[var(--bs-spice)] shadow-sm'
                      : 'text-[var(--bs-muted)] hover:text-[var(--bs-ink)]'
                  }`}
                >
                  <Icon className="h-3 w-3" />
                  {label}
                </button>
              ))}
            </div>
            <button
              type="button"
              onClick={() => setRightDrawer(null)}
              className="rounded-lg p-1 text-[var(--bs-muted)] hover:bg-[var(--bs-surface)] cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-4 text-xs">
            {rightDrawer === 'ai' && (
              <div className="space-y-3">
                <div
                  style={{ background: 'var(--bs-hero-grad)' }}
                  className="squircle-sm p-4 text-white"
                >
                  <div className="text-xs font-bold">Business Suite Assistant</div>
                  <p className="mt-1 text-[11px] text-white/85">
                    Always available beside your invoices, orders, and ledger without losing form state.
                  </p>
                </div>
                <div className="rounded-2xl bg-[var(--bs-surface)] p-3 text-[var(--bs-muted)]">
                  Ask things like &ldquo;Who has the highest overdue balance?&rdquo; or &ldquo;Summarize this month&rsquo;s sales.&rdquo;
                </div>
              </div>
            )}
            {rightDrawer === 'chat' && (
              <div className="space-y-3 text-[var(--bs-muted)]">
                <div className="rounded-2xl bg-[var(--bs-surface)] p-4 text-center">
                  Team & dispatch chat slot — ready to connect to realtime SSE / WebSocket.
                </div>
              </div>
            )}
            {rightDrawer === 'notifications' && (
              <div className="space-y-2.5">
                <div className="rounded-2xl border border-[var(--bs-border)] p-3">
                  <div className="font-semibold text-[var(--bs-ink)]">Shell Ready</div>
                  <div className="mt-0.5 text-[var(--bs-muted)]">
                    Dune Light/Dark theme, Command Palette (Ctrl+K), and @business-suite/sdk are live.
                  </div>
                </div>
                <div className="rounded-2xl border border-[var(--bs-border)] p-3">
                  <div className="font-semibold text-[var(--bs-ink)]">Activity Stream</div>
                  <div className="mt-0.5 text-[var(--bs-muted)]">
                    Portal read receipts, Razorpay settlements, and overdue alerts will appear here.
                  </div>
                </div>
              </div>
            )}
          </div>
        </aside>
      )}

      {/* Mobile Slide-Over Menu */}
      {mobileMenuOpen && (
        <div
          className="fixed inset-0 z-50 flex bg-black/50 backdrop-blur-sm md:hidden"
          onClick={() => setMobileMenuOpen(false)}
        >
          <div
            className="bs-card h-full w-72 overflow-y-auto p-4 bs-animate-in"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-4 flex items-center justify-between">
              <div className="font-extrabold text-[var(--bs-ink)]">Business Suite</div>
              <button type="button" onClick={() => setMobileMenuOpen(false)}>
                <X className="h-4 w-4" />
              </button>
            </div>
            {APPS.map((app) => (
              <div key={app.id} className="mb-3">
                <div className="mb-1 px-2 text-[10px] font-bold uppercase tracking-wider text-[var(--bs-muted)]">
                  {app.label}
                </div>
                {app.subpages.map((sub) => (
                  <button
                    key={sub.id}
                    type="button"
                    onClick={() => {
                      onNavigate(sub.path);
                      setMobileMenuOpen(false);
                    }}
                    className={`block w-full rounded-xl px-3 py-2 text-left text-xs font-semibold ${
                      currentPath === sub.path
                        ? 'bg-[var(--bs-spice-soft)] text-[var(--bs-spice)]'
                        : 'text-[var(--bs-ink)]'
                    }`}
                  >
                    {sub.label}
                  </button>
                ))}
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Mobile Floating Bottom Dock */}
      <nav
        style={{
          background: 'var(--bs-rail-grad, var(--bs-rail))',
          backgroundColor: 'var(--bs-rail)',
          boxShadow: 'var(--bs-shadow-rail)',
        }}
        className="fixed bottom-[max(12px,env(safe-area-inset-bottom))] left-1/2 z-30 flex max-w-[calc(100vw-24px)] -translate-x-1/2 items-center gap-1 rounded-full px-2.5 py-1.5 text-white md:hidden"
      >
        {APPS.slice(0, 5).map((app) => {
          const Icon = app.icon;
          const active = app.id === activeApp.id;
          return (
            <button
              key={app.id}
              type="button"
              onClick={() => onNavigate(app.path)}
              className={`flex h-9 w-9 items-center justify-center rounded-full transition ${
                active ? 'bg-[var(--bs-spice)] text-white' : 'text-white/65'
              }`}
            >
              <Icon className="h-4 w-4" />
            </button>
          );
        })}
      </nav>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNavigate={onNavigate}
      />
    </div>
  );
};
