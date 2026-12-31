import React, { createContext, useContext, useEffect, useState } from 'react';

export type ThemeMode = 'light' | 'dark' | 'system';
export type SubpageNavLayout = 'sidebar' | 'dock';

export interface ThemePalette {
  id: string;
  name: string;
  description: string;
  accent: string;
  accent2: string;
  sand: string;
  lightBg: string;
  darkBg: string;
  heroGrad: string;
  custom?: boolean;
}

export interface BackgroundConfig {
  type: 'none' | 'gradient' | 'image';
  value: string;
  blur: number;
  dim: number;
}

export const PREMADE_THEMES: ThemePalette[] = [
  {
    id: 'dune',
    name: 'Dune Spice',
    description: 'Obsidian, warm sand & spice orange',
    accent: '#e05a1e',
    accent2: '#f59e0b',
    sand: '#c8a57d',
    lightBg: '#f5f3ef',
    darkBg: '#090807',
    heroGrad: 'linear-gradient(145deg, #e05a1e 0%, #c94814 55%, #8f310c 100%)',
  },
  {
    id: 'violet-lime',
    name: 'Codename Violet',
    description: 'Electric violet & lime highlights',
    accent: '#5b3fe0',
    accent2: '#d6f36a',
    sand: '#9a96b3',
    lightBg: '#dedcec',
    darkBg: '#0e0b1f',
    heroGrad: 'linear-gradient(145deg, #5b3fe0 0%, #4328b8 58%, #281575 100%)',
  },
  {
    id: 'arrakis-ember',
    name: 'Arrakis Ember',
    description: 'Crimson terracotta & molten gold',
    accent: '#dc2626',
    accent2: '#fb923c',
    sand: '#d6a488',
    lightBg: '#f7f1ee',
    darkBg: '#0d0707',
    heroGrad: 'linear-gradient(145deg, #dc2626 0%, #b91c1c 55%, #7f1d1d 100%)',
  },
  {
    id: 'emerald-sage',
    name: 'Caladan Sage',
    description: 'Deep emerald & misty botanical tones',
    accent: '#059669',
    accent2: '#34d399',
    sand: '#94b4a8',
    lightBg: '#eef5f2',
    darkBg: '#070f0c',
    heroGrad: 'linear-gradient(145deg, #059669 0%, #047857 55%, #064e3b 100%)',
  },
  {
    id: 'ocean-slate',
    name: 'Oceanic Slate',
    description: 'Crisp indigo, cyan & cool slate',
    accent: '#2563eb',
    accent2: '#06b6d4',
    sand: '#8da4c2',
    lightBg: '#eff3f8',
    darkBg: '#080c14',
    heroGrad: 'linear-gradient(145deg, #2563eb 0%, #1d4ed8 55%, #1e3a8a 100%)',
  },
  {
    id: 'rose-dusk',
    name: 'Rose Dusk',
    description: 'Velvet plum, rose quartz & champagne',
    accent: '#e11d48',
    accent2: '#f472b6',
    sand: '#c9a7b2',
    lightBg: '#f8f0f3',
    darkBg: '#12080d',
    heroGrad: 'linear-gradient(145deg, #e11d48 0%, #be123c 55%, #881337 100%)',
  },
  {
    id: 'pure-mono',
    name: 'Pure Mono',
    description: 'Minimal black & white monochrome',
    accent: '#18181b',
    accent2: '#52525b',
    sand: '#a1a1aa',
    lightBg: '#f4f4f5',
    darkBg: '#09090b',
    heroGrad: 'linear-gradient(145deg, #27272a 0%, #18181b 60%, #09090b 100%)',
  },
  {
    id: 'slate-pro',
    name: 'Slate Pro',
    description: 'Clean neutral gray & cool steel',
    accent: '#475569',
    accent2: '#64748b',
    sand: '#94a3b8',
    lightBg: '#f1f5f9',
    darkBg: '#0f172a',
    heroGrad: 'linear-gradient(145deg, #475569 0%, #334155 58%, #1e293b 100%)',
  },
  {
    id: 'cobalt-clean',
    name: 'Cobalt Clean',
    description: 'Plain crisp white/dark with pure blue',
    accent: '#2563eb',
    accent2: '#3b82f6',
    sand: '#93c5fd',
    lightBg: '#f8fafc',
    darkBg: '#0a0f1c',
    heroGrad: 'linear-gradient(145deg, #2563eb 0%, #1d4ed8 60%, #1e3a8a 100%)',
  },
  {
    id: 'graphite-silver',
    name: 'Graphite',
    description: 'Subtle studio charcoal & silver',
    accent: '#71717a',
    accent2: '#a1a1aa',
    sand: '#d4d4d8',
    lightBg: '#f7f7f8',
    darkBg: '#111113',
    heroGrad: 'linear-gradient(145deg, #52525b 0%, #3f3f46 58%, #27272a 100%)',
  },
];

export const PREMADE_BACKGROUNDS: Array<{
  id: string;
  label: string;
  tone: 'light' | 'dark';
  value: string;
}> = [
  {
    id: 'dune-dusk',
    label: 'Dune Dusk',
    tone: 'dark',
    value: 'radial-gradient(circle at 18% 20%, rgba(224,90,30,0.28), transparent 46%), radial-gradient(circle at 82% 80%, rgba(245,158,11,0.22), transparent 46%), linear-gradient(135deg, #1b120d 0%, #3a1f12 50%, #120d0a 100%)',
  },
  {
    id: 'desert-mist',
    label: 'Desert Mist',
    tone: 'light',
    value: 'radial-gradient(circle at 12% 15%, rgba(224,90,30,0.16), transparent 42%), radial-gradient(circle at 88% 85%, rgba(200,165,125,0.28), transparent 48%), linear-gradient(135deg, #faf7f2 0%, #efe6da 100%)',
  },
  {
    id: 'violet-nebula',
    label: 'Violet Nebula',
    tone: 'dark',
    value: 'radial-gradient(circle at 20% 25%, rgba(91,63,224,0.34), transparent 48%), radial-gradient(circle at 82% 72%, rgba(214,243,106,0.22), transparent 45%), linear-gradient(135deg, #0e0b1f 0%, #1e1642 60%, #090714 100%)',
  },
  {
    id: 'ocean-glass',
    label: 'Ocean Glass',
    tone: 'dark',
    value: 'radial-gradient(circle at 15% 20%, rgba(37,99,235,0.30), transparent 45%), radial-gradient(circle at 85% 80%, rgba(6,182,212,0.22), transparent 45%), linear-gradient(135deg, #071120 0%, #10243d 55%, #060b14 100%)',
  },
];

interface ThemeContextValue {
  mode: ThemeMode;
  resolved: 'light' | 'dark';
  activeThemeId: string;
  activeTheme: ThemePalette;
  customThemes: ThemePalette[];
  background: BackgroundConfig;
  subpageNavLayout: SubpageNavLayout;
  dockAutoHideOnScroll: boolean;
  dockShowAtTop: boolean;
  dockShowAtBottom: boolean;
  setMode: (next: ThemeMode) => void;
  toggle: () => void;
  selectTheme: (id: string) => void;
  saveCustomTheme: (palette: Omit<ThemePalette, 'id' | 'custom'>) => void;
  deleteCustomTheme: (id: string) => void;
  setBackground: (bg: BackgroundConfig) => void;
  setSubpageNavLayout: (next: SubpageNavLayout) => void;
  setDockAutoHideOnScroll: (next: boolean) => void;
  setDockShowAtTop: (next: boolean) => void;
  setDockShowAtBottom: (next: boolean) => void;
}

const MODE_KEY = 'bs_theme_mode';
const THEME_ID_KEY = 'bs_theme_palette_id';
const CUSTOM_THEMES_KEY = 'bs_custom_themes';
const BG_KEY = 'bs_custom_background';
const SUBPAGE_NAV_KEY = 'bs_subpage_nav_layout';
const DOCK_AUTOHIDE_KEY = 'bs_dock_auto_hide_scroll';
const DOCK_SHOW_TOP_KEY = 'bs_dock_show_at_top';
const DOCK_SHOW_BOTTOM_KEY = 'bs_dock_show_at_bottom';

const ThemeContext = createContext<ThemeContextValue>({
  mode: 'system',
  resolved: 'light',
  activeThemeId: 'dune',
  activeTheme: PREMADE_THEMES[0],
  customThemes: [],
  background: { type: 'none', value: '', blur: 0, dim: 0 },
  subpageNavLayout: 'sidebar',
  dockAutoHideOnScroll: false,
  dockShowAtTop: true,
  dockShowAtBottom: true,
  setMode: () => {},
  toggle: () => {},
  selectTheme: () => {},
  saveCustomTheme: () => {},
  deleteCustomTheme: () => {},
  setBackground: () => {},
  setSubpageNavLayout: () => {},
  setDockAutoHideOnScroll: () => {},
  setDockShowAtTop: () => {},
  setDockShowAtBottom: () => {},
});

function getSystemTheme(): 'light' | 'dark' {
  if (typeof window === 'undefined') return 'light';
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '').trim();
  if (clean.length !== 6) return [224, 90, 30];
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

function mixWithBlack(hex: string, factor: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgb(${Math.round(r * factor)}, ${Math.round(g * factor)}, ${Math.round(b * factor)})`;
}

function hexToRgba(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function pickContrastInk(hex: string): '#141210' | '#ffffff' {
  return relativeLuminance(hex) > 0.45 ? '#141210' : '#ffffff';
}

function mixHex(hexA: string, hexB: string, ratioB: number): string {
  const [r1, g1, b1] = hexToRgb(hexA);
  const [r2, g2, b2] = hexToRgb(hexB);
  const r = Math.round(r1 + (r2 - r1) * ratioB);
  const g = Math.round(g1 + (g2 - g1) * ratioB);
  const b = Math.round(b1 + (b2 - b1) * ratioB);
  return `#${[r, g, b].map((c) => Math.max(0, Math.min(255, c)).toString(16).padStart(2, '0')).join('')}`;
}

/**
 * Ensures the active accent color remains clearly legible against the current
 * light or dark canvas (e.g. Pure Mono's #18181b accent flips to crisp light
 * silver/white in Dark mode so selectors, active text, and icons never disappear).
 */
function adaptAccentForCanvas(accentHex: string, isCanvasDark: boolean): string {
  const lum = relativeLuminance(accentHex);
  if (isCanvasDark && lum < 0.14) {
    return mixHex(accentHex, '#f4f4f5', 0.88);
  }
  if (!isCanvasDark && lum > 0.72) {
    return mixHex(accentHex, '#18181b', 0.58);
  }
  return accentHex;
}

function shiftBrightness(hex: string, delta: number): string {
  const [r, g, b] = hexToRgb(hex);
  const clamp = (n: number) => Math.max(0, Math.min(255, Math.round(n)));
  return `rgb(${clamp(r + delta)}, ${clamp(g + delta)}, ${clamp(b + delta)})`;
}

export const ThemeProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [mode, setModeState] = useState<ThemeMode>(() => {
    const saved = typeof window !== 'undefined' ? window.localStorage.getItem(MODE_KEY) : null;
    return saved === 'light' || saved === 'dark' || saved === 'system' ? saved : 'light';
  });

  const [systemTheme, setSystemTheme] = useState<'light' | 'dark'>(getSystemTheme);

  const [customThemes, setCustomThemes] = useState<ThemePalette[]>(() => {
    if (typeof window === 'undefined') return [];
    try {
      const raw = window.localStorage.getItem(CUSTOM_THEMES_KEY);
      return raw ? JSON.parse(raw) : [];
    } catch {
      return [];
    }
  });

  const [activeThemeId, setActiveThemeId] = useState<string>(() => {
    if (typeof window === 'undefined') return 'dune';
    return window.localStorage.getItem(THEME_ID_KEY) || 'dune';
  });

  const [background, setBackgroundState] = useState<BackgroundConfig>(() => {
    if (typeof window === 'undefined') return { type: 'none', value: '', blur: 0, dim: 0 };
    try {
      const raw = window.localStorage.getItem(BG_KEY);
      return raw ? JSON.parse(raw) : { type: 'none', value: '', blur: 0, dim: 0 };
    } catch {
      return { type: 'none', value: '', blur: 0, dim: 0 };
    }
  });

  const [subpageNavLayout, setSubpageNavLayoutState] = useState<SubpageNavLayout>(() => {
    if (typeof window === 'undefined') return 'sidebar';
    const saved = window.localStorage.getItem(SUBPAGE_NAV_KEY);
    return saved === 'dock' ? 'dock' : 'sidebar';
  });

  const [dockAutoHideOnScroll, setDockAutoHideOnScrollState] = useState<boolean>(() => {
    if (typeof window === 'undefined') return false;
    return window.localStorage.getItem(DOCK_AUTOHIDE_KEY) === 'true';
  });

  const [dockShowAtTop, setDockShowAtTopState] = useState<boolean>(() => {
    if (typeof window === 'undefined') return true;
    const saved = window.localStorage.getItem(DOCK_SHOW_TOP_KEY);
    return saved === null ? true : saved === 'true';
  });

  const [dockShowAtBottom, setDockShowAtBottomState] = useState<boolean>(() => {
    if (typeof window === 'undefined') return true;
    const saved = window.localStorage.getItem(DOCK_SHOW_BOTTOM_KEY);
    return saved === null ? true : saved === 'true';
  });

  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-color-scheme: dark)');
    if (!mq) return;
    const handler = (e: MediaQueryListEvent) => setSystemTheme(e.matches ? 'dark' : 'light');
    mq.addEventListener('change', handler);
    return () => mq.removeEventListener('change', handler);
  }, []);

  const resolved: 'light' | 'dark' = mode === 'system' ? systemTheme : mode;
  const allThemes = [...PREMADE_THEMES, ...customThemes];
  const activeTheme = allThemes.find((t) => t.id === activeThemeId) || PREMADE_THEMES[0];

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = resolved;

    const canvasHex = resolved === 'dark' ? activeTheme.darkBg : activeTheme.lightBg;
    const isCanvasDark = relativeLuminance(canvasHex) < 0.42;

    const effectiveAccent = adaptAccentForCanvas(activeTheme.accent, isCanvasDark);
    const onAccent = pickContrastInk(effectiveAccent);
    const onHero = pickContrastInk(activeTheme.accent);

    let backdropIsDark = isCanvasDark;
    if (background.type === 'gradient') {
      const matched = PREMADE_BACKGROUNDS.find((b) => b.value === background.value);
      if (matched) backdropIsDark = matched.tone === 'dark';
    } else if (background.type === 'image') {
      backdropIsDark = background.dim >= 25 || isCanvasDark;
    }

    root.style.setProperty('--bs-spice', effectiveAccent);
    root.style.setProperty('--bs-spice-2', activeTheme.accent2);
    root.style.setProperty('--bs-sand', activeTheme.sand);
    root.style.setProperty('--bs-on-accent', onAccent);
    root.style.setProperty('--bs-on-hero', onHero);
    root.style.setProperty('--bs-hero-grad', activeTheme.heroGrad);
    root.style.setProperty('--bs-spice-soft', hexToRgba(effectiveAccent, isCanvasDark ? 0.18 : 0.12));
    root.style.setProperty('--bs-sand-soft', hexToRgba(activeTheme.sand, isCanvasDark ? 0.16 : 0.22));
    root.style.setProperty('--bs-bg', canvasHex);

    if (isCanvasDark) {
      root.style.setProperty('--bs-card', shiftBrightness(canvasHex, 14));
      root.style.setProperty('--bs-surface', shiftBrightness(canvasHex, 24));
      root.style.setProperty('--bs-border', shiftBrightness(canvasHex, 40));
      root.style.setProperty('--bs-ink', '#f7f3ee');
      root.style.setProperty('--bs-muted', '#b5a89b');
      root.style.setProperty('--bs-subtle', '#82766a');
    } else {
      root.style.setProperty('--bs-card', '#ffffff');
      root.style.setProperty('--bs-surface', shiftBrightness(canvasHex, -12));
      root.style.setProperty('--bs-border', shiftBrightness(canvasHex, -26));
      root.style.setProperty('--bs-ink', '#171310');
      root.style.setProperty('--bs-muted', '#5f554b');
      root.style.setProperty('--bs-subtle', '#8a7e72');
    }

    if (backdropIsDark) {
      root.style.setProperty('--bs-shell-ink', '#f7f3ee');
      root.style.setProperty('--bs-shell-muted', 'rgba(247, 243, 238, 0.72)');
      root.style.setProperty('--bs-shell-hover', 'rgba(255, 255, 255, 0.12)');
      root.style.setProperty('--bs-shell-border', 'rgba(255, 255, 255, 0.18)');
    } else {
      root.style.setProperty('--bs-shell-ink', '#171310');
      root.style.setProperty('--bs-shell-muted', 'rgba(23, 19, 16, 0.68)');
      root.style.setProperty('--bs-shell-hover', 'rgba(23, 19, 16, 0.07)');
      root.style.setProperty('--bs-shell-border', 'rgba(23, 19, 16, 0.16)');
    }

    const railBase = mixWithBlack(activeTheme.darkBg, 1.35);
    root.style.setProperty('--bs-rail', railBase);
    root.style.setProperty(
      '--bs-rail-grad',
      `linear-gradient(180deg, ${hexToRgba(activeTheme.accent, 0.22)} 0%, ${mixWithBlack(activeTheme.darkBg, 1.25)} 36%, ${activeTheme.darkBg} 100%), ${railBase}`
    );
    root.style.setProperty(
      '--bs-avatar-grad',
      `linear-gradient(135deg, ${activeTheme.accent} 0%, ${activeTheme.accent2} 100%)`
    );
    root.style.setProperty(
      '--bs-expand-grad',
      isCanvasDark
        ? `linear-gradient(155deg, ${hexToRgba(activeTheme.accent, 0.22)} 0%, ${shiftBrightness(canvasHex, 14)} 52%, ${hexToRgba(activeTheme.accent2, 0.10)} 100%)`
        : `linear-gradient(155deg, ${hexToRgba(activeTheme.accent, 0.12)} 0%, #ffffff 48%, ${hexToRgba(activeTheme.sand, 0.18)} 100%)`
    );
    root.style.setProperty(
      '--bs-hatch',
      `repeating-linear-gradient(-55deg, ${hexToRgba(activeTheme.accent, isCanvasDark ? 0.45 : 0.35)} 0px, ${hexToRgba(activeTheme.accent, isCanvasDark ? 0.45 : 0.35)} 3px, transparent 3px, transparent 7px)`
    );
  }, [resolved, activeTheme, background]);

  const setMode = (next: ThemeMode) => {
    setModeState(next);
    window.localStorage.setItem(MODE_KEY, next);
  };

  const toggle = () => setMode(resolved === 'dark' ? 'light' : 'dark');

  const selectTheme = (id: string) => {
    setActiveThemeId(id);
    window.localStorage.setItem(THEME_ID_KEY, id);
  };

  const saveCustomTheme = (palette: Omit<ThemePalette, 'id' | 'custom'>) => {
    const id = `custom_${Date.now()}`;
    const created: ThemePalette = { ...palette, id, custom: true };
    const next = [created, ...customThemes];
    setCustomThemes(next);
    window.localStorage.setItem(CUSTOM_THEMES_KEY, JSON.stringify(next));
    selectTheme(id);
  };

  const deleteCustomTheme = (id: string) => {
    const next = customThemes.filter((t) => t.id !== id);
    setCustomThemes(next);
    window.localStorage.setItem(CUSTOM_THEMES_KEY, JSON.stringify(next));
    if (activeThemeId === id) selectTheme('dune');
  };

  const setBackground = (bg: BackgroundConfig) => {
    setBackgroundState(bg);
    try {
      window.localStorage.setItem(BG_KEY, JSON.stringify(bg));
    } catch {
      // Ignore quota errors for very large uploaded images
    }
  };

  const setSubpageNavLayout = (next: SubpageNavLayout) => {
    setSubpageNavLayoutState(next);
    try {
      window.localStorage.setItem(SUBPAGE_NAV_KEY, next);
    } catch {
      // ignore
    }
  };

  const setDockAutoHideOnScroll = (next: boolean) => {
    setDockAutoHideOnScrollState(next);
    try {
      window.localStorage.setItem(DOCK_AUTOHIDE_KEY, String(next));
    } catch {
      // ignore
    }
  };

  const setDockShowAtTop = (next: boolean) => {
    setDockShowAtTopState(next);
    try {
      window.localStorage.setItem(DOCK_SHOW_TOP_KEY, String(next));
    } catch {
      // ignore
    }
  };

  const setDockShowAtBottom = (next: boolean) => {
    setDockShowAtBottomState(next);
    try {
      window.localStorage.setItem(DOCK_SHOW_BOTTOM_KEY, String(next));
    } catch {
      // ignore
    }
  };

  return (
    <ThemeContext.Provider
      value={{
        mode,
        resolved,
        activeThemeId,
        activeTheme,
        customThemes,
        background,
        subpageNavLayout,
        dockAutoHideOnScroll,
        dockShowAtTop,
        dockShowAtBottom,
        setMode,
        toggle,
        selectTheme,
        saveCustomTheme,
        deleteCustomTheme,
        setBackground,
        setSubpageNavLayout,
        setDockAutoHideOnScroll,
        setDockShowAtTop,
        setDockShowAtBottom,
      }}
    >
      {children}
    </ThemeContext.Provider>
  );
};

export const useTheme = () => useContext(ThemeContext);
