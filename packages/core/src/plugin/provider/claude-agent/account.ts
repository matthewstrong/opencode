export * as ClaudeAccount from "./account.js"

import type { Context } from "@opencode/plugin/effect/plugin"
import { Effect, Exit, Schema, Scope, Semaphore, Stream } from "effect"
import { Credential } from "../../../credential.js"
import { Integration } from "../../../integration.js"
import { Provider } from "../../../provider.js"

// One Claude Code login of the Claude Agent provider. Every account's models are listed side by side, and a model names
// its account in its ID, so a chat stays on the account it was started on.
export interface Info {
  readonly id: string
  // An added account's own login folder. The original account uses Claude Code's default, or `configDir` from config.
  readonly configDir?: string
  // Where the account's model list is saved
  readonly catalogKey: string
  // The name the user gave the account
  label?: string
  // The stored login. The original account works without one when config has an API key.
  credentialID?: Credential.ID
}

export const ORIGINAL = "original"
export const TITLE = "Claude Agent"

const integrationID = Integration.ID.make(Provider.ID.claudeAgent)
// Labels OpenCode gives a login that was saved without a name
const UNNAMED = /^(default|Claude Agent( \d+)?)$/
const SLUG = /^[a-z0-9][a-z0-9-]*$/
const isAdded = Schema.is(Schema.Struct({ account: Schema.String, configDir: Schema.optional(Schema.String) }))

// `@work/opus` is the Work account's `opus`. The original account's models keep Claude Code's own IDs.
export const modelID = (account: Info, id: string) => (account.id === ORIGINAL ? id : `@${account.id}/${id}`)

function fromCredential(credential: Credential.Info): Info {
  const label = UNNAMED.test(credential.label) ? undefined : credential.label
  const metadata = credential.value.type === "external" ? credential.value.metadata : undefined
  if (!isAdded(metadata) || metadata.account === ORIGINAL || !SLUG.test(metadata.account))
    return { id: ORIGINAL, catalogKey: "models", label, credentialID: credential.id }
  return {
    id: metadata.account,
    configDir: metadata.configDir ?? `~/.claude-${metadata.account}`,
    catalogKey: `models/${metadata.account}`,
    label: label ?? metadata.account,
    credentialID: credential.id,
  }
}

export interface Running {
  // Checks the login and the model list again
  readonly refresh: Effect.Effect<void>
}

// Runs `setup` for each account until it is removed. The original account runs even before it is connected.
export const run = Effect.fn("ClaudeAccount.run")(function* <E, R>(
  ctx: Context,
  setup: (account: Info) => Effect.Effect<Running, E, R>,
) {
  const credentials = yield* Credential.Service
  const scope = yield* Effect.scope
  const lock = yield* Semaphore.make(1)
  const active = new Map<string, Running & { readonly account: Info; readonly scope: Scope.Closeable }>()

  const sync = Effect.fn("ClaudeAccount.sync")(function* () {
    // Checking a login again stores a new credential before the old one is removed, so an account can have two. The
    // selected one comes last, after the newest.
    const wanted = new Map<string, Info>([[ORIGINAL, { id: ORIGINAL, catalogKey: "models" }]])
    for (const item of yield* credentials.list(integrationID)) {
      const account = fromCredential(item)
      wanted.set(account.id, account)
    }
    let changed = false
    for (const [id, entry] of active) {
      const next = wanted.get(id)
      if (next && next.configDir === entry.account.configDir) {
        changed ||= next.label !== entry.account.label || !next.credentialID !== !entry.account.credentialID
        entry.account.label = next.label
        if (next.credentialID === entry.account.credentialID) continue
        entry.account.credentialID = next.credentialID
        // OpenCode keeps a problem per connection, so a new connection starts with none, and the user may have just run
        // `claude auth login`.
        if (next.credentialID) yield* entry.refresh.pipe(Effect.forkIn(entry.scope))
        continue
      }
      active.delete(id)
      changed = true
      yield* Scope.close(entry.scope, Exit.void)
      // Another login can take the name later, and it may offer other models.
      yield* ctx.storage.remove(entry.account.catalogKey)
    }
    for (const [id, account] of wanted) {
      if (active.has(id)) continue
      const child = yield* Scope.fork(scope)
      const running = yield* setup(account).pipe(Scope.provide(child))
      active.set(id, { ...running, account, scope: child })
      changed = true
    }
    if (changed) yield* ctx.provider.reload()
  }, lock.withPermit)

  // Subscribe before the first read, so an account added in between is not missed.
  yield* ctx.event.subscribe({ types: ["credential.updated", "credential.switched"] }).pipe(
    Stream.filter((event) => event.data.integrationID === integrationID),
    Stream.runForEach(() => sync()),
    Effect.forkScoped({ startImmediately: true }),
  )
  yield* sync()
})
