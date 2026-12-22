export * as ClaudeIntegration from "./integration.js"

import type { Context } from "@opencode/plugin/effect/plugin"
import { Effect, Option, Stream, SubscriptionRef } from "effect"
import type { IntegrationConnection } from "../../../integration/connection.js"
import { Integration } from "../../../integration.js"
import { ClaudeAccount } from "./account.js"
import { ClaudeProbe } from "./claude/probe.js"
import type { ClaudeStatus } from "./claude/status.js"
import { ClaudeProvider } from "./provider.js"

export const METHOD_ID = "claude-login"

export const register = Effect.fn("ClaudeIntegration.register")(function* (ctx: Context) {
  yield* ctx.integration.transform((editor) => {
    editor.update(ClaudeProvider.ID, (integration) => {
      integration.name = ClaudeAccount.TITLE
    })
    editor.method.update({
      integrationID: ClaudeProvider.ID,
      method: { id: METHOD_ID, type: "external", label: "Claude Agent" },
    })
  })
})

// Reports an account's login problems on that account's own connection
export const track = Effect.fn("ClaudeIntegration.track")(function* (
  ctx: Context,
  status: ClaudeStatus.Interface,
  account: ClaudeAccount.Info,
) {
  yield* SubscriptionRef.changes(status.state).pipe(
    Stream.runForEach((state) =>
      Effect.gen(function* () {
        if (state.type === "checking") return
        const integration = yield* ctx.integration
          .get({ integrationID: Integration.ID.make(ClaudeProvider.ID) })
          .pipe(Effect.option, Effect.map(Option.getOrUndefined))
        const connection = integration?.data.connections.find(
          (item) => item.type === "credential" && item.id === account.credentialID,
        )
        if (!connection) return
        yield* ctx.integration.connection.status({
          integrationID: ClaudeProvider.ID,
          connection,
          status: problem(state),
        })
      }),
    ),
    Effect.forkScoped,
  )
})

function problem(state: ClaudeStatus.State): IntegrationConnection.Status | undefined {
  if (state.type === "missing")
    return {
      status: "needs_auth",
      message: "Claude Code is not installed. Install it, then run `claude auth login`.",
      url: "https://code.claude.com/docs/en/setup",
    }
  // The message already says what went wrong with Claude Code.
  if (state.type === "failed") return { status: "needs_auth", message: state.message }
  if (state.type === "ready" && !ClaudeProbe.isLoggedIn(state.probe.account))
    return { status: "needs_auth", message: ClaudeProbe.loginMessage(state.configDir) }
  return undefined
}
