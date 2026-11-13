import type { ReactNode } from "react";
import { Icon, type IconName } from "../components/Icon";
import "./SettingsControls.css";

export type SwitchRowProps = {
  title: string;
  subtitle: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  icon?: IconName;
};

/** Port of `SettingSwitchRow` — 16px card, title/subtitle and a switch. */
export function SwitchRow({ title, subtitle, checked, onChange, icon }: SwitchRowProps) {
  return (
    <div
      className="setting-switch-row"
      role="switch"
      tabIndex={0}
      aria-checked={checked}
      onClick={() => onChange(!checked)}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onChange(!checked);
        }
      }}
    >
      {icon ? <Icon name={icon} size={20} className="setting-row-icon" /> : null}
      <span className="setting-row-text">
        <span className="setting-row-title">{title}</span>
        <span className="setting-row-subtitle">{subtitle}</span>
      </span>
      <span className={checked ? "setting-switch on" : "setting-switch"} aria-hidden="true">
        <span className="setting-switch-thumb" />
      </span>
    </div>
  );
}

export type ActionRowProps = {
  title: string;
  subtitle: string;
  onClick: () => void;
  trailing?: ReactNode;
};

/** Port of `SettingActionRow`. */
export function ActionRow({ title, subtitle, onClick, trailing }: ActionRowProps) {
  return (
    <button type="button" className="setting-action-row" onClick={onClick}>
      <span className="setting-row-text">
        <span className="setting-row-title">{title}</span>
        <span className="setting-row-subtitle">{subtitle}</span>
      </span>
      {trailing ?? <span className="setting-action-chevron">›</span>}
    </button>
  );
}

export type SegmentedProps<T extends string> = {
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  label?: string;
};

/** Connected pill group — port of `PortConnectedButtonGroup`. */
export function Segmented<T extends string>({ options, value, onChange, label }: SegmentedProps<T>) {
  return (
    <div className="setting-field">
      {label ? <span className="setting-label">{label}</span> : null}
      <div className="setting-segmented" role="group" aria-label={label}>
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            className={option.value === value ? "setting-segment selected" : "setting-segment"}
            aria-pressed={option.value === value}
            onClick={() => onChange(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Uppercase group label, as used across Settings. */
export function SectionLabel({ children }: { children: ReactNode }) {
  return <h3 className="setting-section-label">{children}</h3>;
}

export function SettingChip({
  label,
  selected = false,
  onClick,
}: {
  label: string;
  selected?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={selected ? "setting-chip selected" : "setting-chip"}
      onClick={onClick}
    >
      {label}
    </button>
  );
}
