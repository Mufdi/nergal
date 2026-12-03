## Adversarial (opus)

### Important
No encontré nada Important.

- **Cobertura de la spec:** cada scenario del delta tiene implementación en `TerminalPane.tsx:128-166` y en `paneFrameClass.ts:1-25`. También tiene un test (`paneLabel.test.ts`, `paneFrameClass.test.ts`) o un paso de walk (4.5–4.12).
- **Interacciones revisadas sin defecto:**
  - **Mover `data-pane-id` al wrapper:** ningún otro código lo lee, así que no rompe nada.
  - **Ancho mínimo del pane:** solo usa el padding horizontal, que no cambia.
  - **Superposiciones:** el label está en `z-10`. El overlay de quake (`z-[45]`) y el iframe del browser (`z-40`) siguen por encima.
  - **Pane oculto en fullscreen:** usa `display:none`, así que su label tampoco se ve.
  - **Tooltip en fullscreen:** `cn("isolate z-50", "z-[70]")` resuelve a `z-[70]`, así que queda encima del contenedor de fullscreen.
- **Click en el label:** reproduce el mismo camino de foco que un click en el padding. El walk 4.10 lo cubre.

### Nits (max 5)
- [src/styles/globals.css:792] La regla `top: -1px` aplica a todos los labels cuando el glow está activo, también a los de panes sin foco. La intención del design D1 es tapar solo el anillo de 1px del pane con acento. Escenario: con glow activo y dos panes, el label del pane sin foco sobresale 1px sobre el borde muted. Se ve una franja de `bg-terminal-surface` sobre el fondo del workspace. Una opción es limitar la regla a `[data-pane-label]:has(+ .border-primary)`.
- [src/components/terminal/TerminalPane.tsx:159-164] El tooltip delay-0 abre siempre, aunque el nombre no esté truncado. La spec lo pide solo para nombres largos. Escenario: cruzas el label con el mouse y aparece un tooltip `side="bottom"` sobre la primera fila del terminal, con un nombre que ya se lee entero.
- [src/lib/paneLabel.ts:14] El design D4 dice que `text` vale `""` cuando el label no es visible. El código devuelve el texto de entrada igual. No cambia la UI, pero código y design no coinciden, y ningún test lo fija.
- [src/components/terminal/TerminalPane.tsx:150] La visibilidad se decide en dos lugares: `label.visible` y `session`. El chequeo de `session` solo sirve para que TypeScript sepa que no es null. Si FRI-644 agrega el label "Shell" sin sesión, esta guarda lo ocultaría sin aviso.
- [src/components/ui/tooltip.tsx:35-37] La indentación del tipo intersección `& { positionerClassName?: string } &` no sigue el estilo del resto del archivo.

### Verdict
PASS
