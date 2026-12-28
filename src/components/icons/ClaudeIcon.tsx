import { forwardRef, type SVGProps } from "react";
import { siClaude } from "simple-icons";
import { BrandIcon } from "./BrandIcon";

export const ClaudeIcon = forwardRef<SVGSVGElement, SVGProps<SVGSVGElement> & { size?: number | string }>(
  ({ size = 24, ...props }, ref) => (
    <BrandIcon ref={ref} icon={siClaude} size={size} {...props} />
  ),
);

ClaudeIcon.displayName = "ClaudeIcon";
