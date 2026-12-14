import { cn } from "@/lib/cn";
import type { ButtonHTMLAttributes } from "react";

type Variant = "primary" | "secondary" | "danger" | "ghost" | "outline";
type Size = "sm" | "md";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
}

const variants: Record<Variant, string> = {
  primary: "bg-primary text-black font-bold hover:opacity-90",
  secondary: "bg-secondary text-black font-bold hover:opacity-90",
  danger: "bg-error text-black font-bold hover:opacity-90",
  ghost: "text-muted hover:text-text hover:bg-white/10",
  outline: "border border-line text-text hover:bg-white/5",
};
const sizes: Record<Size, string> = {
  sm: "px-2 py-1 text-[12px] rounded",
  md: "px-3 py-1.5 text-[13px] rounded",
};

export default function Button({
  variant = "ghost",
  size = "md",
  className,
  ...rest
}: ButtonProps) {
  return (
    <button
      className={cn(variants[variant], sizes[size], "transition-colors", className)}
      {...rest}
    />
  );
}