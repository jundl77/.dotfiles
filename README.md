# My dotfile configs

One Python installer (`env_setup.py`) deploys the full dev setup on any
platform: packages, shell + editor + terminal config, Claude Code config, and shared Codex skills.

## Usage

```
git clone https://github.com/jundl77/.dotfiles ~/.dotfiles
cd ~/.dotfiles
python env_setup.py          # interactive menu: see what's installed, install what's not
python env_setup.py --status         # non-interactive status table
python env_setup.py --install all    # install everything missing, no menu
```

The first run creates `.venv/` next to the script and installs the two UI
libraries (`rich`, `questionary`) there, then re-executes itself — nothing is
installed into your system Python.

## What it manages

The same six components on every OS — each just does the platform-appropriate thing:

| Component | What it does |
|---|---|
| git | user.name/email, `co`/`br`/`ci`/`st`/`sm` aliases |
| system packages | winget (Windows: nvim, ripgrep, node) / brew (macOS) / apt (Linux) |
| vim/nvim | symlinks `vimrc` (as `init.vim` for nvim) + `ideavimrc`, vim-plug, `:PlugInstall`, prunes removed plugins, Mason installs pyright + lua-language-server (nvim 0.11+) |
| terminal setup | Windows: PowerShell profile (Agnoster-style prompt + unix aliases), execution policy, Meslo Nerd Font, Material Design color scheme, CSI-u keybinds so Ctrl+Shift+F/N reach nvim. macOS/Linux: fish config + bashrc hook |
| claude | symlinks `claude/settings.json`, `claude/CLAUDE.md`, and the shared `claude/skills` directory into `~/.claude` (machine-specific settings stay in `settings.local.json`) |
| codex skills | links `blind-naming-test` from `claude/skills` into `~/.codex/skills`, preserving `.system` and unrelated skills; refuses to replace a conflicting skill |

The shared `settings.json` carries the `claude-statusbar` status line as
`python -m claude_statusbar.cli render`. Two reasons it must stay in that exact
form, rather than the more obvious `cs render`:

- claude-statusbar's repair pass rewrites any command it doesn't recognise to an
  **absolute** `cs.EXE` path. Claude Code runs the status line through Git Bash on
  Windows, which eats the backslashes — the command silently becomes `command not
  found` and the bar just disappears. It only leaves the command alone when it
  contains `claude_statusbar`.
- That rewrite is an `os.replace()`, which would swap the `~/.claude/settings.json`
  symlink for a regular file and quietly detach it from this repo.

Bare `python` (no absolute path) keeps it portable across the three OSes. If
claude-statusbar isn't installed, the bar is simply absent — nothing else breaks.

Configs are **symlinked** into place so a `git pull` updates the live setup.
On Windows without symlink privilege it falls back to copying and tells you
(enable Developer Mode + sign out/in, then re-run to upgrade copies to links).
Pre-existing real files are backed up once as `<name>.backup`.

Run `python env_setup.py --install "codex skills"` to link the naming review skill
in Codex. This component requires symlink support (Developer Mode on Windows),
preserves conflicts, and never falls back to copies. Claude uses its existing
skills-directory link.

## vimrc

CLion-flavored nvim setup: Telescope for Go to File / Find in Path
(`Ctrl+Shift+N`/`Ctrl+Shift+F`, laid out like CLion's dialog — prompt on top,
matches, preview editor below; `,fd` greps an arbitrary directory; `Ctrl+P`,
`,ff`, `,fg` as universal fallbacks), `nvim-tree.lua` file-explorer sidebar
(`Ctrl+H`), and `nvim-lspconfig` + `mason.nvim` for Go to Declaration /
Implementation (`Ctrl+B`/`Ctrl+Alt+B`), Find Usages (`Alt+F7`), Rename
(`Shift+F6`), Quick Documentation (`Ctrl+Q`), Intentions (`Alt+Enter`),
Reformat (`Ctrl+Alt+L`), and next/prev error (`F2`/`Shift+F2`). Multi-cursor
is opt-in via `;m` (then `n` next / `q` skip / `Esc` exit).

The LSP features need nvim 0.11+; on older neovim (e.g. apt's) the vimrc
silently skips the LSP section and everything else still works. Plain vim is
still supported: nvim-only plugins and mappings are guarded, and vim gets
syntastic/YouCompleteMe instead.

## Notes

- `Ctrl+D` (CLion duplicate line) and `Ctrl+/` (CLion comment) are deliberately
  unmapped — they collide with vim's native scroll and the existing `Ctrl+C`
  comment binding.
- On macOS, install [Homebrew](https://brew.sh) first; on Windows, `winget`
  (ships with Windows 11) and Python 3 are the only prerequisites.

## Guide Overlay (Windows)

A small Rust/Win32 tool for temporary assistant-controlled desktop markers.
Source, commands, limitations, and validation are in [tools/guide-overlay](tools/guide-overlay/README.md).
Run windows/install-guide-overlay.ps1 in PowerShell to build and install it.
The installer copies the executable to LocalAppData/Programs/GuideOverlay and
adds the workflow from [codex/guide-overlay.md](codex/guide-overlay.md) to the
user's global Codex AGENTS.md, preserving other instructions. New Codex sessions
can discover the tool there. It adds no startup task or background capture.

Requires the Rust MSVC toolchain and Visual Studio C++ build tools to build.
The installed executable needs no Rust runtime. Generated binaries remain untracked.
