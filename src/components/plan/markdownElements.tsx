import { createContext, useContext, type ComponentPropsWithoutRef, type ReactNode } from "react";
import { cn } from "@/lib/utils";

// A block without a language has no class on its `code`, so only the parent `pre` tells it apart.
const InCodeBlock = createContext(false);

export function CodeBlock({ children }: { children?: ReactNode }) {
  return (
    <InCodeBlock.Provider value={true}>
      <pre className="my-2 overflow-x-auto rounded bg-secondary p-3 font-mono text-xs text-foreground">{children}</pre>
    </InCodeBlock.Provider>
  );
}

export function MarkdownCode({ node: _node, className, ...props }: ComponentPropsWithoutRef<"code"> & { node?: unknown }) {
  const inBlock = useContext(InCodeBlock);
  return (
    <code
      className={inBlock ? className : cn("rounded bg-secondary px-1 py-0.5 font-mono text-xs text-foreground", className)}
      {...props}
    />
  );
}
