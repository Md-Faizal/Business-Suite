import React, { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowRight, Search, X } from 'lucide-react';
import { APPS, QUICK_CREATE_ITEMS } from './navigation';

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onNavigate: (path: string) => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({ open, onClose, onNavigate }) => {
  const [query, setQuery] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setQuery('');
      setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  const items = useMemo(() => {
    const all: Array<{ group: string; label: string; path: string; hint?: string }> = [];
    for (const q of QUICK_CREATE_ITEMS) {
      all.push({ group: 'Quick Create', label: q.label, path: q.path, hint: q.hint });
    }
    for (const app of APPS) {
      for (const sub of app.subpages) {
        all.push({ group: app.label, label: sub.label, path: sub.path });
      }
    }
    const needle = query.trim().toLowerCase();
    if (!needle) return all.slice(0, 14);
    return all.filter(
      (i) =>
        i.label.toLowerCase().includes(needle) ||
        i.group.toLowerCase().includes(needle) ||
        (i.hint && i.hint.toLowerCase().includes(needle))
    );
  }, [query]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 px-4 pt-[12vh] backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="bs-card squircle-sm w-full max-w-lg overflow-hidden bs-animate-in"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 border-b border-[var(--bs-border)] px-4 py-3">
          <Search className="h-4 w-4 text-[var(--bs-spice)]" />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to any page, report, or quick action..."
            className="w-full bg-transparent text-sm text-[var(--bs-ink)] outline-none placeholder:text-[var(--bs-subtle)]"
          />
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 text-[var(--bs-muted)] hover:bg-[var(--bs-surface)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-80 overflow-y-auto p-2">
          {items.length === 0 ? (
            <div className="px-4 py-8 text-center text-xs text-[var(--bs-muted)]">
              No matching pages or actions.
            </div>
          ) : (
            items.map((item, idx) => (
              <button
                key={`${item.group}-${item.path}-${idx}`}
                type="button"
                onClick={() => {
                  onNavigate(item.path);
                  onClose();
                }}
                className="flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-left transition hover:bg-[var(--bs-spice-soft)] cursor-pointer"
              >
                <div>
                  <div className="text-xs font-semibold text-[var(--bs-ink)]">{item.label}</div>
                  <div className="text-[11px] text-[var(--bs-muted)]">
                    {item.group}
                    {item.hint ? ` · ${item.hint}` : ''}
                  </div>
                </div>
                <ArrowRight className="h-3.5 w-3.5 text-[var(--bs-muted)]" />
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
