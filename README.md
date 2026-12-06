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
  "keyring_manager": false
}
```

| argument | what it is |
|---|---|
| `model` | The model to run. Required. |
| `keyring_manager` | Whether the agent itself may change the credentials in its keyring. Required. |
| `tools` | The built-in tools to switch on. Absent, every built-in tool is off. The MCP tools and `Skill` are on regardless. Optional. |
| `thinking` | Whether to think before answering. Optional. |
| `effort` | How much effort to spend thinking, with `thinking` on. Optional. |
| `dependencies` | The tool containers the agent depends on. Optional. |

No credential is an argument. What Claude Code signs in with is in the
agent's keyring: see "Credentials, and how a run chooses one".

## How it works

- **Claude Code is installed once for every agent of the image.** The
  first agent to start installs the latest version from npm and keeps
  the install in the compartment of the scope `image`. Every other
  agent unpacks it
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
  agent's compartment of the scope `instance`, and a run resumes it.
- **Chat only.** It takes text and images, and no structured decisions.
- **Records it does not know are skipped.** The harness reads Claude
  Code's output strictly for the kinds of record it knows, and passes
  over kinds it has never heard of, since the latest Claude Code says
  new ones.

## Credentials, and how a run chooses one

The agent holds no credential. Its keyring holds them: any number of
Claude Code OAuth tokens, each a subscription's, and at most one
Anthropic API key. A subscription has a usage limit, so runs are
spread over the tokens.

- **A run asks the keyring what to try, at its start.** It names its
  model, and is handed the credentials in the order to try them. The
  order is the keyring's: tokens lowest usage first, equal usage in
  random order; a token nobody has reported on, or whose interval has
  ended, counts as unused; a token exhausted for the model is left
  out while its interval runs; the API key is last.
- **Each Claude Code process is given exactly one credential.**
- **A turn that fails is judged when it ends**, from fields Claude Code
  reports and never from an error's wording:

  | failure | what happens |
  |---|---|
  | out of usage: a token at its subscription's limit, or either credential's account out of credits (`billing_error`) | the keyring is told `usage_limited`, a token's with the usage seen and the reset the refusal named; a notification says so; the next credential is tried |
  | authorization refused | the keyring is told `authorization_failure`; a notification says so; the next credential is tried |
  | anything else | the run's own fatal error; the keyring is told nothing, and nothing else is tried |

- **The same at the start of a run and in the middle of one.** A
  credential that failed is not tried again in that run. With none
  left, the last credential's notification is fatal, and the run ends.
- **A run that ends well tells the keyring `success`**, with the usage
  it saw, for the credential it finished on.
- **Reports are sent in the background.** A report is started the
  moment a turn is judged, and the run goes on to its next credential
  without waiting. Each is tried once. When everything else of the run
  is done, it waits for them all, whether they got through or not: a
  lost report costs a usage figure or a line of history, which the
  next run makes good.
- **A notification names a credential by its kind and its id in the
  keyring**, with a token's last four characters, such as
  `claude_code_oauth_token 3 (…a1b2)`. Never its value.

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
  tokens, in its compartment of the scope `template`.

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
- **A listed token carries its `usage`:** the fraction `used` in the
  current interval, when that interval ends as `resets_at`, when it
  was last `reported_at`, and the models it is `exhausted` for. Once
  `resets_at` has passed, the listing reads `used` 0, `resets_at`
  null and `exhausted` empty.
- **Who is served them.** Every request carries the caller the daemon
  attested. An agent whose image is the Claude Code agent's is served
  the tools only where its template's `keyring_manager` is `true`,
  which the keyring reads from the daemon. Every other caller is
  served them.
- **Its API is how the agent signs in.** Two requests beneath `/api`,
  which the agent makes through the daemon, and which only an agent
  of the keyring's image is answered. `keyring_manager` plays no part
  in them.

  | request | body | answer |
  |---|---|---|
  | `POST /api/credentials` | `{"model"}` | `{"credentials": [{"kind", "id", "ending", "credential"}]}`, in the order to try |
  | `POST /api/reports` | `{"kind", "id", "model", "status", "partial", "usage": {"used", "resets_at"}}` | `204`; `404` where the credential is gone |

  A report records a run of the credential, replaces a token's usage
  where it carries one, and on `usage_limited` adds the model to the
  token's `exhausted`. Where a token then has no reset still to come,
  its interval is taken to end in one hour.
- **What each side declares.** The keyring's image document states
  `"api": true`. The agent asks the daemon for `api` over the
  dependency tools attached to it. The keyring asks for `get` and
  `arguments` over the templates of the agents attached to it, to read
  `keyring_manager`.

## Images

| image | where | version | digest |
|---|---|---|---|
| the keyring | [`registry.diverge.network/ronald/cc-unofficial-keyring`](https://diverge.network/registry/ronald/cc-unofficial-keyring) | 1.0.1 | `sha256:137db1f15896982ea78e1dc0c12d6a45a0f1adc9248b290007322e106649f007` |
| the agent | [`registry.diverge.network/ronald/cc-unofficial-agent`](https://diverge.network/registry/ronald/cc-unofficial-agent) | 1.0.1 | `sha256:e093dea674605c313f82020df9c40251e8b8453efb2154ffd0511215ac984725` |

Each image is built for `linux/amd64` and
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
