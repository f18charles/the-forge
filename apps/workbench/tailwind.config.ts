import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: "#121212",
        panel: "#1a1a1a",
        panel2: "#181818",
        card: "#1e1e1e",
        line: "#2c2c2c",
        primary: "#BB86FC",
        secondary: "#03DAC6",
        error: "#CF6679",
        warn: "#FFCA28",
        info: "#4FC3F7",
        text: "#e0e0e0",
        muted: "#9e9e9e",
        faint: "#757575",
      },
      fontFamily: {
        ui: ["Arial", "Helvetica", "sans-serif"],
        mono: ["Consolas", "Menlo", "monospace"],
      },
      fontSize: { base: ["13px", "20px"] },
    },
  },
  plugins: [],
} satisfies Config;