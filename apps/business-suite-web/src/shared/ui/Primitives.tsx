import React from 'react';

export const SquircleCard: React.FC<{
  variant?: 'card' | 'surface' | 'obsidian' | 'spice';
  className?: string;
  children: React.ReactNode;
}> = ({ variant = 'card', className = '', children }) => {
  const base =
    variant === 'obsidian'
      ? 'text-[#f7f3ee] border border-white/10'
      : variant === 'spice'
      ? 'text-[var(--bs-on-hero,#ffffff)]'
      : variant === 'surface'
      ? 'bs-surface'
      : 'bs-card';

  return (
    <div
      style={
        variant === 'spice'
          ? { background: 'var(--bs-hero-grad)' }
          : variant === 'obsidian'
          ? { background: 'var(--bs-rail-grad, var(--bs-rail))' }
          : undefined
      }
      className={`squircle-sm ${base} ${className}`}
    >
      {children}
    </div>
  );
};

export const PillBadge: React.FC<{
  tone?: 'spice' | 'sand' | 'ink' | 'surface' | 'emerald' | 'danger';
  className?: string;
  children: React.ReactNode;
}> = ({ tone = 'surface', className = '', children }) => {
  const styles: Record<string, string> = {
    spice: 'bg-[var(--bs-spice)] text-[var(--bs-on-accent,#ffffff)]',
    sand: 'bg-[var(--bs-sand-soft)] text-[var(--bs-ink)] border border-[var(--bs-sand)]/40',
    ink: 'bg-[var(--bs-ink)] text-[var(--bs-card)]',
    surface: 'bg-[var(--bs-surface)] text-[var(--bs-ink)]',
    emerald: 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400',
    danger: 'bg-rose-500/15 text-rose-600 dark:text-rose-400',
  };

  return (
    <span
      className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-semibold whitespace-nowrap ${styles[tone]} ${className}`}
    >
      {children}
    </span>
  );
};

export const SegmentedTabs: React.FC<{
  options: Array<{ id: string; label: string }>;
  value: string;
  onChange: (id: string) => void;
}> = ({ options, value, onChange }) => (
  <div className="inline-flex items-center rounded-full bg-[var(--bs-surface)] p-1 border border-[var(--bs-border)]">
    {options.map((opt) => {
      const active = opt.id === value;
      return (
        <button
          key={opt.id}
          type="button"
          onClick={() => onChange(opt.id)}
          className={`rounded-full px-3 py-1 text-xs font-semibold transition cursor-pointer ${
            active
              ? 'bg-[var(--bs-ink)] text-[var(--bs-card)] shadow-sm'
              : 'text-[var(--bs-muted)] hover:text-[var(--bs-ink)]'
          }`}
        >
          {opt.label}
        </button>
      );
    })}
  </div>
);
