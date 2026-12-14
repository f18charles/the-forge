export function languageFor(path: string): { monaco: string; label: string } {
  const ext = path.split(".").pop()?.toLowerCase() ?? "";
  switch (ext) {
    case "ts":
      return { monaco: "typescript", label: "TypeScript" };
    case "tsx":
      return { monaco: "typescript", label: "TypeScript (TSX)" };
    case "js":
    case "mjs":
    case "cjs":
      return { monaco: "javascript", label: "JavaScript" };
    case "jsx":
      return { monaco: "javascript", label: "JavaScript (JSX)" };
    case "json":
      return { monaco: "json", label: "JSON" };
    case "md":
      return { monaco: "markdown", label: "Markdown" };
    case "rs":
      return { monaco: "rust", label: "Rust" };
    case "toml":
      return { monaco: "ini", label: "TOML" };
    case "py":
      return { monaco: "python", label: "Python" };
    case "css":
      return { monaco: "css", label: "CSS" };
    case "html":
      return { monaco: "html", label: "HTML" };
    case "yaml":
    case "yml":
      return { monaco: "yaml", label: "YAML" };
    default:
      return { monaco: "plaintext", label: "Plain Text" };
  }
}