## Adversarial (opus)

### Important
- [src/stores/shortcuts.ts:557] `close-tab` (`Ctrl+W`) tiene `scope: "app"`. Con `keyboard_ownership: "agent"`, `shouldYieldToAgent` cede la tecla al PTY antes de `closeFocusedShellPane`. Así, `Ctrl+W` borra una palabra en el shell y no cierra el pane. Esto rompe dos cosas. Primero, el requisito "Close shortcuts close a focused shell pane" no pone ninguna condición de ownership. Segundo, la fila de `docs/patterns.md:55` dice que `Ctrl+W` cierra el pane y "is not readline's delete-word there", sin condición. También choca con `docs/shortcuts.md:80-84`. Ahí el override `Ctrl+W` del quake es independiente del modo, porque "a quake shell is nergal UI hosting a plain shell". El shell pane es el mismo concepto, pero ahora depende del modo. Escenario realista: un usuario con ownership "agent" pulsa `Ctrl+W` en el shell pane. El pane sigue abierto y la doc dice lo contrario. Hay que elegir una regla, documentarla en ambos docs y fijarla en la spec.

### Nits (max 5)
- [src/stores/panes.ts:85] `focusPaneBySessionAction` queda como alias de `focusPaneByKeyAction`. Solo lo usa `panes.test.ts:20`. Son dos nombres para una misma acción. Conviene migrar el test y borrar el alias.
- [src/stores/shellDisposal.ts:1] El registro del disposer vive en `shellDisposal.ts`, pero design D6, tasks 4.2/4.3a y el Impact de `proposal.md` lo ubican en `shellPanes.ts`. El Impact no menciona `shellDisposal.ts`. Es drift de documentación.
- [src/lib/shellPane.ts:49] El fallback `shiftKey && code === "BracketRight"` también acepta Alt+Shift en la tecla `+ * ~` del layout latinoamericano. Así, `Alt+*` abre un shell pane. Es el mismo patrón que `Ctrl+}` con el quake: bajo impacto, pero es una affordance que la spec no pide.
- [docs/patterns.md:55] La fila "Shell pane" entra en la tabla de capas, pero `Alt+}` no es una capa. Además, `docs/shortcuts.md:12-25` define un modelo de 4 capas: las features nuevas nacen en el leader. Una tecla Alt directa queda fuera de ese modelo y no está registrada como excepción. `comboSignature("alt+}")` devuelve `null`, así que el editor de keymap no detecta colisiones con `Alt+Shift+]`.
- [src/components/terminal/terminalService.ts:445-448] Hay un escenario "A close during the spawn leaves no PTY". Solo tiene el test del helper puro `isShellAssigned`. El flujo real de `showShellInPane` (disposer durante el `await`, luego kill) no tiene test ni paso de walk en tasks 9.x.

### Verdict
PASS with Important findings
