import { cn } from "@/lib/cn";

export interface MenuItem {
  label: string;
  shortcut?: string;
  action?: () => void;
  disabled?: boolean;
  separator?: boolean;
}

export default function Menu({
  items,
  onPick,
  className,
}: {
  items: MenuItem[];
  onPick: (item: MenuItem) => void;
  className?: string;
}) {
  return (
    <div
      role="menu"
      className={cn(
        "absolute top-full mt-1 min-w-56 rounded-md border border-line bg-card shadow-xl py-1 z-50",
        className,
      )}
    >
      {items.map((item, i) =>
        item.separator ? (
          <div key={`sep-${i}`} className="my-1 border-t border-line" />
        ) : (
          <button
            key={item.label}
            type="button"
            role="menuitem"
            disabled={item.disabled}
            onClick={() => onPick(item)}
            className={cn(
              "w-full flex items-center gap-6 px-3 py-1.5 text-left text-[12px]",
              item.disabled
                ? "text-faint cursor-default"
                : "text-text hover:bg-primary/20",
            )}
          >
            <span>{item.label}</span>
            {item.shortcut && (
              <span className="ml-auto text-faint text-[11px]">{item.shortcut}</span>
            )}
          </button>
        ),
      )}
    </div>
  );
}
