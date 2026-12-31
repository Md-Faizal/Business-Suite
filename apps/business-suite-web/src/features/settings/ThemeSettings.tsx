import React, { useRef, useState } from 'react';
import { Check, ImagePlus, Monitor, Moon, Palette, PanelBottom, PanelLeft, Plus, Sun, Trash2 } from 'lucide-react';
import {
  AnimatedSegmentedSlider,
  pickContrastInk,
  PillBadge,
  PREMADE_BACKGROUNDS,
  PREMADE_THEMES,
  SquircleCard,
  useTheme,
} from '@business-suite/ui';

export const ThemeSettings: React.FC = () => {
  const {
    mode,
    setMode,
    activeThemeId,
    customThemes,
    background,
    subpageNavLayout,
    dockAutoHideOnScroll,
    dockShowAtTop,
    dockShowAtBottom,
    selectTheme,
    saveCustomTheme,
    deleteCustomTheme,
    setBackground,
    setSubpageNavLayout,
    setDockAutoHideOnScroll,
    setDockShowAtTop,
    setDockShowAtBottom,
  } = useTheme();

  const [name, setName] = useState('My Custom Theme');
  const [accent, setAccent] = useState('#e05a1e');
  const [accent2, setAccent2] = useState('#f59e0b');
  const [sand, setSand] = useState('#c8a57d');
  const [lightBg, setLightBg] = useState('#f5f3ef');
  const [darkBg, setDarkBg] = useState('#090807');
  const fileRef = useRef<HTMLInputElement | null>(null);

  const previewGrad = `linear-gradient(145deg, ${accent} 0%, ${accent2} 100%)`;
  const previewInk = pickContrastInk(accent);

  const handleSaveCustom = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    saveCustomTheme({
      name: name.trim(),
      description: 'Custom saved palette',
      accent,
      accent2,
      sand,
      lightBg,
      darkBg,
      heroGrad: previewGrad,
    });
    setName('My Custom Theme');
  };

  const handleImageUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setBackground({
          type: 'image',
          value: reader.result,
          blur: 6,
          dim: 35,
        });
      }
    };
    reader.readAsDataURL(file);
  };

  const allThemes = [...PREMADE_THEMES, ...customThemes];

  return (
    <div className="space-y-6 bs-animate-in">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold tracking-tight text-[var(--bs-ink)]">
            Appearance & Themes
          </h1>
          <p className="mt-0.5 text-xs text-[var(--bs-muted)]">
            Pick a premade palette, switch Light/Dark, build your own gradient theme, or set a custom background.
          </p>
        </div>

        <div className="inline-flex items-center rounded-full bg-[var(--bs-surface)] p-1 border border-[var(--bs-border)]">
          <AnimatedSegmentedSlider
            ariaLabel="Appearance mode"
            value={mode}
            onChange={(val) => setMode(val as 'light' | 'dark' | 'system')}
            options={[
              { id: 'light', label: 'Light', icon: Sun },
              { id: 'dark', label: 'Dark', icon: Moon },
              { id: 'system', label: 'Auto', icon: Monitor },
            ]}
            itemClassName="px-3 py-1.5 text-xs"
            indicatorClassName="bg-[var(--bs-ink)] shadow-sm"
            activeTextClassName="text-[var(--bs-card)] font-semibold"
            inactiveTextClassName="text-[var(--bs-muted)] hover:text-[var(--bs-ink)]"
          />
        </div>
      </div>

      {/* Navigation Layout: Side Menu vs Bottom Floating Dock */}
      <SquircleCard variant="surface" className="p-5 space-y-3">
        <div>
          <h2 className="text-sm font-extrabold text-[var(--bs-ink)]">Subpage Navigation Style</h2>
          <p className="text-[11px] text-[var(--bs-muted)]">
            Choose whether each app&rsquo;s subpages appear in the left collapsible side menu or in a bottom floating dock.
          </p>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          {(
            [
              {
                id: 'sidebar',
                label: 'Side Menu',
                desc: 'Collapsible vertical tree sidebar beside the workspace',
                Icon: PanelLeft,
              },
              {
                id: 'dock',
                label: 'Bottom Floating Dock',
                desc: 'Centered floating pill dock at the bottom for maximum width',
                Icon: PanelBottom,
              },
            ] as const
          ).map(({ id, label, desc, Icon }) => {
            const active = subpageNavLayout === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setSubpageNavLayout(id)}
                className={`group flex flex-col gap-3 rounded-2xl p-3.5 text-left transition cursor-pointer ${
                  active
                    ? 'bs-card ring-2 ring-[var(--bs-spice)]'
                    : 'bs-card hover:ring-1 hover:ring-[var(--bs-border)]'
                }`}
              >
                {/* Mini layout preview */}
                <div className="flex h-20 w-full gap-1.5 rounded-xl bg-[var(--bs-surface)] p-2 border border-[var(--bs-border)]">
                  <div className="w-2.5 shrink-0 rounded-md bg-[var(--bs-rail)]" />
                  {id === 'sidebar' ? (
                    <>
                      <div className="flex w-12 shrink-0 flex-col gap-1 rounded-md bg-[var(--bs-card)] p-1 border border-[var(--bs-border)]">
                        <div className="h-2 rounded-sm bg-[var(--bs-spice)]" />
                        <div className="h-1.5 rounded-sm bg-[var(--bs-border)]" />
                        <div className="h-1.5 rounded-sm bg-[var(--bs-border)]" />
                        <div className="h-1.5 rounded-sm bg-[var(--bs-border)]" />
                      </div>
                      <div className="flex-1 rounded-md bg-[var(--bs-card)] border border-[var(--bs-border)]" />
                    </>
                  ) : (
                    <div className="relative flex-1 rounded-md bg-[var(--bs-card)] border border-[var(--bs-border)]">
                      <div className="absolute bottom-1.5 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded-full bg-[var(--bs-surface)] px-2 py-1 border border-[var(--bs-border)] shadow-sm">
                        <div className="h-2 w-4 rounded-full bg-[var(--bs-spice)]" />
                        <div className="h-2 w-3 rounded-full bg-[var(--bs-border)]" />
                        <div className="h-2 w-3 rounded-full bg-[var(--bs-border)]" />
                        <div className="h-2 w-3 rounded-full bg-[var(--bs-border)]" />
                      </div>
                    </div>
                  )}
                </div>

                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-start gap-2 min-w-0">
                    <Icon
                      className={`mt-0.5 h-4 w-4 shrink-0 ${
                        active ? 'text-[var(--bs-spice)]' : 'text-[var(--bs-muted)]'
                      }`}
                    />
                    <div className="min-w-0">
                      <div className="text-xs font-extrabold text-[var(--bs-ink)]">{label}</div>
                      <div className="text-[11px] text-[var(--bs-muted)]">{desc}</div>
                    </div>
                  </div>
                  {active && (
                    <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[var(--bs-spice)] text-[var(--bs-on-accent,#ffffff)] shadow-sm">
                      <Check className="h-3 w-3" />
                    </span>
                  )}
                </div>
              </button>
            );
          })}
        </div>
        {subpageNavLayout === 'dock' && (
          <div className="rounded-2xl border border-[var(--bs-border)] bg-[var(--bs-card)] divide-y divide-[var(--bs-border)]">
            <div className="flex items-center justify-between gap-3 px-4 py-3">
              <div className="min-w-0">
                <div className="text-xs font-extrabold text-[var(--bs-ink)]">
                  Auto-hide dock on scroll
                </div>
                <div className="text-[11px] text-[var(--bs-muted)]">
                  Smoothly hides the floating dock while scrolling down and reveals it when scrolling up.
                </div>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={dockAutoHideOnScroll}
                onClick={() => setDockAutoHideOnScroll(!dockAutoHideOnScroll)}
                className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors cursor-pointer ${
                  dockAutoHideOnScroll ? 'bg-[var(--bs-spice)]' : 'bg-[var(--bs-border)]'
                }`}
              >
                <span
                  className={`inline-block h-4 w-4 rounded-full bg-white shadow transition-transform ${
                    dockAutoHideOnScroll ? 'translate-x-6' : 'translate-x-1'
                  }`}
                />
              </button>
            </div>

            {dockAutoHideOnScroll && (
              <>
                <div className="flex items-center justify-between gap-3 px-4 py-2.5">
                  <div className="min-w-0">
                    <div className="text-xs font-bold text-[var(--bs-ink)]">
                      Always show at page top
                    </div>
                    <div className="text-[11px] text-[var(--bs-muted)]">
                      Keep the dock visible whenever you&rsquo;re at the top of the page.
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={dockShowAtTop}
                    onClick={() => setDockShowAtTop(!dockShowAtTop)}
                    className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors cursor-pointer ${
                      dockShowAtTop ? 'bg-[var(--bs-spice)]' : 'bg-[var(--bs-border)]'
                    }`}
                  >
                    <span
                      className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow transition-transform ${
                        dockShowAtTop ? 'translate-x-[18px]' : 'translate-x-[2px]'
                      }`}
                    />
                  </button>
                </div>

                <div className="flex items-center justify-between gap-3 px-4 py-2.5">
                  <div className="min-w-0">
                    <div className="text-xs font-bold text-[var(--bs-ink)]">
                      Reveal at page bottom
                    </div>
                    <div className="text-[11px] text-[var(--bs-muted)]">
                      Automatically slide the dock back in when you scroll to the bottom.
                    </div>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={dockShowAtBottom}
                    onClick={() => setDockShowAtBottom(!dockShowAtBottom)}
                    className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors cursor-pointer ${
                      dockShowAtBottom ? 'bg-[var(--bs-spice)]' : 'bg-[var(--bs-border)]'
                    }`}
                  >
                    <span
                      className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow transition-transform ${
                        dockShowAtBottom ? 'translate-x-[18px]' : 'translate-x-[2px]'
                      }`}
                    />
                  </button>
                </div>
              </>
            )}
          </div>
        )}
      </SquircleCard>

      {/* Premade + Saved Custom Themes */}
      <section className="space-y-3">
        <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[var(--bs-muted)]">
          <Palette className="h-3.5 w-3.5 text-[var(--bs-spice)]" />
          Premade & Saved Themes
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {allThemes.map((t) => {
            const active = t.id === activeThemeId;
            return (
              <div
                key={t.id}
                onClick={() => selectTheme(t.id)}
                className={`squircle-sm p-3.5 cursor-pointer transition-all ${
                  active
                    ? 'bs-card ring-2 ring-[var(--bs-spice)]'
                    : 'bs-card hover:ring-1 hover:ring-[var(--bs-border)]'
                }`}
              >
                <div
                  style={{ background: t.heroGrad }}
                  className="relative h-20 w-full rounded-xl p-2.5 flex items-end justify-between"
                >
                  <div className="flex items-center gap-1">
                    <span className="h-4 w-4 rounded-full border border-white/50" style={{ background: t.accent }} />
                    <span className="h-4 w-4 rounded-full border border-white/50" style={{ background: t.accent2 }} />
                    <span className="h-4 w-4 rounded-full border border-white/50" style={{ background: t.sand }} />
                  </div>
                  {active && (
                    <span className="flex h-6 w-6 items-center justify-center rounded-full bg-white text-black shadow">
                      <Check className="h-3.5 w-3.5" />
                    </span>
                  )}
                </div>

                <div className="mt-3 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="truncate text-xs font-extrabold text-[var(--bs-ink)]">
                        {t.name}
                      </span>
                      {t.custom && <PillBadge tone="sand">Custom</PillBadge>}
                    </div>
                    <div className="truncate text-[11px] text-[var(--bs-muted)]">{t.description}</div>
                  </div>
                  {t.custom && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        deleteCustomTheme(t.id);
                      }}
                      className="rounded-lg p-1.5 text-[var(--bs-muted)] hover:bg-rose-500/10 hover:text-rose-500 cursor-pointer"
                      title="Delete custom theme"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Custom Theme Builder */}
      <SquircleCard variant="surface" className="p-5">
        <div className="mb-4 flex items-center justify-between">
          <div>
            <h2 className="text-sm font-extrabold text-[var(--bs-ink)]">Create Custom Theme</h2>
            <p className="text-[11px] text-[var(--bs-muted)]">
              Mix your own accent, gradient, sand, and light/dark canvas colors.
            </p>
          </div>
          <div
            style={{ background: previewGrad, color: previewInk }}
            className="hidden sm:flex h-9 w-28 items-center justify-center rounded-full text-[11px] font-bold shadow"
          >
            Live Gradient
          </div>
        </div>

        <form onSubmit={handleSaveCustom} className="grid grid-cols-1 gap-4 md:grid-cols-6">
          <div className="md:col-span-2">
            <label className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">Theme Name</label>
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="bs-card w-full rounded-xl px-3 py-2 text-xs text-[var(--bs-ink)] outline-none"
              placeholder="e.g. Solar Flare"
            />
          </div>

          {(
            [
              ['Primary Accent', accent, setAccent],
              ['Gradient End', accent2, setAccent2],
              ['Warm Sand', sand, setSand],
              ['Light Canvas', lightBg, setLightBg],
            ] as const
          ).map(([label, val, setter]) => (
            <div key={label}>
              <label className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">{label}</label>
              <label className="bs-card flex items-center gap-2 rounded-xl px-2.5 py-1.5 cursor-pointer">
                <input
                  type="color"
                  value={val}
                  onChange={(e) => setter(e.target.value)}
                  className="h-6 w-6 cursor-pointer rounded border-0 bg-transparent p-0"
                />
                <span className="font-mono text-[11px] font-semibold text-[var(--bs-ink)]">{val}</span>
              </label>
            </div>
          ))}

          <div className="md:col-span-2">
            <label className="mb-1 block text-[11px] font-bold text-[var(--bs-muted)]">Dark Canvas</label>
            <label className="bs-card flex items-center gap-2 rounded-xl px-2.5 py-1.5 cursor-pointer">
              <input
                type="color"
                value={darkBg}
                onChange={(e) => setDarkBg(e.target.value)}
                className="h-6 w-6 cursor-pointer rounded border-0 bg-transparent p-0"
              />
              <span className="font-mono text-[11px] font-semibold text-[var(--bs-ink)]">{darkBg}</span>
            </label>
          </div>

          <div className="md:col-span-4 flex items-end justify-end">
            <button
              type="submit"
              style={{ background: previewGrad, color: previewInk }}
              className="inline-flex items-center gap-1.5 rounded-full px-5 py-2 text-xs font-bold shadow cursor-pointer transition hover:opacity-95"
            >
              <Plus className="h-3.5 w-3.5" />
              Save & Apply Theme
            </button>
          </div>
        </form>
      </SquircleCard>

      {/* Custom Backgrounds */}
      <SquircleCard variant="surface" className="p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-extrabold text-[var(--bs-ink)]">Custom Background</h2>
            <p className="text-[11px] text-[var(--bs-muted)]">
              Choose a premade atmospheric gradient or upload your own wallpaper image.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <input
              ref={fileRef}
              type="file"
              accept="image/*"
              onChange={handleImageUpload}
              className="hidden"
            />
            <button
              type="button"
              onClick={() => fileRef.current?.click()}
              className="bs-card inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold text-[var(--bs-ink)] cursor-pointer hover:text-[var(--bs-spice)]"
            >
              <ImagePlus className="h-3.5 w-3.5" />
              Upload Image
            </button>
            {background.type !== 'none' && (
              <button
                type="button"
                onClick={() => setBackground({ type: 'none', value: '', blur: 0, dim: 0 })}
                className="rounded-full border border-[var(--bs-border)] px-3 py-1.5 text-xs font-semibold text-[var(--bs-muted)] hover:text-rose-500 cursor-pointer"
              >
                Reset
              </button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          {PREMADE_BACKGROUNDS.map((bg) => {
            const active = background.type === 'gradient' && background.value === bg.value;
            return (
              <button
                key={bg.id}
                type="button"
                onClick={() => setBackground({ type: 'gradient', value: bg.value, blur: 0, dim: 0 })}
                className={`overflow-hidden rounded-xl border text-left transition cursor-pointer ${
                  active ? 'border-[var(--bs-spice)] ring-2 ring-[var(--bs-spice)]' : 'border-[var(--bs-border)]'
                }`}
              >
                <div style={{ background: bg.value }} className="h-16 w-full" />
                <div className="bg-[var(--bs-card)] px-2.5 py-1.5 text-[11px] font-bold text-[var(--bs-ink)]">
                  {bg.label}
                </div>
              </button>
            );
          })}
        </div>

        {background.type === 'image' && (
          <div className="grid grid-cols-1 gap-4 pt-2 sm:grid-cols-2">
            <label className="text-xs font-semibold text-[var(--bs-ink)]">
              Blur ({background.blur}px)
              <input
                type="range"
                min={0}
                max={24}
                value={background.blur}
                onChange={(e) => setBackground({ ...background, blur: Number(e.target.value) })}
                className="mt-1 w-full accent-[var(--bs-spice)]"
              />
            </label>
            <label className="text-xs font-semibold text-[var(--bs-ink)]">
              Dim Overlay ({background.dim}%)
              <input
                type="range"
                min={0}
                max={80}
                value={background.dim}
                onChange={(e) => setBackground({ ...background, dim: Number(e.target.value) })}
                className="mt-1 w-full accent-[var(--bs-spice)]"
              />
            </label>
          </div>
        )}
      </SquircleCard>
    </div>
  );
};
