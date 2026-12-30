import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
} from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown } from 'lucide-react';

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
  disabled?: boolean;
}

export interface SelectProps<T extends string = string> {
  id: string;
  value: T;
  options: ReadonlyArray<SelectOption<T>>;
  onChange: (value: T) => void;
  disabled?: boolean;
  placeholder?: string;
  ariaLabel?: string;
  ariaLabelledBy?: string;
}

type MenuPhase = 'closed' | 'opening' | 'open' | 'closing';
type Placement = 'bottom' | 'top';

interface MenuGeometry {
  top?: number;
  bottom?: number;
  left: number;
  width: number;
  maxHeight: number;
  placement: Placement;
}

const menuClosers = new Map<string, () => void>();
let activeMenuId: string | null = null;

function claimMenu(id: string, close: () => void): void {
  if (activeMenuId && activeMenuId !== id) {
    const previous = menuClosers.get(activeMenuId);
    menuClosers.delete(activeMenuId);
    activeMenuId = id;
    menuClosers.set(id, close);
    previous?.();
    return;
  }
  menuClosers.set(id, close);
  activeMenuId = id;
}

function releaseMenu(id: string): void {
  menuClosers.delete(id);
  if (activeMenuId === id) activeMenuId = null;
}

function readCssDurationMs(name: string, fallback: number): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const value = parseFloat(raw);
  if (!Number.isFinite(value)) return fallback;
  if (raw.endsWith('ms')) return value;
  if (raw.endsWith('s')) return value * 1000;
  return value;
}

let measureCanvas: HTMLCanvasElement | null = null;

function labelWidthPx(labels: readonly string[]): number {
  measureCanvas ??= document.createElement('canvas');
  const context = measureCanvas.getContext('2d');
  if (!context) return 0;
  context.font = '600 13px "Segoe UI Variable Text", "Segoe UI", sans-serif';
  let max = 0;
  for (const label of labels) {
    max = Math.max(max, context.measureText(label).width);
  }
  return Math.ceil(max) + 48;
}

function geometryEqual(a: MenuGeometry, b: MenuGeometry): boolean {
  return (
    a.top === b.top &&
    a.bottom === b.bottom &&
    a.left === b.left &&
    a.width === b.width &&
    a.maxHeight === b.maxHeight &&
    a.placement === b.placement
  );
}

export function Select<T extends string = string>({
  id,
  value,
  options,
  onChange,
  disabled = false,
  placeholder = '—',
  ariaLabel,
  ariaLabelledBy,
}: SelectProps<T>) {
  const reactId = useId();
  const menuKey = `${id}-${reactId}`;
  const listboxId = `${id}-listbox`;

  const [phase, setPhase] = useState<MenuPhase>('closed');
  const [activeIndex, setActiveIndex] = useState(-1);
  const [geometry, setGeometry] = useState<MenuGeometry | null>(null);

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const listboxRef = useRef<HTMLUListElement | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const portalRootRef = useRef<HTMLElement | null>(null);
  const detachRef = useRef<(() => void) | null>(null);
  const phaseRef = useRef<MenuPhase>('closed');
  const keyboardHandledRef = useRef(false);
  const typeaheadRef = useRef<{ buffer: string; timer: number | null }>({
    buffer: '',
    timer: null,
  });
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  phaseRef.current = phase;

  const selectedIndex = options.findIndex((opt) => opt.value === value);
  const selectedOption = selectedIndex >= 0 ? options[selectedIndex] : undefined;
  const isExpanded = phase === 'opening' || phase === 'open';

  const findNextEnabled = useCallback(
    (start: number, step: 1 | -1): number => {
      const len = options.length;
      if (len === 0) return -1;
      for (let i = 0; i < len; i += 1) {
        const idx = (start + step * i + len * 4) % len;
        if (!options[idx]?.disabled) return idx;
      }
      return -1;
    },
    [options],
  );

  const computeGeometry = useCallback((): MenuGeometry | null => {
    const trigger = triggerRef.current;
    if (!trigger) return null;
    const rect = trigger.getBoundingClientRect();
    const margin = 8;
    const gap = 4;
    const estimated = Math.min(280, options.length * 36 + 8);
    const spaceBelow = window.innerHeight - rect.bottom - margin - gap;
    const spaceAbove = rect.top - margin - gap;
    const openUpward = spaceBelow < Math.min(estimated, 160) && spaceAbove > spaceBelow;
    const cap = window.innerWidth - margin * 2;
    const width = Math.min(Math.max(rect.width, labelWidthPx(options.map((opt) => opt.label))), cap);
    const left = Math.max(margin, Math.min(rect.left, window.innerWidth - width - margin));

    if (openUpward) {
      const maxHeight = Math.max(96, Math.min(280, spaceAbove));
      return {
        bottom: Math.max(margin, window.innerHeight - rect.top + gap),
        left,
        width,
        maxHeight,
        placement: 'top',
      };
    }

    const top = rect.bottom + gap;
    return {
      top,
      left,
      width,
      maxHeight: Math.max(96, Math.min(280, window.innerHeight - top - margin)),
      placement: 'bottom',
    };
  }, [options]);

  const detachListeners = useCallback(() => {
    detachRef.current?.();
    detachRef.current = null;
  }, []);

  const closeImmediate = useCallback(() => {
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
    detachListeners();
    releaseMenu(menuKey);
    phaseRef.current = 'closed';
    setPhase('closed');
  }, [detachListeners, menuKey]);

  const closeImmediateRef = useRef(closeImmediate);
  closeImmediateRef.current = closeImmediate;

  const closeMenu = useCallback(
    (restoreFocus: boolean) => {
      if (phaseRef.current === 'closed' || phaseRef.current === 'closing') return;
      phaseRef.current = 'closing';
      detachListeners();
      setPhase('closing');
      if (closeTimerRef.current !== null) window.clearTimeout(closeTimerRef.current);
      const closeMs = readCssDurationMs('--dropdown-close-dur', 150);
      closeTimerRef.current = window.setTimeout(() => {
        closeTimerRef.current = null;
        releaseMenu(menuKey);
        phaseRef.current = 'closed';
        setPhase('closed');
      }, closeMs);
      if (restoreFocus) triggerRef.current?.focus();
    },
    [detachListeners, menuKey],
  );

  const closeMenuRef = useRef(closeMenu);
  closeMenuRef.current = closeMenu;

  const openMenu = useCallback(
    (initialIndex?: number) => {
      if (disabled || options.length === 0) return;
      if (closeTimerRef.current !== null) {
        window.clearTimeout(closeTimerRef.current);
        closeTimerRef.current = null;
      }
      const geom = computeGeometry();
      if (!geom) return;
      portalRootRef.current =
        triggerRef.current?.closest<HTMLElement>('[role="dialog"][aria-modal="true"]') ?? document.body;
      setGeometry((prev) => (prev && geometryEqual(prev, geom) ? prev : geom));
      const fallback =
        selectedIndex >= 0 && !options[selectedIndex]?.disabled
          ? selectedIndex
          : findNextEnabled(0, 1);
      setActiveIndex(initialIndex ?? fallback);
      claimMenu(menuKey, () => closeImmediateRef.current());
      phaseRef.current = 'opening';
      setPhase('opening');

      detachListeners();
      const onPointerDown = (event: PointerEvent) => {
        const target = event.target;
        if (!(target instanceof Node)) return;
        if (triggerRef.current?.contains(target) || listboxRef.current?.contains(target)) return;
        closeMenuRef.current(false);
      };
      const onDocKeyDown = (event: KeyboardEvent) => {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        event.stopPropagation();
        closeMenuRef.current(true);
      };
      document.addEventListener('pointerdown', onPointerDown, true);
      document.addEventListener('keydown', onDocKeyDown, true);
      detachRef.current = () => {
        document.removeEventListener('pointerdown', onPointerDown, true);
        document.removeEventListener('keydown', onDocKeyDown, true);
      };
    },
    [computeGeometry, detachListeners, disabled, findNextEnabled, menuKey, options, selectedIndex],
  );

  useLayoutEffect(() => {
    if (phase !== 'opening') return;
    const frame = window.requestAnimationFrame(() => {
      if (phaseRef.current !== 'opening') return;
      phaseRef.current = 'open';
      setPhase('open');
    });
    return () => window.cancelAnimationFrame(frame);
  }, [phase]);

  useEffect(() => {
    const typeahead = typeaheadRef.current;
    return () => {
      if (closeTimerRef.current !== null) window.clearTimeout(closeTimerRef.current);
      if (typeahead.timer !== null) window.clearTimeout(typeahead.timer);
      detachListeners();
      releaseMenu(menuKey);
    };
  }, [detachListeners, menuKey]);

  useEffect(() => {
    if (disabled && (phaseRef.current === 'open' || phaseRef.current === 'opening')) {
      closeMenu(false);
    }
  }, [closeMenu, disabled]);

  useLayoutEffect(() => {
    if (phase === 'closed') return;
    const sync = (event?: Event) => {
      if (event?.target instanceof Node && listboxRef.current?.contains(event.target)) return;
      const next = computeGeometry();
      if (!next) return;
      setGeometry((prev) => (prev && geometryEqual(prev, next) ? prev : next));
    };
    window.addEventListener('resize', sync);
    window.addEventListener('scroll', sync, true);
    return () => {
      window.removeEventListener('resize', sync);
      window.removeEventListener('scroll', sync, true);
    };
  }, [computeGeometry, phase]);

  useEffect(() => {
    if (!isExpanded || activeIndex < 0) return;
    const list = listboxRef.current;
    const optionEl = list?.querySelector<HTMLElement>(`[data-option-index="${activeIndex}"]`);
    if (!list || !optionEl) return;
    const top = optionEl.offsetTop;
    const bottom = top + optionEl.offsetHeight;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (bottom > list.scrollTop + list.clientHeight) {
      list.scrollTop = bottom - list.clientHeight;
    }
  }, [activeIndex, isExpanded]);

  const commitOption = (index: number) => {
    const opt = options[index];
    if (!opt || opt.disabled) return;
    if (opt.value !== value) onChangeRef.current(opt.value);
    closeMenu(true);
  };

  const handleTypeahead = (char: string) => {
    const ta = typeaheadRef.current;
    if (ta.timer !== null) window.clearTimeout(ta.timer);
    ta.buffer += char.toLowerCase();
    ta.timer = window.setTimeout(() => {
      ta.buffer = '';
      ta.timer = null;
    }, 550);
    const query = ta.buffer;
    const len = options.length;
    if (len === 0) return;
    const start = activeIndex >= 0 ? activeIndex : 0;
    const origin = query.length > 1 ? start : (start + 1) % len;
    let found = -1;
    for (let i = 0; i < len; i += 1) {
      const idx = (origin + i) % len;
      const opt = options[idx];
      if (!opt || opt.disabled) continue;
      if (opt.label.toLowerCase().startsWith(query)) {
        found = idx;
        break;
      }
    }
    if (found < 0) return;
    if (phaseRef.current === 'closed' || phaseRef.current === 'closing') openMenu(found);
    else setActiveIndex(found);
  };

  const handleTriggerKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (disabled) return;
    const expanded = phaseRef.current === 'open' || phaseRef.current === 'opening';

    switch (event.key) {
      case 'ArrowDown': {
        event.preventDefault();
        if (!expanded) openMenu();
        else {
          const next = findNextEnabled(activeIndex < 0 ? 0 : activeIndex + 1, 1);
          if (next >= 0) setActiveIndex(next);
        }
        return;
      }
      case 'ArrowUp': {
        event.preventDefault();
        if (!expanded) openMenu(selectedIndex >= 0 ? selectedIndex : findNextEnabled(options.length - 1, -1));
        else {
          const prev = findNextEnabled(activeIndex <= 0 ? options.length - 1 : activeIndex - 1, -1);
          if (prev >= 0) setActiveIndex(prev);
        }
        return;
      }
      case 'Home': {
        if (!expanded) return;
        event.preventDefault();
        const first = findNextEnabled(0, 1);
        if (first >= 0) setActiveIndex(first);
        return;
      }
      case 'End': {
        if (!expanded) return;
        event.preventDefault();
        const last = findNextEnabled(options.length - 1, -1);
        if (last >= 0) setActiveIndex(last);
        return;
      }
      case 'Enter':
      case ' ': {
        event.preventDefault();
        keyboardHandledRef.current = true;
        if (!expanded) openMenu();
        else if (activeIndex >= 0) commitOption(activeIndex);
        else closeMenu(true);
        return;
      }
      case 'Escape': {
        if (!expanded) return;
        event.preventDefault();
        event.stopPropagation();
        closeMenu(true);
        return;
      }
      case 'Tab': {
        if (expanded) closeMenu(false);
        return;
      }
      default: {
        if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
          event.preventDefault();
          handleTypeahead(event.key);
        }
      }
    }
  };

  const optionId = (index: number) => `${listboxId}-opt-${index}`;
  const menuClass = [
    't-dropdown',
    'novx-menu',
    'novx-scroll',
    phase === 'open' ? 'is-open' : '',
    phase === 'closing' ? 'is-closing' : '',
  ]
    .filter(Boolean)
    .join(' ');

  const popupStyle: CSSProperties | undefined = geometry
    ? {
        position: 'fixed',
        top: geometry.top,
        bottom: geometry.bottom,
        left: geometry.left,
        width: geometry.width,
        maxHeight: geometry.maxHeight,
        zIndex: 80,
      }
    : undefined;

  return (
    <>
      <button
        ref={triggerRef}
        id={id}
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={isExpanded}
        aria-controls={listboxId}
        aria-activedescendant={isExpanded && activeIndex >= 0 ? optionId(activeIndex) : undefined}
        aria-label={ariaLabelledBy ? undefined : ariaLabel}
        aria-labelledby={ariaLabelledBy}
        disabled={disabled}
        onPointerDown={() => {
          keyboardHandledRef.current = false;
        }}
        onClick={() => {
          if (keyboardHandledRef.current) {
            keyboardHandledRef.current = false;
            return;
          }
          if (phaseRef.current === 'open' || phaseRef.current === 'opening') closeMenu(true);
          else openMenu();
        }}
        onKeyDown={handleTriggerKeyDown}
        className="novx-btn novx-select-trigger"
      >
        <span className="novx-select-value">{selectedOption?.label ?? placeholder}</span>
        <ChevronDown size={14} strokeWidth={1.75} aria-hidden="true" />
      </button>

      {phase !== 'closed' && geometry
        ? createPortal(
            <ul
              ref={listboxRef}
              id={listboxId}
              role="listbox"
              aria-labelledby={ariaLabelledBy}
              aria-label={ariaLabelledBy ? undefined : ariaLabel}
              data-origin={geometry.placement === 'top' ? 'bottom-left' : 'top-left'}
              style={popupStyle}
              className={menuClass}
            >
              {options.map((opt, idx) => {
                const isSelected = opt.value === value;
                const isHighlighted = idx === activeIndex;
                return (
                  <li
                    key={opt.value}
                    id={optionId(idx)}
                    role="option"
                    aria-selected={isSelected}
                    aria-disabled={opt.disabled || undefined}
                    data-option-index={idx}
                    data-active={isHighlighted || undefined}
                    title={opt.label}
                    onMouseEnter={() => {
                      if (!opt.disabled) setActiveIndex(idx);
                    }}
                    onMouseDown={(event) => {
                      event.preventDefault();
                    }}
                    onClick={() => commitOption(idx)}
                    className="novx-option"
                  >
                    <span className="novx-select-value">{opt.label}</span>
                    {isSelected ? <Check size={14} strokeWidth={2} aria-hidden="true" /> : null}
                  </li>
                );
              })}
            </ul>,
            portalRootRef.current ?? document.body,
          )
        : null}
    </>
  );
}
