import { Icon } from "./Icon";
import { useUi } from "../state/ui";
import "./ToastHost.css";

/**
 * Toast stack — the port's stand-in for Android's Snackbar queue. Toasts live
 * above the bottom chrome so they never cover the mini player, and auto-expire
 * inside `UiProvider`.
 */
export function ToastHost() {
  const { toasts, dismissToast } = useUi();

  if (toasts.length === 0) return null;

  return (
    <div className="toast-host" role="status" aria-live="polite">
      {toasts.map((toast) => (
        <div key={toast.id} className="toast glass-strong">
          <span className="toast-message">{toast.message}</span>
          {toast.actionLabel ? (
            <button
              type="button"
              className="toast-action"
              onClick={() => {
                toast.onAction?.();
                dismissToast(toast.id);
              }}
            >
              {toast.actionLabel}
            </button>
          ) : null}
          <button
            type="button"
            className="toast-close"
            aria-label="Dismiss"
            onClick={() => dismissToast(toast.id)}
          >
            <Icon name="close" size={16} />
          </button>
        </div>
      ))}
    </div>
  );
}
