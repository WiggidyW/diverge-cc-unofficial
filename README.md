# diverge-cc-unofficial

An unofficial [Diverge](https://github.com/divergenetwork/Diverge) agent
that runs Claude Code: each
run is handed to Claude Code, whose tools are the tools Diverge serves
the agent.

This project is not made, endorsed or supported by Anthropic. Claude
Code's own terms apply to you. The image does not contain Claude Code:
the agent installs the latest version from the npm registry, and with
`use_install_cache` keeps it for every agent of the image.

Two images, each with a page of its own that says how to set it up and
use it:

| image | what it is |
|---|---|
| [`cc-unofficial-agent`](cc-unofficial-agent/.diverge/DIVERGE.md) | The agent. You give it a model and say which of Claude Code's built-in tools are on. It takes chat, with text and images. |
| [`cc-unofficial-keyring`](cc-unofficial-keyring/.diverge/DIVERGE.md) | The agent's keyring: the tool that holds what Claude Code signs in with, one Anthropic API key and any number of Claude Code OAuth tokens. Every agent of the image shares one. |

What to know first:

- **No credential is an argument.** You put a subscription's token, or
  an API key, in the keyring once, and every agent of the image signs
  in from it.
- **Several subscriptions are spread over.** Each run starts on the
  token with the most usage left, and moves to the next when one runs
  out, the API key last.
- **Claude Code's version is not fixed.** The agents run the latest,
  fetched from npm, which may change every two days.

## Images

What follows is for building and releasing the images. Using them
takes nothing below this line but the table of digests.

| image | where | version | digest |
|---|---|---|---|
| the keyring | [`registry.diverge.network/ronald/cc-unofficial-keyring`](https://diverge.network/registry/ronald/cc-unofficial-keyring) | 1.0.3 | `sha256:3ab7eed82574ce2581a217eec35b6de47babd134c552f9330d389b2a32656f60` |
| the agent | [`registry.diverge.network/ronald/cc-unofficial-agent`](https://diverge.network/registry/ronald/cc-unofficial-agent) | 1.0.3 | `sha256:32302a5ee92f8e67c70efe423d676c760ec53a435ce0147f3c1114862bdefb91` |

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
  Then put the same digest in the keyring template the agent's own
  `DIVERGE.md` shows.
- **It signs in with no secret:** each registry repository lists this
  GitHub repository as a publisher.
- **The version of Diverge it is built for** is the version of the
  `diverge-sdk` dependency in the root's `[workspace.dependencies]`.
  The registry is told it of the image just published. The dependency
  must name one version, as `"1.0.4"` or `{ version = "1.0.4" }` do.

## License

MIT. See [LICENSE](LICENSE).
