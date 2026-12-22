import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { appStore } from "@/stores/jotaiStore";
import { TooltipProvider } from "@/components/ui/tooltip";
import { barHasFocus, findHostMouseDown } from "./findBarEvent";
import { TerminalFindBar } from "./TerminalFindBar";
import { FindController } from "./terminalFind";

export interface FindMountOptions {
  sessionId: string;
  container: HTMLElement;
  invoke(command: string, args: Record<string, unknown>): Promise<unknown>;
  isRegistered(): boolean;
  isOnScreen(): boolean;
  onChange(): void;
  onClose(): void;
  onHostMouseDown(): void;
}

export interface FindMount {
  controller: FindController;
  render(): void;
  dispose(): void;
}

export function createFindMount(options: FindMountOptions): FindMount {
  const host = document.createElement("div");
  host.setAttribute("data-terminal-find", "");
  host.style.cssText = "position:absolute;top:6px;right:12px;z-index:3;display:none;max-width:calc(100% - 24px);";
  host.addEventListener("mousedown", (e) => {
    findHostMouseDown(e, {
      onHostMouseDown: options.onHostMouseDown,
      requestFocus: () => controller.requestFocus(),
    });
  });
  options.container.appendChild(host);

  let root: Root | null = null;
  let input: HTMLInputElement | null = null;
  const registerInput = (el: HTMLInputElement | null) => {
    input = el;
  };

  const controller = new FindController({
    sessionId: options.sessionId,
    invoke: options.invoke,
    isBarFocused: () => barHasFocus(options.isOnScreen(), host.contains(document.activeElement)),
    isRegistered: options.isRegistered,
    onChange: options.onChange,
    focusInputElement: () => {
      input?.focus();
      input?.select();
    },
  });

  function render(): void {
    if (!controller.isOpen()) {
      host.style.display = "none";
      root?.render(null);
      return;
    }
    host.style.display = "block";
    root ??= createRoot(host);
    root.render(
      <Provider store={appStore}>
        <TooltipProvider delay={0}>
          <TerminalFindBar
            controller={controller}
            counter={controller.counter()}
            onClose={options.onClose}
            registerInput={registerInput}
          />
        </TooltipProvider>
      </Provider>,
    );
  }

  function dispose(): void {
    controller.close();
    root?.unmount();
    root = null;
    host.remove();
  }

  return { controller, render, dispose };
}
