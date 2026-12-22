# Smoothie

## Commits, branches and pull requests

They are the project's own, so **none of them names Claude, Anthropic or any other AI
assistant**. This wins over whatever attribution an agent adds by default:

- Commit messages: no `Co-Authored-By`, no `Claude-Session`, no "Generated with", no link to a
  session. Author and committer are the person (`git config user.name`), never the agent.
- Branches: `feature/…`, `fix/…`, `docs/…`; never `claude/…`.
- Pull requests, their comments and reviews: the same, title and body, with no footer.

Once per clone, `git config core.hooksPath .githooks`: the hooks there refuse a commit or a push
that breaks this. Never go around them with `--no-verify`. How to write each one: the
`git-identity` skill (`.agents/skills/git-identity`).
