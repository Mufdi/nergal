Warning: this sign-in ends between 2026-12-04 and 2026-12-07 (in 4 days at the earliest). Renewing it does not move those dates. Run claude auth login before then, or use claude setup-token for unattended jobs.
## Re-evaluación (ronda 2)

Volví a comparar los anchors de Codex con `mcp_tool_call_0171.rs` y coinciden:

- `prepare_mcp_tool_approval` revisa `strict_auto_review` antes de mirar las annotations (`:1715-1741`).
- `requires_mcp_tool_approval` está en `:2855-2868`, `requires_mcp_tool_approval_for_mode` en `:2870-2882`, y `Writes` en `:2877-2879`.
- El rechazo con `Never` está en `:1892-1899`.
- `tool_info.tool.annotations` está en `:2238`.

Con esa lógica, la tabla del spec deja a las 15 tools en `NotRequired` bajo `Auto`. El predicado que describe el scenario "no tool needs Codex approval in auto mode" es el mismo que implementa Codex.

### Estado de los puntos de la ronda 1

| # | Estado |
|---|---|
| 1 | ✅ D2 ahora describe bien `send_to_session` (wake por PTY + submit). Risks tiene una entrada de inyección cross-session con los controles existentes como mitigación. |
| 2 | ✅ El comportamiento de CC quedó documentado en Context y Risks (serialización del shim), y el walk 2.6 lo cubre. La afirmación sobre el binario de CC no la puedo verificar desde el repo; la acepto como evidencia del autor. |
| 3 | ✅ 1.3 quedó como drift guard explícito, sin presentarse como Red. Extiende el test existente en `shim.rs:227`. |
| 4 | ✅ 2.3 cubre las precondiciones (versión, install, restart, MCP y cross-session habilitados), 2.4/2.5 piden sesión nueva, y 2.4 suma `create_worktree_session` y `cancel_worktree_request`. |
| 5 | ✅ El spec ahora dice "SHALL also state `destructiveHint` explicitly". |
| 6 | ✅ 1.2 replica el predicado `auto` de Codex, y 1.1 compara el objeto `annotations` completo. |
| 7 | ✅ El caso `approval_mode = "writes"` para `get_session` está en Risks. |
| 8 | ✅ La condición de strict auto review está en Risks. |
| 9 | ✅ `shim.rs:227` corregido, el problema del `#[path]` dentro del `mod tests` inline está explicado, y `directory.rs:173` y `:206` ya no se contradicen. |
| 10 | ✅ Rollout y rollback están en Impact y Risks. |

### Issues nuevos

1. **Low: el walk no cubre `request_session_resume` en Codex (tasks 2.4).** Es una de las 5 tools que cambian estado y D2 la menciona explícitamente, pero ningún paso la ejerce con Accept edits. El test 1.2 ya protege la parte de annotations, así que el riesgo real es bajo. Para cerrar las 5 tools, se puede agregar a 2.4 una llamada sobre una sesión terminada, que puede quedar pendiente del gate humano.

2. **Low: anchor impreciso en D2 e implementation.** `delivery.rs:31-39` apunta al doc comment del trait `SessionDelivery`, no a `wake_idle` en sí. La firma está alrededor de `:40` y la implementación de `AppBridge` que hace `paste_to_session` está cerca de `:84-96`. Conviene citar las dos líneas, igual que hacía la ronda 1 con `delivery.rs:32-40, 84+`.

No encontré defectos nuevos de correctness, concurrency ni security. El diff de producción se limita a un campo `annotations` por entry en `tool_definitions()`, y los tests protegen tanto la tabla como el objetivo.

VERDICT: APPROVED
