# diverge-cc-unofficial

An unofficial [Diverge](https://github.com/divergenetwork/Diverge) agent
that runs Claude Code: each
run is handed to Claude Code, whose tools are the tools Diverge serves
the agent.

This project is not made, endorsed or supported by Anthropic. Claude
Code's own terms apply to you. The image does not contain Claude Code:
the agent installs the latest version from the npm registry.

It began as a copy of the `cc` agent in the Diverge repository.

## Making one

The agent's template arguments:

```json
{
  "model": "the model to run",
  "claude_code_oauth_tokens": ["a token from claude setup-token"],
  "keyring_manager": false
}
```

| argument | what it is |
|---|---|
| `model` | The model to run. Required. |
| `claude_code_oauth_tokens` | Subscription tokens, each printed by `claude setup-token`: what Claude Code reads from `CLAUDE_CODE_OAUTH_TOKEN`. Any number. Required, and may be empty where there is an API key. |
| `anthropic_api_key` | One Anthropic API key: what Claude Code reads from `ANTHROPIC_API_KEY`. Optional. |
| `keyring_manager` | Whether the agent itself may change the credentials in its keyring. Required. |
| `tools` | The built-in tools to switch on. Absent, every built-in tool is off. The MCP tools and `Skill` are on regardless. Optional. |
| `thinking` | Whether to think before answering. Optional. |
| `effort` | How much effort to spend thinking, with `thinking` on. Optional. |
| `dependencies` | The tool containers the agent depends on. Optional. |

There must be at least one credential: a token, or the key. The
credentials are arguments of the template, so whoever may read the
template's arguments may read them.

## How it works

- **Claude Code is installed once for every agent of the image.** The
  first agent to start installs the latest version from npm and keeps
  the install in the image's database. Every other agent unpacks it
  and downloads nothing. Agents that start together wait on one lock,
  and only the first of them installs.
- **It is checked for a newer version every 48 hours.** The next agent
  to start after that asks npm what the latest version is, and
  installs it only if it is newer. If npm cannot be reached, the kept
  install is used as it is.
- **No version is pinned.** Every agent of the image runs one version,
  which changes at most every 48 hours. A release this agent cannot
  drive breaks the image until a new one is published.
- **Only the install is kept.** What Claude Code signs in with stays
  the agent's own.
- **Installs are kept apart by CPU architecture**, since they differ.
- **One agent, one conversation.** The conversation is kept in the
  agent's `instance` database, and a run resumes it.
- **Chat only.** It takes text and images, and no structured decisions.
- **Records it does not know are skipped.** The harness reads Claude
  Code's output strictly for the kinds of record it knows, and passes
  over kinds it has never heard of, since the latest Claude Code says
  new ones.

## Credentials, and how a run chooses one

An agent has any number of subscription tokens and at most one API
key. A subscription has a usage limit, so runs are spread over the
tokens:

- **Usage is kept per token, for every agent of the image.** One row a
  token in the image's database, keyed by the token's SHA-256: the
  fraction used, when it resets, and the models the token is refusing.
  It is read and written with no lock; every write is one statement.
- **Every run works out its own order, at its start.** Tokens are
  tried lowest usage first, equal usage in random order. A token with
  no row, or whose reset has passed, counts as unused. A token marked
  as refusing the agent's model is left out until that lifts. The API
  key is last.
- **Each Claude Code process is given exactly one credential.**
- **A turn that fails is judged when it ends**, from fields Claude Code
  reports and never from an error's wording:

  | failure | what happens |
  |---|---|
  | out of usage | the token's usage is written, the model is marked refused on it until the reported reset (an hour if none was reported), a notification says so, the next credential is tried |
  | authorization refused | nothing is written, a notification says so, the next credential is tried |
  | anything else | the run's own fatal error; nothing else is tried |

- **The same at the start of a run and in the middle of one.** A
  credential that failed is not tried again in that run. With none
  left, the last credential's notification is fatal, and the run ends.
- **A run that ends well writes the usage it saw** for the token it
  finished on.
- **A notification names a credential by its place**, such as
  `claude_code_oauth_tokens[1]`, never by its value.

### Carrying a run to another credential

Claude Code is stopped and started again, signed in with the next
credential.

- **If Claude Code had said nothing yet in the run,** the conversation
  is put back as it stood before the run, and the run's messages are
  sent again.
- **If it had spoken,** the new process resumes the session on disk.
  Claude Code does not go on with a resumed session by itself, so the
  harness sends it the text `Continue.` in place of the message that
  was in flight. That text is no one's message, and is credited to
  nobody.
- **Messages enqueued meanwhile are kept** and handed to the new
  process. An enqueue is refused only once the whole run has ended.

### How a run ends

Claude Code does not exit when its work is done: it goes idle and
waits for more input. The harness has it say when it is idle, and ends
the run there once Claude Code has finished every message the run sent
it, which it reports message by message.

## The two images

- **`cc-unofficial-agent`** is the agent: the harness that runs Claude
  Code. It declares the keyring as its dependency by itself.
- **`cc-unofficial-keyring`** is the agent's keyring: a dependency tool
  that holds one Anthropic API key and any number of Claude Code OAuth
  tokens, in its template's database.

### The keyring

- **One for every agent of the agent's image.** The keyring is of
  scope `template`, and the agent declares it with one argument, the
  digest of the agent's own image. Every agent of that image declares
  the same keyring, whatever its own template.
- **Four tools keep the credentials:** `set_anthropic_api_key`,
  `list_claude_code_oauth_tokens`, `add_claude_code_oauth_token`,
  `delete_claude_code_oauth_token`. None returns a credential: the
  key is never read back, and a token is listed by its id and its
  last four characters.
- **Two more list runs:** `list_claude_code_oauth_token_runs` and
  `list_anthropic_api_key_runs`, newest first, by `limit` and an
  optional `before_index`. A run has an index, a time, and a status:
  `success`, `authorization_failure` or `usage_limited`, a failure
  also saying whether it was `partial` or up front. A credential's
  runs go with it for good: deleting a token deletes its runs, and
  setting the API key deletes the runs of the key it replaces.
  Nothing writes a run yet.
- **A listed token carries its `usage`:** the fraction `used` in the
  current interval, when that interval ends as `resets_at`, when it
  was last `reported_at`, and the models it is `exhausted` for. Once
  `resets_at` has passed, the listing reads `used` 0, `resets_at`
  null and `exhausted` empty. Nothing writes the usage yet: that is
  the keyring's API, which is not built.
- **Who is served them.** Every request carries the caller the daemon
  attested. An agent whose image is the Claude Code agent's is served
  the tools only where its template's `keyring_manager` is `true`,
  which the keyring reads from the daemon. Every other caller is
  served them.
- **The agent does not read the keyring yet.** It declares it every
  time, and signs in with the credentials of its own arguments, as
  "Credentials, and how a run chooses one" says.

## Images

| image | where | version | digest |
|---|---|---|---|
| the keyring | `registry.diverge.network/ronald/cc-unofficial-keyring` | 1.0.0 | not released yet |
| the agent | `registry.diverge.network/ronald/cc-unofficial-agent` | 1.0.0 | `sha256:bb33cf18b0677fbc12db3073cb3a208beb902faa0c2bb28d4473cbdbb1321b5b` |

The agent's 1.0.0 is from before the keyring: it declares none, and
takes no `keyring_manager`. Each image is built for `linux/amd64` and
`linux/arm64`. Each image's document states its arguments in full,
with their schema:

- [The agent's](cc-unofficial-agent/.diverge/DIVERGE.md)
- [The keyring's](cc-unofficial-keyring/.diverge/DIVERGE.md)

## Building

The repository is one workspace, and each image is built from its
root. The crates take the Diverge SDK from crates.io, so a build needs
the network and nothing beside the repository:

```sh
podman build -f cc-unofficial-keyring/Containerfile .
podman build -f cc-unofficial-agent/Containerfile .
```

## Releasing

Each image has a workflow, run by hand: on GitHub, **Actions**, then
**release keyring** or **release agent**, then **Run workflow**.

- **The version** is the `version` in the image's own `Cargo.toml`.
- **The keyring first, then the agent.** The agent names its keyring
  by digest: release the keyring, read its digest from the run's
  summary, set `KEYRING_DIGEST` in
  `cc-unofficial-agent/src/keyring.rs`, commit, and release the agent.
  Until that is set, the agent declares an image no registry holds.
- **It signs in with no secret:** each registry repository lists this
  GitHub repository as a publisher.
- **The version of Diverge it is built for** is the version of the
  `diverge-sdk` dependency in the root's `[workspace.dependencies]`.
  The registry is told it of the image just published. The dependency
  must name one version, as `"1.0.2"` or `{ version = "1.0.2" }` do.

## License

MIT. See [LICENSE](LICENSE).
