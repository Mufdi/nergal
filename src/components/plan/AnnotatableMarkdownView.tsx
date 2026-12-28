import { useState, useEffect, useRef, useCallback, memo, type ComponentPropsWithoutRef } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { activeAnnotationsAtom, annotationMapAtom, annotationScopeAtom, specAnnotationMapAtom, type AnnotationType } from "@/stores/annotations";
import { activeSessionIdAtom } from "@/stores/workspace";
import { toastsAtom } from "@/stores/toast";
import { readingMarkdownAtom } from "@/stores/readingMode";
import { MARKDOWN_CONTAINER_CLASS, markdownWidthClass } from "./readingWidth";
import { ReadingTable } from "./ReadingTable";
import { CodeBlock, MarkdownCode } from "./markdownElements";
import { cn } from "@/lib/utils";
import { PlanAnnotationToolbar } from "./PlanAnnotationToolbar";
import { createHighlighter, createTextRange, resolvePinpointTarget, HighlightEvent, type Highlighter, type HighlightSource, type DomMeta } from "@/lib/highlighter";
import { invoke } from "@/lib/tauri";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { useObsidianRemarkPlugin, isObsidianHref, openObsidianHref, obsidianUrlTransform } from "@/lib/markdown/obsidianMarkdown";
import { remarkSourceLines } from "@/lib/markdown/sourceLines";
import { ExternalMarkdownLink } from "@/components/ui/ExternalMarkdownLink";

interface ToolbarState {
  position: { top: number; left: number };
  targetText: string;
  highlightId: string;
  startMeta: DomMeta;
  endMeta: DomMeta;
  mode: "pinpoint" | "selection";
  flipped: boolean;
}

const ANNOTATION_TYPE_CLASSES: Record<AnnotationType, string> = {
  comment: "annotation-comment",
  replace: "annotation-replace",
  delete: "annotation-delete",
  insert: "annotation-insert",
};


interface Props {
  content: string;
  annotationsEnabled?: boolean;
  annotationMode?: boolean;
  hidden?: boolean;
}

/**
 * Memoized Markdown renderer — only re-renders when `content` changes.
 * This prevents web-highlighter DOM marks from being destroyed by React re-renders
 * triggered by annotation state changes.
 */
const PlanMarkdown = memo(function PlanMarkdown({ content }: { content: string }) {
  const obsidianPlugin = useObsidianRemarkPlugin();
  return (
    <Markdown
      remarkPlugins={[remarkGfm, obsidianPlugin, remarkSourceLines]}
      urlTransform={obsidianUrlTransform}
      components={{
        h1: ({ node, ...props }: ComponentPropsWithoutRef<"h1"> & { node?: unknown }) => (
          <div data-annotatable="heading" className="annotatable-el">
            <h1 className="mb-2 mt-4 border-b border-border pb-1 text-lg font-semibold text-text" {...props} />
          </div>
        ),
        h2: ({ node, ...props }: ComponentPropsWithoutRef<"h2"> & { node?: unknown }) => (
          <div data-annotatable="heading" className="annotatable-el">
            <h2 className="mb-2 mt-3 text-base font-semibold text-text" {...props} />
          </div>
        ),
        h3: ({ node, ...props }: ComponentPropsWithoutRef<"h3"> & { node?: unknown }) => (
          <div data-annotatable="heading" className="annotatable-el">
            <h3 className="mb-1 mt-2 text-sm font-semibold text-text" {...props} />
          </div>
        ),
        h4: ({ node, ...props }: ComponentPropsWithoutRef<"h4"> & { node?: unknown }) => (
          <div data-annotatable="heading" className="annotatable-el">
            <h4 className="mb-1 mt-2 text-xs font-semibold text-foreground" {...props} />
          </div>
        ),
        h5: ({ node, ...props }: ComponentPropsWithoutRef<"h5"> & { node?: unknown }) => (
          <div data-annotatable="heading" className="annotatable-el">
            <h5 className="mb-1 mt-2 text-xs font-semibold text-foreground" {...props} />
          </div>
        ),
        h6: ({ node, ...props }: ComponentPropsWithoutRef<"h6"> & { node?: unknown }) => (
          <div data-annotatable="heading" className="annotatable-el">
            <h6 className="mb-1 mt-2 text-xs font-semibold text-secondary-foreground" {...props} />
          </div>
        ),
        p: ({ node, ...props }: ComponentPropsWithoutRef<"p"> & { node?: unknown }) => (
          <div data-annotatable="paragraph" className="annotatable-el">
            <p className="mb-2 leading-relaxed text-text" {...props} />
          </div>
        ),
        li: ({ node, className, ...props }: ComponentPropsWithoutRef<"li"> & { node?: unknown }) => (
          <li data-annotatable="list-item" className={cn("annotatable-el", "mb-0.5 text-text [&.task-list-item]:list-none", className)} {...props} />
        ),
        ul: ({ node, className, ...props }: ComponentPropsWithoutRef<"ul"> & { node?: unknown }) => (
          <ul data-annotatable="list" className={cn("annotatable-el mb-2 ml-4 list-disc text-text", className)} {...props} />
        ),
        ol: ({ node, className, ...props }: ComponentPropsWithoutRef<"ol"> & { node?: unknown }) => (
          <ol data-annotatable="list" className={cn("annotatable-el mb-2 ml-4 list-decimal text-text", className)} {...props} />
        ),
        code: MarkdownCode,
        pre: ({ children }: ComponentPropsWithoutRef<"pre">) => (
          <div data-annotatable="code-block" className="annotatable-el">
            <CodeBlock>{children}</CodeBlock>
          </div>
        ),
        a: ({ node: _n, href, children, ...props }: ComponentPropsWithoutRef<"a"> & { node?: unknown }) => {
          if (isObsidianHref(href)) {
            return (
              <a
                onClick={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  openObsidianHref(href!);
                }}
                className="text-accent underline cursor-pointer"
                role="link"
                tabIndex={0}
              >
                {children}
              </a>
            );
          }
          return (
            <ExternalMarkdownLink {...props} href={href} className="text-accent underline">
              {children}
            </ExternalMarkdownLink>
          );
        },
        blockquote: ({ node, ...props }: ComponentPropsWithoutRef<"blockquote"> & { node?: unknown }) => (
          <div data-annotatable="blockquote" className="annotatable-el">
            <blockquote className="my-2 border-l-2 border-accent pl-3 text-secondary-foreground" {...props} />
          </div>
        ),
        table: ({ node, ...props }: ComponentPropsWithoutRef<"table"> & { node?: unknown }) => (
          <ReadingTable {...props} />
        ),
        th: ({ node, ...props }: ComponentPropsWithoutRef<"th"> & { node?: unknown }) => (
          <th className="border border-border bg-secondary px-2 py-1 text-left font-medium [overflow-wrap:anywhere]" {...props} />
        ),
        td: ({ node, ...props }: ComponentPropsWithoutRef<"td"> & { node?: unknown }) => (
          <td data-annotatable="table-cell" className="annotatable-el border border-border px-2 py-1 [overflow-wrap:anywhere]" {...props} />
        ),
      }}
    >
      {content}
    </Markdown>
  );
});

export function AnnotatableMarkdownView({ content, annotationsEnabled = true, annotationMode = false, hidden = false }: Props) {
  const reading = useAtomValue(readingMarkdownAtom);
  const containerRef = useRef<HTMLDivElement>(null);
  const highlighterRef = useRef<Highlighter | null>(null);
  const annotationModeRef = useRef(annotationMode);
  annotationModeRef.current = annotationMode;
  const [toolbar, setToolbar] = useState<ToolbarState | null>(null);
  const toolbarOpenRef = useRef(false);
  const pendingSourceRef = useRef<HighlightSource | null>(null);
  const hoverTargetRef = useRef<HTMLElement | null>(null);
  const pinpointTargetRef = useRef<HTMLElement | null>(null);
  const justCreatedRef = useRef(false);
  const restoringRef = useRef(false);
  const annotations = useAtomValue(activeAnnotationsAtom);

  // Tag whitespace-only marks so CSS hides them — keeps DOM intact for web-highlighter's internal tracking
  function cleanWhitespaceMarks() {
    const container = containerRef.current;
    if (!container) return;
    container.querySelectorAll("mark[data-highlight-id]:not([data-ws-hidden])").forEach((mark) => {
      if (mark.textContent && mark.textContent.trim() === "") {
        (mark as HTMLElement).setAttribute("data-ws-hidden", "");
      }
    });
  }
  const sessionId = useAtomValue(activeSessionIdAtom);
  const scope = useAtomValue(annotationScopeAtom);
  const setAnnotationMap = useSetAtom(annotationMapAtom);
  const setSpecAnnotationMap = useSetAtom(specAnnotationMapAtom);
  const addToast = useSetAtom(toastsAtom);
  const loadedRef = useRef<string | null>(null);
  const prevContentRef = useRef(content);

  toolbarOpenRef.current = !!toolbar;

  // Close toolbar AND remove pending highlight (cancel/dismiss)
  const closeToolbar = useCallback(() => {
    if (pendingSourceRef.current && highlighterRef.current) {
      highlighterRef.current.remove(pendingSourceRef.current.id);
      pendingSourceRef.current = null;
    }
    if (pinpointTargetRef.current) {
      pinpointTargetRef.current.removeAttribute("data-pinpoint-active");
      pinpointTargetRef.current = null;
    }
    if (hoverTargetRef.current) {
      hoverTargetRef.current.removeAttribute("data-pinpoint-hover");
      hoverTargetRef.current = null;
    }
    setToolbar(null);
  }, []);

  // Close toolbar but KEEP the highlight (annotation confirmed)
  const confirmToolbar = useCallback(() => {
    if (pinpointTargetRef.current) {
      pinpointTargetRef.current.removeAttribute("data-pinpoint-active");
      pinpointTargetRef.current = null;
    }
    pendingSourceRef.current = null;
    setToolbar(null);
  }, []);

  useEffect(() => {
    if (hidden) closeToolbar();
  }, [hidden, closeToolbar]);

  const navIndexRef = useRef(-1);

  /// Activate pinpoint annotation on a [data-annotatable] element (shared by click + keyboard).
  const activatePinpoint = useCallback((target: HTMLElement) => {
    const container = containerRef.current;
    if (!container || !highlighterRef.current) return;
    if (!container.contains(target)) return;

    const range = createTextRange(target);

    if (hoverTargetRef.current) {
      hoverTargetRef.current.removeAttribute("data-pinpoint-hover");
      hoverTargetRef.current = null;
    }
    if (pinpointTargetRef.current) {
      pinpointTargetRef.current.removeAttribute("data-pinpoint-active");
    }

    target.setAttribute("data-pinpoint-active", "");
    pinpointTargetRef.current = target;

    const source = highlighterRef.current.fromRange(range);
    if (!source) {
      closeToolbar();
      return;
    }
    cleanWhitespaceMarks();
    setTimeout(cleanWhitespaceMarks, 100);
    setTimeout(cleanWhitespaceMarks, 300);
    pendingSourceRef.current = source;

    const doms = highlighterRef.current.getDoms(source.id);
    if (doms.length === 0) return;
    const rect = target.getBoundingClientRect();

    const spaceBelow = window.innerHeight - rect.bottom;
    const isFlipped = spaceBelow < 120;
    const top = isFlipped ? rect.top - 4 : rect.bottom + 4;
    setToolbar({
      position: { top, left: rect.left },
      targetText: source.text,
      highlightId: source.id,
      startMeta: source.startMeta,
      endMeta: source.endMeta,
      mode: "pinpoint",
      flipped: isFlipped,
    });
  }, [closeToolbar]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const highlighter = createHighlighter(container);
    highlighterRef.current = highlighter;

    highlighter.on(HighlightEvent.CREATE, ({ sources }) => {
      if (restoringRef.current) { cleanWhitespaceMarks(); return; }
      if (!annotationsEnabled || !annotationModeRef.current) return;

      const source = sources[0];
      if (!source) return;

      // Remove previous pending highlight if any (prevents ghost marks on re-selection)
      if (pendingSourceRef.current) {
        try { highlighter.remove(pendingSourceRef.current.id); } catch { /* already gone */ }
      }

      pendingSourceRef.current = source;
      // Prevent the click event (which fires after mouseup) from immediately closing
      justCreatedRef.current = true;
      requestAnimationFrame(() => { justCreatedRef.current = false; });

      const doms = highlighter.getDoms(source.id);
      if (doms.length === 0) return;
      const rect = doms[0].getBoundingClientRect();

      const spaceBelow = window.innerHeight - rect.bottom;
      const isFlipped = spaceBelow < 120;
      const toolbarTop = isFlipped ? rect.top - 4 : rect.bottom + 4;
      setToolbar({
        position: { top: toolbarTop, left: rect.left },
        targetText: source.text,
        highlightId: source.id,
        startMeta: source.startMeta,
        endMeta: source.endMeta,
        mode: "selection",
        flipped: isFlipped,
      });
    });

    return () => {
      highlighter.dispose();
      highlighterRef.current = null;
    };
  }, [content, annotationsEnabled]);

  // Toggle auto-highlight (text selection interception) based on annotation mode
  useEffect(() => {
    const highlighter = highlighterRef.current;
    if (!highlighter || !annotationsEnabled) return;
    if (!annotationMode) return;

    highlighter.run();
    return () => highlighter.stop();
  }, [annotationMode, annotationsEnabled, content]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    function handleClick(e: MouseEvent) {
      if (!container) return;
      if (!annotationsEnabled || !annotationModeRef.current) return;

      // `detail` 0 is a keyboard activation: it follows the link and must not annotate its block too.
      if (e.detail === 0 && (e.target as Element).closest("a")) return;

      // If toolbar just opened via CREATE (mouseup → CREATE → click), skip
      if (justCreatedRef.current) return;

      if (toolbarOpenRef.current) {
        const toolbarEl = document.querySelector("[data-annotation-toolbar]");
        if (toolbarEl?.contains(e.target as Node)) return;
        closeToolbar();
        return;
      }

      // If there's a text selection, let web-highlighter handle it via CREATE
      const sel = window.getSelection();
      if (sel && !sel.isCollapsed && sel.toString().trim().length > 1) return;

      const target = resolvePinpointTarget(e.target, e);
      if (!target || !container.contains(target)) return;

      activatePinpoint(target);
    }

    container.addEventListener("click", handleClick);
    return () => container.removeEventListener("click", handleClick);
  }, [closeToolbar, content, annotationsEnabled]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    function handleMouseMove(e: MouseEvent) {
      if (toolbarOpenRef.current || !annotationsEnabled || !annotationModeRef.current) return;

      const target = resolvePinpointTarget(e.target, e);
      if (target === hoverTargetRef.current) return;

      if (hoverTargetRef.current) {
        hoverTargetRef.current.removeAttribute("data-pinpoint-hover");
      }

      if (target && container!.contains(target)) {
        target.setAttribute("data-pinpoint-hover", "");
        hoverTargetRef.current = target;
      } else {
        hoverTargetRef.current = null;
      }
    }

    function handleMouseLeave() {
      if (hoverTargetRef.current) {
        hoverTargetRef.current.removeAttribute("data-pinpoint-hover");
        hoverTargetRef.current = null;
      }
    }

    container.addEventListener("mousemove", handleMouseMove);
    container.addEventListener("mouseleave", handleMouseLeave);
    return () => {
      container.removeEventListener("mousemove", handleMouseMove);
      container.removeEventListener("mouseleave", handleMouseLeave);
    };
  }, [content, annotationsEnabled]);

  // Escape handler — only closes the toolbar. Annotation mode exit is via Ctrl+Shift+H toggle.
  useEffect(() => {
    function handleKey(e: KeyboardEvent) {
      if (e.key !== "Escape") return;
      if (toolbarOpenRef.current) {
        e.preventDefault();
        closeToolbar();
      }
    }
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [closeToolbar]);

  useEffect(() => {
    if (!annotationMode || !annotationsEnabled) return;
    const container = containerRef.current;
    if (!container) return;

    function handleKey(e: KeyboardEvent) {
      if (!container) return;
      // Don't intercept when toolbar is open (toolbar handles its own keys)
      if (toolbarOpenRef.current) return;
      // Only capture when focus is in the right panel (not sidebar/terminal)
      const active = document.activeElement;
      if (active && !active.closest("[data-focus-zone='panel']") && active !== document.body) return;
      // Don't intercept when typing in an editable field (global comment textarea, etc.)
      const tag = (active as HTMLElement | null)?.tagName;
      if (tag === "TEXTAREA" || tag === "INPUT" || (active as HTMLElement | null)?.isContentEditable) return;

      const elements = Array.from(container.querySelectorAll<HTMLElement>("[data-annotatable]"));
      if (elements.length === 0) return;

      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        e.stopPropagation();

        // Clear previous hover
        if (hoverTargetRef.current) {
          hoverTargetRef.current.removeAttribute("data-pinpoint-hover");
          hoverTargetRef.current = null;
        }

        if (e.key === "ArrowDown") {
          navIndexRef.current = navIndexRef.current < elements.length - 1 ? navIndexRef.current + 1 : 0;
        } else {
          navIndexRef.current = navIndexRef.current > 0 ? navIndexRef.current - 1 : elements.length - 1;
        }

        const target = elements[navIndexRef.current];
        target.setAttribute("data-pinpoint-hover", "");
        hoverTargetRef.current = target;
        target.scrollIntoView({ block: "nearest", behavior: "smooth" });
        return;
      }

      if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        const target = elements[navIndexRef.current];
        if (!target) return;
        // Clear hover before activating pinpoint
        target.removeAttribute("data-pinpoint-hover");
        hoverTargetRef.current = null;
        activatePinpoint(target);
        return;
      }
    }

    window.addEventListener("keydown", handleKey, true);
    return () => window.removeEventListener("keydown", handleKey, true);
  }, [annotationMode, annotationsEnabled, activatePinpoint]);

  useEffect(() => {
    if (!annotationMode) {
      navIndexRef.current = -1;
    }
  }, [annotationMode]);

  // Close toolbar on scroll (prevents sticky toolbar)
  useEffect(() => {
    const scrollParent = containerRef.current?.closest(".overflow-y-auto");
    if (!scrollParent) return;

    function handleScroll() {
      if (toolbarOpenRef.current) closeToolbar();
    }
    scrollParent.addEventListener("scroll", handleScroll);
    return () => scrollParent.removeEventListener("scroll", handleScroll);
  }, [closeToolbar]);

  // Restore persisted annotations + apply gutter indicators via DOM
  useEffect(() => {
    const highlighter = highlighterRef.current;
    const container = containerRef.current;
    if (!highlighter || !container) return;

    // Clear all highlights and gutter dots when annotations are empty
    if (annotations.length === 0) {
      container.querySelectorAll("mark[data-highlight-id]").forEach((el) => {
        try { highlighter.remove((el as HTMLElement).dataset.highlightId!); } catch { /* already gone */ }
      });
      return;
    }

    // Skip if content is empty (plan not loaded yet)
    if (!content) return;

    let cancelled = false;

    function restoreAnnotations() {
      if (cancelled || !highlighter || !container) return;

      if (!container.querySelector("[data-annotatable]")) {
        requestAnimationFrame(restoreAnnotations);
        return;
      }


      // Remove orphaned marks (annotations that were deleted)
      const currentIds = new Set(annotations.map((a) => a.id));
      container.querySelectorAll("mark[data-highlight-id]").forEach((el) => {
        const id = (el as HTMLElement).dataset.highlightId ?? "";
        if (!currentIds.has(id)) {
          try { highlighter.remove(id); } catch { /* already gone */ }
        }
      });

      restoringRef.current = true;
      for (const ann of annotations) {
        if (ann.target === "[global]") continue;

        let restored = false;

        // Check if already restored from a previous render cycle
        const existing = highlighter.getDoms(ann.id);
        if (existing.length > 0) {
          restored = true;
        }

        // Try fromStore first (exact position match)
        if (!restored && ann.startMeta?.parentTagName) {
          try {
            highlighter.fromStore(ann.startMeta, ann.endMeta, ann.target, ann.id);
            restored = highlighter.getDoms(ann.id).length > 0;
          } catch {
            // DomMeta doesn't match current DOM structure
          }
        }

        // Fallback: text search + fromRange (reliable across re-renders)
        if (!restored) {
          const range = findTextInDOM(container, ann.target);
          if (range) {
            try {
              const source = highlighter.fromRange(range);
              // Remap: web-highlighter assigned its own ID, but we need ours for scroll
              // Store the mapping — the mark will have source.id as data-highlight-id
              // Update the mark attribute to use our annotation ID
              const doms = highlighter.getDoms(source.id);
              for (const dom of doms) {
                dom.setAttribute("data-highlight-id", ann.id);
              }
              restored = true;
            } catch {
              // Text not found or range invalid
            }
          }
        }

        if (restored) {
          // Apply type class — try via highlighter API first, fallback to direct DOM
          try {
            highlighter.addClass(ANNOTATION_TYPE_CLASSES[ann.type], ann.id);
          } catch {
            // Fallback: apply class directly to DOM marks (needed when ID was remapped)
          }
          const doms = document.querySelectorAll(`.annotatable-plan mark[data-highlight-id="${ann.id}"]`);
          for (const dom of doms) {
            dom.classList.add(ANNOTATION_TYPE_CLASSES[ann.type]);
          }
        }
      }
      restoringRef.current = false;
      cleanWhitespaceMarks();
      setTimeout(cleanWhitespaceMarks, 100);
      setTimeout(cleanWhitespaceMarks, 300);
    }

    const frame = requestAnimationFrame(restoreAnnotations);
    return () => { cancelled = true; cancelAnimationFrame(frame); };
  }, [annotations, content]);

  // Load annotations from SQLite. Separate keys per scope so switching
  // plan↔spec re-loads the right set.
  useEffect(() => {
    const parseRows = (rows: unknown) =>
      (rows as Array<{
        id: string;
        ann_type: string;
        target: string;
        content: string;
        start_meta: string;
        end_meta: string;
      }>).map((r) => ({
        id: r.id,
        type: r.ann_type as AnnotationType,
        target: r.target,
        content: r.content,
        startMeta: JSON.parse(r.start_meta || "{}"),
        endMeta: JSON.parse(r.end_meta || "{}"),
      }));

    if (scope?.kind === "spec") {
      const key = `spec:${scope.specPath}`;
      if (loadedRef.current === key) return;
      loadedRef.current = key;
      invoke("get_spec_annotations", { specKey: scope.specPath }).then((rows) => {
        setSpecAnnotationMap((prev) => ({ ...prev, [scope.specPath]: parseRows(rows) }));
      }).catch(console.error);
      return;
    }

    if (!sessionId) return;
    const key = `plan:${sessionId}`;
    if (loadedRef.current === key) return;
    loadedRef.current = key;
    invoke("get_annotations", { sessionId }).then((rows) => {
      setAnnotationMap((prev) => ({ ...prev, [sessionId]: parseRows(rows) }));
    }).catch(console.error);
  }, [sessionId, scope, setAnnotationMap, setSpecAnnotationMap]);

  // Stale annotations toast
  useEffect(() => {
    if (prevContentRef.current !== content && annotations.length > 0) {
      addToast({
        message: "Plan updated",
        description: "Annotations may be stale. Clear them if they no longer apply.",
        type: "info",
      });
    }
    prevContentRef.current = content;
  }, [content, annotations.length, addToast]);

  return (
    <>
      <div className={MARKDOWN_CONTAINER_CLASS}>
        <div
          ref={containerRef}
          data-markdown-view
          className={`annotatable-plan prose-invert ${markdownWidthClass(reading)} px-4 py-3 text-[12px] text-text [overflow-wrap:anywhere] ${annotationMode ? "annotation-mode-active" : ""}`}
        >
          <PlanMarkdown content={content} />
        </div>
      </div>

      {/* Outside the @container: a query container may be the containing block of this fixed toolbar. */}
      {toolbar && (
        <div data-annotation-toolbar>
          <PlanAnnotationToolbar
            position={toolbar.position}
            targetText={toolbar.targetText}
            highlightId={toolbar.highlightId}
            startMeta={toolbar.startMeta}
            endMeta={toolbar.endMeta}
            mode={toolbar.mode}
            flipped={toolbar.flipped}
            onClose={closeToolbar}
            onConfirm={confirmToolbar}
          />
        </div>
      )}
    </>
  );
}

/// Find text in the container DOM, returning a Range for web-highlighter.
function findTextInDOM(container: HTMLElement, searchText: string): Range | null {
  if (!searchText || searchText.length < 2) return null;
  const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT);
  let node: Text | null;

  // Try exact match in a single text node first
  while ((node = walker.nextNode() as Text | null)) {
    const text = node.textContent ?? "";
    const idx = text.indexOf(searchText);
    if (idx !== -1) {
      const range = document.createRange();
      range.setStart(node, idx);
      range.setEnd(node, idx + searchText.length);
      return range;
    }
  }

  // Fallback: cross-node match (text spans multiple nodes)
  const walker2 = document.createTreeWalker(container, NodeFilter.SHOW_TEXT);
  let accumulated = "";
  const nodes: { node: Text; start: number }[] = [];
  while ((node = walker2.nextNode() as Text | null)) {
    const text = node.textContent ?? "";
    nodes.push({ node, start: accumulated.length });
    accumulated += text;
    const idx = accumulated.indexOf(searchText);
    if (idx !== -1) {
      const startEntry = nodes.find((n) => n.start + (n.node.textContent?.length ?? 0) > idx);
      if (!startEntry) return null;
      const range = document.createRange();
      range.setStart(startEntry.node, idx - startEntry.start);
      const endOffset = idx + searchText.length;
      const endEntry = nodes.find((n) => n.start + (n.node.textContent?.length ?? 0) >= endOffset);
      if (!endEntry) return null;
      range.setEnd(endEntry.node, endOffset - endEntry.start);
      return range;
    }
  }

  return null;
}
