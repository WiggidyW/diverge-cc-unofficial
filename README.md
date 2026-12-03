# diverge-cc-unofficial

An unofficial [Diverge](https://github.com/divergenetwork/Diverge) agent
that runs Claude Code: each
run is handed to Claude Code, whose tools are the tools Diverge serves
the agent.

This project is not made, endorsed or supported by Anthropic. Claude
Code's own terms apply to you. The image does not contain Claude Code:
the agent installs the latest version from the npm registry when its
container starts.

It began as a copy of the `cc` agent in the Diverge repository.

## Making one

The agent's template arguments:

```json
{
  "model": "the model to run"
}
```

| argument | what it is |
|---|---|
| `model` | The model to run. Required. |
| `tools` | The built-in tools to switch on. Absent, every built-in tool is off. The MCP tools and `Skill` are on regardless. Optional. |
| `thinking` | Whether to think before answering. Optional. |
| `effort` | How much effort to spend thinking, with `thinking` on. Optional. |
| `dependencies` | The tool containers the agent depends on. Optional. |

No argument is a credential: Claude Code logs in by itself.

## How it works

- **Claude Code is installed at start, at its latest version.** No
  version is pinned, so a container runs whatever was newest when it
  started, and a release this agent cannot drive breaks the image
  until a new one is published. A starting container needs the npm
  registry reachable.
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
