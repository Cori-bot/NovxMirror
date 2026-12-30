import { useEffect } from 'react';
import { useAppStore } from '../store/app';
import { useT } from '../i18n/useT';
import { getBridge } from '../lib/bridge';

export function SheetAlert() {
  const t = useT();
  const errorBanner = useAppStore((s) => s.errorBanner);
  const setErrorBanner = useAppStore((s) => s.setErrorBanner);
  if (!errorBanner) return null;

  return (
    <div role="alert" className="novx-alert is-danger">
      <div className="novx-toolbar-group novx-spread-start">
        <span className="novx-alert-text">{errorBanner}</span>
        <button
          type="button"
          onClick={() => setErrorBanner(null)}
          aria-label={t.common.dismiss}
          className="novx-btn novx-quiet"
        >
          {t.common.dismiss}
        </button>
      </div>
    </div>
  );
}

export function ToastBanner() {
  const t = useT();
  const toast = useAppStore((s) => s.toast);
  const clearToast = useAppStore((s) => s.clearToast);

  useEffect(() => {
    if (!toast || toast.kind === 'error') return;
    const delay = toast.action ? 8000 : 3400;
    const id = window.setTimeout(() => clearToast(), delay);
    return () => window.clearTimeout(id);
  }, [toast, clearToast]);

  if (!toast) return null;

  const isError = toast.kind === 'error';

  return (
    <div className="novx-toast-host">
      <div role={isError ? 'alert' : 'status'} className={`novx-toast${isError ? ' is-error' : ''}`}>
        <p>{toast.message}</p>
        {toast.action || isError ? (
          <div className="novx-toolbar-group novx-mt-8">
            {toast.action === 'openCaptures' ? (
              <button
                type="button"
                onClick={() => void getBridge().openCapturesFolder()}
                className="novx-btn novx-quiet"
              >
                {t.toasts.openFolder}
              </button>
            ) : null}
            {isError ? (
              <button type="button" onClick={clearToast} className="novx-btn novx-quiet">
                {t.common.dismiss}
              </button>
            ) : null}
          </div>
        ) : null}
      </div>
    </div>
  );
}
