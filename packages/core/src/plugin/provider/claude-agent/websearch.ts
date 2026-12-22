export * as ClaudeWebSearchProvider from "./websearch.js"

import type { Context } from "@opencode/plugin/effect/plugin"
import { Effect, Option, Stream } from "effect"
import type { ClaudeAccount } from "./account.js"
import { ClaudeAccounts } from "./claude/accounts.js"
import type { ClaudeIO } from "./claude/io.js"
import { ClaudeQueryOptions } from "./claude/query-options.js"
import { ClaudeWebSearch } from "./claude/websearch.js"
import { ClaudeProvider } from "./provider.js"

// Never made the default: users pick it in their config
export const register = Effect.fn("ClaudeWebSearchProvider.register")(function* (
  ctx: Context,
  io: ClaudeIO.Interface,
  accounts: () => readonly ClaudeAccount.Info[],
) {
  const claude = yield* ClaudeWebSearch.Service
  const state = { connected: (yield* ctx.integration.connection.active(ClaudeProvider.ID)) !== undefined }

  yield* ctx.websearch.transform((editor) => {
    if (!state.connected) return
    editor.add({
      id: ClaudeProvider.ID,
      name: "Claude Agent",
      execute: (input) => search(ctx, io, claude, accounts(), input.query),
    })
  })

  yield* ctx.event.subscribe({ types: ["credential.switched"] }).pipe(
    Stream.filter((event) => String(event.data.integrationID) === ClaudeProvider.ID),
    Stream.runForEach(() =>
      Effect.gen(function* () {
        state.connected = (yield* ctx.integration.connection.active(ClaudeProvider.ID)) !== undefined
        yield* ctx.websearch.reload()
      }),
    ),
    Effect.forkScoped({ startImmediately: true }),
  )
})

const search = Effect.fn("ClaudeWebSearchProvider.search")(function* (
  ctx: Context,
  io: ClaudeIO.Interface,
  claude: ClaudeWebSearch.Interface,
  accounts: readonly ClaudeAccount.Info[],
  query: string,
) {
  const executable = io.which()
  if (!executable) return yield* Effect.fail(new Error("Install Claude Code and run `claude auth login` first"))
  const provider = Option.getOrUndefined(yield* ctx.provider.get({ providerID: ClaudeProvider.ID }).pipe(Effect.option))
  const connection = ClaudeQueryOptions.connectionEnv({
    settings: provider?.data.settings,
    headers: provider?.data.headers,
    body: provider?.data.body,
  })
  // Chats move to the next account folder when a plan limit refuses them, and the search follows them there
  const last = yield* ctx.storage.get(ClaudeAccounts.LAST)
  // A search doesn't say which chat it is for, so it runs on the original login, or on another when that is removed.
  const other = accounts.some((account) => account.credentialID && !account.configDir)
    ? undefined
    : accounts.find((account) => account.configDir)
  const dir = other
    ? ClaudeQueryOptions.configDirs(other.configDir)[0]
    : ClaudeQueryOptions.configDirs(provider?.data.settings?.configDir).find((dir) => dir === last)
  return yield* claude.search(
    {
      executable,
      io,
      connection: ClaudeQueryOptions.withoutDefaultFolder(
        dir ? { ...connection, CLAUDE_CONFIG_DIR: dir } : connection,
        io,
      ),
    },
    query,
  )
})
