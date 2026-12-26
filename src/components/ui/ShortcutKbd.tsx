import { Kbd, type KbdProps } from "@/components/ui/kbd";
import { useShortcutHints } from "@/hooks/useShortcutHints";

export function ShortcutKbd({
  action,
  tone,
  spaced = true,
}: {
  action: string;
  tone?: KbdProps["tone"];
  /// False inside a container that already spaces its children.
  spaced?: boolean;
}) {
  const { keys } = useShortcutHints();
  return keys(action)?.map((k, i) => (
    <Kbd key={i} keys={k} tone={tone} className={spaced && i > 0 ? "ml-0.5" : undefined} />
  ));
}
