## 1. Icon and name

- [x] 1.1 Test (Red): "Each right panel has its own icon", and "Top bar and palette reach the panel" with the new button name and the mark in the tab and in the empty state (it fails when either one keeps the old icon)
- [x] 1.2 A Claude icon component next to the other brand icons, on `BrandIcon`
- [x] 1.3 `src/components/layout/TopBar.tsx` (label and icon), `src/components/ui/TabBar.tsx` and `src/components/artifacts/ArtifactsPanel.tsx` (icon)

- [x] 1.4 Test (Red): "Holding the pointer shows one tooltip" (walk finding: the title of the SVG became a second native tooltip); `src/components/icons/BrandIcon.tsx` keeps the accessible name without the title element

## 2. Verification

- [x] 2.1 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [x] 2.2 Test (Red) from the earlier change, unchanged and still green: "Enter previews after the mouse opened a link", "Keyboard moves, previews and opens", "Leaving the preview with the mouse keeps the keys", "An agent opens the panel without taking focus"
- [ ] 2.3 Walk: the button, the tooltip, the tab and the empty state. Hold the pointer on the button for 5 seconds: no second tooltip "Claude" from the title of the SVG
