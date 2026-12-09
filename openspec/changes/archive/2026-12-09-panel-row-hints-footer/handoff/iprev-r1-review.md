1. **High**: la task 1.1 no se puede hacer tal como está escrita. `vitest.config.ts:13` solo incluye `src/**/*.test.ts` y corre en node, sin jsdom ni testing-library. Además `LinearIssueRow` (`LinearPanel.tsx:1636`) y `TaskRow` (`ClickUpPanel.tsx:1070`) no se exportan y dependen de atoms. Fix: sacar las clases de row-actions y de list-name a un módulo puro y testear esos strings.

2. **High**: la task 2.1 es tautológica. Compara las keys del footer con los strings de `*_ACTION_LABELS`, no con los handlers. Los dispatchers reales son `VERB_KEYS` en `LinearTaskDetail.tsx:93` y en `ClickUpTaskDetail.tsx:80`. El scenario "Footer keys match the handlers" queda sin test real. Fix: exportar `VERB_KEYS` a un módulo compartido que usen tanto el handler como el módulo de hints.

3. **Medium**: implementation.md, en "Verified codebase facts", ubica mal los verbos. En `ClickUpPanel.tsx:453-610` no hay ningún verbo. Los verbos de los dos paneles se procesan en `LinearTaskDetail.tsx:90-180` y en `ClickUpTaskDetail.tsx:78-118`. Hay que corregir esos anchors.

4. **Medium**: el contenido del footer queda abierto ("at least"). Los handlers también atienden:
   - `Space` subtree (`LinearPanel.tsx:756`) y `←/→` sobre los grupos (`:802`).
   - `A/H/E` (`:737`) y `Ctrl+C` copy (`:690`, `ClickUpPanel.tsx:474`).
   - `V` vault (`LinearPanel.tsx:722`) y `Shift+←/→` para cambiar de vista (`:373`).

   design.md D2 debe fijar la lista exacta por panel.

5. **Medium**: hay verbos condicionales y el scenario dice "every key SHALL fire".
   - `R` solo actúa si la fila está bound o pinned (`LinearTaskDetail.tsx:167`, `ClickUpTaskDetail.tsx:107`).
   - `C` en ClickUp exige que esté bound (`:109`); `C` en Linear exige una sesión activa (`LinearTaskDetail.tsx:173`).
   - `O` en ClickUp exige una URL https.

   El scenario necesita un calificador.

6. **Medium**: en Linear, `O` no hace nada sobre las filas del mirror (`LinearTaskDetail.tsx:137`); solo actúa en las filas del vault. El footer de Linear no debe listar `O`, o debe marcarlo como vault-only.

7. **Medium**: el riesgo de altura está subestimado. `HintBar` usa flex-wrap (`hint-bar.tsx:8`); con ~10 hints en un panel angosto ocupa 3-4 líneas, no ~24 px. El sidebar resuelve esto con `hintWidthBand` (`sidebarHints.ts:44`). Hay que definir un modo solo keys o un subset para anchos chicos.

8. **Low**: los estados de carga viven dentro del scroll container (`LinearPanel.tsx:1363`, `ClickUpPanel.tsx:866`). El footer es un sibling, así que necesita un predicado explícito: `!isLoading && visibleCount > 0`. Falta decidir el caso de la lista vacía ("No issues").

9. **Low**: implementation.md, en Edge cases, dice "error states render no footer". Pero el sync error es un banner sobre la lista, que se sigue mostrando (`ClickUpPanel.tsx:851`). Ocultar el footer ahí contradice D3; hay que aclararlo.

10. **Low**: quedan WHY comments obsoletos en `LinearPanel.tsx:1926-1927` y `ClickUpPanel.tsx:1301-1303`. Describen el comportamiento que se elimina y ninguna task los quita.

11. **Low**: `docs/design.md:306-307` enumera los consumidores de `HintBar`. Ninguna task agrega ahí los dos paneles nuevos.

12. **Low**: la task 3.2 escribe una ruta del home del operador (`~/.claude/...`) en un archivo versionado. Conviene reemplazarla por una descripción.

13. **Low**: la spec de Linear (MODIFIED) sigue diciendo solo `Alt+↑/↓`. El panel acepta también `↑/↓` sin modificador (`LinearPanel.tsx:775`), que es lo que mostrará el footer. Conviene mencionar ambos.

Sin issues de concurrency, security ni rollback: el cambio es CSS más footers estáticos y se revierte limpio.

VERDICT: REVISE
