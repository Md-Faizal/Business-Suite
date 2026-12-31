export function formatINR(value: number, showDecimals = true): string {
  const safe = Number.isFinite(value) ? value : 0;
  return new Intl.NumberFormat('en-IN', {
    style: 'currency',
    currency: 'INR',
    minimumFractionDigits: showDecimals ? 2 : 0,
    maximumFractionDigits: showDecimals ? 2 : 0,
  }).format(safe);
}

export function splitINR(value: number): { whole: string; decimals: string } {
  const formatted = formatINR(value, true);
  const idx = formatted.lastIndexOf('.');
  if (idx === -1) return { whole: formatted, decimals: '.00' };
  return { whole: formatted.slice(0, idx), decimals: formatted.slice(idx) };
}

export function formatCompactINR(value: number): string {
  const safe = Math.abs(Number.isFinite(value) ? value : 0);
  const sign = value < 0 ? '-' : '';
  if (safe >= 1e7) return `${sign}₹${(safe / 1e7).toFixed(2)}Cr`;
  if (safe >= 1e5) return `${sign}₹${(safe / 1e5).toFixed(1)}L`;
  if (safe >= 1e3) return `${sign}₹${(safe / 1e3).toFixed(1)}k`;
  return `${sign}₹${safe.toFixed(0)}`;
}

export function formatShortDate(input?: string | null): string {
  if (!input) return '—';
  const d = new Date(input);
  if (Number.isNaN(d.getTime())) return String(input).slice(0, 10);
  return d.toLocaleDateString('en-IN', { day: '2-digit', month: 'short', year: 'numeric' });
}

export function initials(name?: string | null): string {
  if (!name) return '?';
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
}
