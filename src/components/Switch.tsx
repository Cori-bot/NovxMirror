interface SwitchProps {
  id: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  ariaLabel: string;
}

export function Switch({ id, checked, onChange, disabled, ariaLabel }: SwitchProps) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="novx-btn novx-switch"
    >
      <span aria-hidden="true" className={`novx-switch-thumb ${checked ? 'is-on' : ''}`} />
    </button>
  );
}
