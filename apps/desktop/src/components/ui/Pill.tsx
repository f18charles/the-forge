import { cn } from "@/lib/cn";
import type { ReactNode } from "react";

type Tone = "primary" | "secondary" | "warn" | "error" | "neutral";

const tones: Record<Tone, string> = {
  primary: "bg-primary/20 text-primary",
  secondary: "bg-secondary/20 text-secondary",
  warn: "bg-warn/20 text-warn",
  error: "bg-error/20 text-error",
  neutral: "bg-white/10 text-muted",
};

export default function Pill({
  tone = "neutral",
  children,
  className,
}: {
  tone?: Tone;
  children: ReactNode;
  className?: string;
}) {
  return (
    <span
      className={cn(
        "inline-flex items-center rounded-full px-1.5 text-[10px] leading-4",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}