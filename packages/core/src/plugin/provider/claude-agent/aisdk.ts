export * as ClaudeAISDK from "./aisdk.js"

import type { Context } from "@opencode/plugin/effect/plugin"
import { Effect } from "effect"
import { ClaudeAccount } from "./account.js"
import { ClaudeAccounts } from "./claude/accounts.js"
import { ClaudeQueryOptions } from "./claude/query-options.js"
import type { ClaudeSessions } from "./claude/sessions.js"
import { ClaudeAgentLanguageModel } from "./language-model/claude-agent-language-model.js"
import { ClaudeProvider } from "./provider.js"

export const register = Effect.fn("ClaudeAISDK.register")(function* (
  ctx: Context,
  sessions: ReadonlyMap<string, ClaudeSessions.Interface>,
) {
  const context = yield* Effect.context<never>()
  const run = Effect.runPromiseWith(context)
  yield* ctx.aisdk.hook(
    "sdk",
    (evt) =>
      Effect.sync(() => {
        if (evt.package !== ClaudeProvider.PACKAGE) return
        // opencode spreads the model's settings into options, next to the configured headers and body
        const connection = ClaudeQueryOptions.connectionEnv({
          settings: evt.options,
          headers: evt.options.headers,
          body: evt.options.body,
        })
        const configDirs = ClaudeQueryOptions.configDirs(evt.options.configDir)
        const account = evt.model.experimental?.account?.id ?? ClaudeAccount.ORIGINAL
        const dependencies: ClaudeAgentLanguageModel.Dependencies = {
          run: (request, signal) => {
            // OpenCode keeps this model, so it outlives an account that is removed, and one added again under its name.
            const own = sessions.get(account)
            if (!own) return Promise.reject(new Error("This Claude account was removed. Pick a model of another account."))
            const accounts = ClaudeAccounts.make({ sessions: own, storage: ctx.storage })
            return run(accounts.run(request, configDirs), { signal })
          },
        }
        evt.sdk = {
          languageModel: (modelID: string) => new ClaudeAgentLanguageModel.Model(modelID, dependencies, connection),
        }
      }),
    { providerID: ClaudeProvider.ID },
  )
})
