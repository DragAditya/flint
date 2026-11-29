import type { ReactNode } from "react";
import { AlertTriangle, Check } from "lucide-react";

import { useApp } from "../store/app";

export function ToastLayer() {
  const toast = useApp((state) => state.toast);
  const dismiss = useApp((state) => state.dismissToast);
  if (!toast) return null;
  return (
    <div className="toast-layer">
      <button
        type="button"
        className="toast"
        data-tone={toast.tone}
        onClick={dismiss}
        title="Dismiss"
      >
        <span className="toast-dot" aria-hidden="true" />
        <span>{toast.text}</span>
      </button>
    </div>
  );
}

export function ConfirmDialog() {
  const confirm = useApp((state) => state.confirm);
  const execute = useApp((state) => state.execute);
  const cancel = useApp((state) => state.cancelConfirm);
  if (!confirm) return null;

  return (
    <div className="modal-backdrop" role="presentation">
      <div className="confirm-card" role="alertdialog" aria-modal="true">
        <div className="confirm-title">
          {confirm.destructive ? (
            <span style={{ display: "inline-flex", alignItems: "center", gap: 7 }}>
              <AlertTriangle size={14} strokeWidth={1.8} />
              {confirm.label}?
            </span>
          ) : (
            confirm.label
          )}
        </div>
        <div className="confirm-body">
          <b style={{ color: "var(--text)" }}>{confirm.title}</b>
          <br />
          {confirm.body}
        </div>
        <div className="confirm-actions">
          <button type="button" className="btn ghost" onClick={cancel} autoFocus>
            Cancel
          </button>
          <button
            type="button"
            className={confirm.destructive ? "btn danger" : "btn primary"}
            onClick={() => void execute(confirm.actionId, true)}
          >
            {confirm.label}
          </button>
        </div>
      </div>
    </div>
  );
}

export function Field({
  name,
  description,
  planned,
  children,
}: {
  name: ReactNode;
  description?: ReactNode;
  planned?: string;
  children: ReactNode;
}) {
  return (
    <div className={planned ? "setting planned" : "setting"}>
      <div className="setting-info">
        <div className="setting-name">
          {name}
          {planned ? <span className="badge">{planned}</span> : null}
        </div>
        {description ? <div className="setting-desc">{description}</div> : null}
      </div>
      <div className="setting-control">{children}</div>
    </div>
  );
}

export function Group({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="group">
      <div className="group-title">{title}</div>
      {children}
    </section>
  );
}

export function Toggle({
  on,
  onChange,
  disabled,
  label,
}: {
  on: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
  label: string;
}) {
  return (
    <button
      type="button"
      className="toggle"
      data-on={on}
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
    />
  );
}

export function Slider({
  value,
  min,
  max,
  step = 1,
  onChange,
  format,
  disabled,
  label,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  format?: (value: number) => string;
  disabled?: boolean;
  label: string;
}) {
  return (
    <div className="slider-wrap">
      <input
        className="slider"
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={label}
        disabled={disabled}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <span className="slider-value">
        {format ? format(value) : value}
      </span>
    </div>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  disabled,
  label,
}: {
  value: T;
  options: Array<{ value: T; label: string }>;
  onChange: (value: T) => void;
  disabled?: boolean;
  label: string;
}) {
  return (
    <div className="segmented" role="radiogroup" aria-label={label}>
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          className={value === option.value ? "active" : undefined}
          role="radio"
          aria-checked={value === option.value}
          disabled={disabled}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function Note({ children }: { children: ReactNode }) {
  return <div className="hint-line">{children}</div>;
}

export function SavedTick() {
  return (
    <span style={{ display: "inline-flex", alignItems: "center", gap: 5 }}>
      <Check size={11} strokeWidth={2} />
      saved
    </span>
  );
}
