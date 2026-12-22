import { define, type Context } from "@opencode/plugin/effect/plugin"
import { Effect, Option, Stream } from "effect"
import { ClaudeAccount } from "./account.js"
import { ClaudeAccounts } from "./claude/accounts.js"
import { ClaudeIO } from "./claude/io.js"
import { ClaudeSessions } from "./claude/sessions.js"
import { ClaudeStatus } from "./claude/status.js"
import { ClaudeAISDK } from "./aisdk.js"
import { ClaudeInstructions } from "./instructions.js"
import { ClaudeIntegration } from "./integration.js"
import { ClaudeProvider } from "./provider.js"
import { ClaudeSessionHooks } from "./session.js"
import { ClaudeWebSearchProvider } from "./websearch.js"
import { Environment } from "../../../environment/index.js"
import type { PluginInternal } from "../../internal.js"

export const ID = "opencode.provider.claude-agent"

// Tests pass a fake ClaudeIO here. The registry lives outside setup's scope, so a reload can adopt its processes.
// Restart tests pass their own and close it, as an exiting opencode would.
export const make = (io: ClaudeIO.Interface, registry = ClaudeSessions.registry()) =>
  define({
    id: ID,
    effect: Effect.fn("ClaudeAgent.Plugin")(function* (ctx) {
      // Claude Agent runs the local `claude` binary, so skip it where opencode cannot start local processes.
      const environment = yield* Effect.serviceOption(Environment.Service)
      const remote = Option.isSome(environment) && !environment.value.local
      if (remote) return

      const lists = new Map<string, ClaudeProvider.List>()
      const sessions = new Map<string, ClaudeSessions.Interface>()
      yield* ClaudeProvider.register(ctx, lists)
      yield* ClaudeIntegration.register(ctx)
      yield* ClaudeAccount.run(
        ctx,
        Effect.fn("ClaudeAgent.account")(function* (account: ClaudeAccount.Info) {
          const status = yield* ClaudeStatus.make(
            io,
            () => ClaudeProvider.connection(ctx, account),
            () => ClaudeProvider.configDirs(ctx, account),
          )
          const own = yield* registry.attach({ io, status, storage: ctx.storage, directory: ctx.location.directory })
          yield* Effect.acquireRelease(
            Effect.sync(() => sessions.set(account.id, own)),
            () => Effect.sync(() => sessions.delete(account.id)),
          )
          // The registry holds every account's chats, so one listener stops them all.
          if (account.id === ClaudeAccount.ORIGINAL) yield* stopWithSession(ctx, own)
          yield* ClaudeProvider.track(ctx, status, io, account, lists)
          yield* ClaudeIntegration.track(ctx, status, account)
          return { refresh: status.refresh() }
        }),
      )
      yield* ClaudeAISDK.register(ctx, sessions)
      yield* ClaudeSessionHooks.register(ctx)
      yield* ClaudeInstructions.register(ctx)
      yield* ClaudeWebSearchProvider.register(ctx, io, () => [...lists.values()].map((list) => list.account))
    }),
  } satisfies PluginInternal.InternalPlugin)

const stopWithSession = Effect.fn("ClaudeAgent.stopWithSession")(function* (
  ctx: Context,
  sessions: ClaudeSessions.Interface,
) {
  yield* ctx.event
    .subscribe({
      types: [
        "session.execution.succeeded",
        "session.execution.failed",
        "session.execution.interrupted",
        "session.deleted",
      ],
    })
    .pipe(
      Stream.runForEach((event) => {
        if (event.type !== "session.deleted") return sessions.idle(event.data.sessionID)
        return Effect.andThen(
          sessions.remove(event.data.sessionID),
          ctx.storage.remove(ClaudeAccounts.key(event.data.sessionID)),
        )
      }),
      Effect.forkScoped({ startImmediately: true }),
    )
  // A finished subagent is rarely messaged again, so its process stops without waiting for IDLE_MS.
  // Background work, its own or a descendant's, wakes it again, so its process stays until none is left.
  yield* ctx.session.hook("experimental.idle", (event) =>
    Effect.gen(function* () {
      if (event.background.length > 0) return
      const session = yield* ctx.session.get({ sessionID: event.sessionID }).pipe(Effect.option)
      if (Option.isSome(session) && session.value.parentID) yield* sessions.retire(event.sessionID)
    }),
  )
})

export const ClaudeAgentPlugin = make(ClaudeIO.real)
