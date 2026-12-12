import { cn } from "@/lib/cn";
import type { HTMLAttributes } from "react";

type Tone = "none" | "primary" | "secondary" | "warn" | "error";

const border: Record<Tone, string> = {
  none: "border-line",
  primary: "border-primary/40",
  secondary: "border-secondary/40",
  warn: "border-warn/60",
  error: "border-error/60",
};

export default function Card({
  tone = "none",
  className,
  children,
  ...rest
}: HTMLAttributes<HTMLDivElement> & { tone?: Tone }) {
  return (
    <div className={cn("bg-card border rounded-lg", border[tone], className)} {...rest}>
      {children}
    </div>
  );
}