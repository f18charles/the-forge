import type { ReactNode } from "react";

export default function SettingRow({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-3 border-b border-line">
      <div>
        <div className="text-[13px]">{label}</div>
        {hint && <div className="text-[11px] text-faint mt-0.5">{hint}</div>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}