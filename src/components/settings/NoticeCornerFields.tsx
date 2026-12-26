import { Label } from "@/components/ui/label";
import { Select, type SelectOption } from "@/components/ui/select";
import { toasterPosition } from "@/lib/browser/toasterPosition";
import type { Config } from "@/lib/types";

const CORNER_OPTIONS: SelectOption[] = [
  { value: "top-left", label: "Top left" },
  { value: "top-right", label: "Top right" },
  { value: "bottom-left", label: "Bottom left" },
  { value: "bottom-right", label: "Bottom right" },
];

export function NoticeCornerFields({
  config,
  setConfig,
}: {
  config: Config;
  setConfig: (updater: (prev: Config) => Config) => void;
}) {
  const fields = [
    {
      key: "notice_corner",
      label: "Toasts and requests",
      value: toasterPosition(0, config.notice_corner),
    },
    {
      key: "notice_corner_browser",
      label: "While a browser page is visible",
      value: toasterPosition(1, undefined, config.notice_corner_browser),
    },
  ] as const;

  return (
    <div className="flex flex-col gap-3">
      {fields.map(({ key, label, value }) => (
        <div key={key} className="grid gap-1.5">
          <Label htmlFor={`setting-${key}`}>{label}</Label>
          <Select
            id={`setting-${key}`}
            value={value}
            onValueChange={(corner) => setConfig((prev) => ({ ...prev, [key]: corner }))}
            options={CORNER_OPTIONS}
          />
        </div>
      ))}
      <p className="text-xs text-muted-foreground">
        The first corner previews at once and is kept after Save. A browser page hides notices drawn over it, so pick a corner away from it.
      </p>
    </div>
  );
}
