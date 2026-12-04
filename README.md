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
  "claude_code_oauth_tokens": ["a token from claude setup-token"]
}
```

| argument | what it is |
|---|---|
| `model` | The model to run. Required. |
| `claude_code_oauth_tokens` | Subscription tokens, each printed by `claude setup-token`: what Claude Code reads from `CLAUDE_CODE_OAUTH_TOKEN`. Any number. Required, and may be empty where there is an API key. |
| `anthropic_api_key` | One Anthropic API key: what Claude Code reads from `ANTHROPIC_API_KEY`. Optional. |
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

## Image

`registry.diverge.network/ronald/cc-unofficial-agent`, for
`linux/amd64` and `linux/arm64`.

| version | digest |
|---|---|
| 1.0.0 | not released yet |

[The image's document](.diverge/DIVERGE.md) states its arguments in
full, with their schema.

## Building

The crate takes the Diverge SDK from crates.io, so a build needs the
network and nothing beside this directory:

```sh
podman build -f Containerfile .
```

## Releasing

Change `version` in `Cargo.toml`, commit, and run the `release`
workflow by hand: Actions, release, Run workflow. It builds both
platforms on their own runners, pushes them, and tags the pair with the
version and `latest`. It signs in with no secret: the registry
repository lists this GitHub repository as a publisher.

## License

MIT. See [LICENSE](LICENSE).
