import type { Theme } from '../types';

/**
 * Instant theme swap without crossfade smear (better-ui rule):
 * disables CSS transitions for one frame, forces reflow, swaps data-theme,
 * then restores transitions on the next animation frame.
 */
export function applyThemeInstant(theme: Theme): void {
  const root = document.documentElement;
  if (root.getAttribute('data-theme') === theme) return;

  const style = document.createElement('style');
  style.setAttribute('data-novx-theme-freeze', '');
  style.textContent = '*,*::before,*::after{transition:none !important;animation:none !important;}';
  document.head.appendChild(style);

  root.setAttribute('data-theme', theme);
  // Force synchronous reflow so all elements adopt new custom properties immediately.
  void root.offsetHeight;

  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      style.remove();
    });
  });
}
