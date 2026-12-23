type AdvancedJsonFieldProps = {
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  rows?: number;
};

/**
 * Collapsed-by-default disclosure for raw coordinate/JSON sketch inputs.
 * Structured CAD fields stay visible; free-text geometry/constraint/section
 * editing is an advanced/manual fallback, consistent with the v2.1 IA tiering.
 */
export default function AdvancedJsonField({
  label,
  value,
  onChange,
  placeholder,
  rows = 4,
}: AdvancedJsonFieldProps) {
  return (
    <details className="advanced-json-field">
      <summary>{label}</summary>
      <textarea
        className="feature-profile-input"
        rows={rows}
        value={value}
        placeholder={placeholder}
        onChange={(event) => onChange(event.target.value)}
      />
    </details>
  );
}
