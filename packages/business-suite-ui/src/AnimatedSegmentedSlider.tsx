import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

export interface SegmentedSliderOption {
  id: string;
  label: string;
  icon?: React.ComponentType<{ className?: string }>;
}

export interface AnimatedSegmentedSliderProps {
  options: SegmentedSliderOption[];
  value: string;
  onChange: (id: string) => void;
  className?: string;
  indicatorClassName?: string;
  activeTextClassName?: string;
  inactiveTextClassName?: string;
  itemClassName?: string;
  hideLabelsOnMobile?: boolean;
  ariaLabel?: string;
}

/**
 * AnimatedSegmentedSlider — inspired by @nexus/ui's dock selector slider.
 * Renders a smooth, spring-eased active pill that tracks the selected option
 * using offsetLeft/offsetWidth (immune to parent scale/transform animations)
 * and supports pointer drag-to-slide with nearest-option snap on release.
 */
export function AnimatedSegmentedSlider({
  options,
  value,
  onChange,
  className = '',
  indicatorClassName = 'bg-[var(--bs-spice)] shadow-md',
  activeTextClassName = 'text-[var(--bs-on-accent,#ffffff)] font-semibold',
  inactiveTextClassName = 'text-[var(--bs-muted)] hover:text-[var(--bs-ink)]',
  itemClassName = 'px-3 sm:px-3.5 py-2 text-xs',
  hideLabelsOnMobile = false,
  ariaLabel,
}: AnimatedSegmentedSliderProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const itemRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const [indicator, setIndicator] = useState<{ left: number; width: number }>({
    left: 0,
    width: 0,
  });
  const [dragging, setDragging] = useState(false);
  const [dragLeft, setDragLeft] = useState<number | null>(null);
  const dragStartRef = useRef<{ pointerX: number; initialLeft: number; moved: boolean } | null>(
    null
  );
  const didDragRef = useRef(false);

  const optionsKey = options.map((o) => `${o.id}:${o.label}`).join('|');

  const measureActive = useCallback(() => {
    const activeEl = itemRefs.current[value];
    if (!activeEl) return;
    const nextLeft = activeEl.offsetLeft;
    const nextWidth = activeEl.offsetWidth;
    if (nextWidth > 0) {
      setIndicator((prev) =>
        prev.left === nextLeft && prev.width === nextWidth
          ? prev
          : { left: nextLeft, width: nextWidth }
      );
    }
  }, [value]);

  useLayoutEffect(() => {
    measureActive();
  }, [measureActive, optionsKey]);

  useEffect(() => {
    measureActive();
    const raf = window.requestAnimationFrame(measureActive);
    const t = window.setTimeout(measureActive, 80);
    window.addEventListener('resize', measureActive);

    const container = containerRef.current;
    const activeEl = itemRefs.current[value];
    let observer: ResizeObserver | null = null;
    if (typeof ResizeObserver !== 'undefined') {
      observer = new ResizeObserver(measureActive);
      if (container) observer.observe(container);
      if (activeEl) observer.observe(activeEl);
    }

    return () => {
      window.cancelAnimationFrame(raf);
      window.clearTimeout(t);
      window.removeEventListener('resize', measureActive);
      observer?.disconnect();
    };
  }, [measureActive, optionsKey, value]);

  const findNearestOption = useCallback(
    (centerX: number) => {
      let bestId = value;
      let bestDist = Infinity;
      for (const opt of options) {
        const el = itemRefs.current[opt.id];
        if (!el) continue;
        const elCenter = el.offsetLeft + el.offsetWidth / 2;
        const dist = Math.abs(centerX - elCenter);
        if (dist < bestDist) {
          bestDist = dist;
          bestId = opt.id;
        }
      }
      return bestId;
    },
    [options, value]
  );

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    didDragRef.current = false;
    dragStartRef.current = {
      pointerX: e.clientX,
      initialLeft: indicator.left,
      moved: false,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const start = dragStartRef.current;
    const container = containerRef.current;
    if (!start || !container) return;
    const deltaX = e.clientX - start.pointerX;
    if (!start.moved && Math.abs(deltaX) > 6) {
      start.moved = true;
      didDragRef.current = true;
      setDragging(true);
      if (!container.hasPointerCapture(e.pointerId)) {
        container.setPointerCapture(e.pointerId);
      }
    }
    if (!start.moved) return;
    const maxLeft = Math.max(0, container.scrollWidth - indicator.width);
    setDragLeft(Math.max(0, Math.min(maxLeft, start.initialLeft + deltaX)));
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    const start = dragStartRef.current;
    const container = containerRef.current;
    if (container && container.hasPointerCapture(e.pointerId)) {
      container.releasePointerCapture(e.pointerId);
    }
    if (start?.moved && dragLeft !== null) {
      const nearest = findNearestOption(dragLeft + indicator.width / 2);
      if (nearest !== value) onChange(nearest);
    }
    dragStartRef.current = null;
    setDragging(false);
    setDragLeft(null);
  };

  const activeLeft = dragLeft !== null ? dragLeft : indicator.left;

  return (
    <div
      ref={containerRef}
      role="tablist"
      aria-label={ariaLabel}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      className={`relative inline-flex items-center select-none touch-none ${className}`}
    >
      {indicator.width > 0 && (
        <div
          aria-hidden="true"
          style={{
            transform: `translateX(${activeLeft}px)`,
            width: indicator.width,
          }}
          className={`pointer-events-none absolute top-0 bottom-0 left-0 rounded-full ${indicatorClassName} ${
            dragging
              ? 'transition-none scale-[1.03]'
              : 'transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]'
          }`}
        />
      )}

      {options.map(({ id, label, icon: Icon }) => {
        const active = value === id;
        return (
          <button
            key={id}
            ref={(el) => {
              itemRefs.current[id] = el;
            }}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => {
              if (!didDragRef.current) onChange(id);
              didDragRef.current = false;
            }}
            className={`relative z-10 flex shrink-0 items-center justify-center gap-1.5 rounded-full font-medium whitespace-nowrap transition-colors ${itemClassName} ${
              active ? activeTextClassName : inactiveTextClassName
            } ${dragging ? 'cursor-grabbing' : 'cursor-pointer'}`}
          >
            {Icon && <Icon className="h-3.5 w-3.5 shrink-0" />}
            <span className={hideLabelsOnMobile && Icon ? 'hidden sm:inline' : ''}>
              {label}
            </span>
          </button>
        );
      })}
    </div>
  );
}
