# The settings file

On the first normal launch after the rename, Ivy moves the previous configuration directory to
`ivy` if `ivy` does not exist. Settings, layout and recovery files move together unchanged. An
existing `ivy` directory takes precedence; the two directories are never merged. A failed move
stops startup rather than silently resetting preferences. Measurement runs skip this migration.
See [D87](02-decisions.md#d87--ivy-owns-its-runtime-and-configuration-names).

Where it goes: **`$XDG_CONFIG_HOME/ivy/config`** — or `~/.config/ivy/config` if
you do not have that variable set, and `%APPDATA%\ivy\config` on Windows
([D107](02-decisions.md#d107--on-windows-a-console-opens-powershell-and-the-configuration-lives-in-appdataivy)). Next to `layout.json`, which stores the opted-in arrangement and recovery context; this file can be written by hand or through Settings.

**If it does not exist, the terminal opens one fresh console.** You do not have to create it.

## Startup restoration

Choose Startup in Settings or write `startup.restore = none`, `layout`, `directories`, or `sessions`.
The default `none` opens one fresh console and preserves any previously saved layout. `layout`
restores the arrangement with fresh shells; `directories` also restores local working directories.
`sessions` adds the explicitly connected Codex, Claude Code and OpenCode integrations. Additional
windows open fresh and never replace the initial window’s snapshot, even after that window closes.

Open **Connect agents → Recover AI sessions** for the actual reporter status and the packaged
[adapter setup instructions](../integrations/session-recovery/README.md). Setup is explicit and
preserves existing hooks, plugins, authentication and HUD. Verified native capture currently requires
Linux; unsupported hosts or client topologies remain unverified. Ivy supplies the absolute
`IVY_SESSION_HELPER` location to each console and uses its existing `PANEL_ID`/`PANEL_DIR` endpoint;
never persist these per-console values in client configuration.

**Codex 0.167.0 restores its last hook-reported context.** Changing the visible conversation without
sending a message can leave the previous conversation recorded. Use the supported direct local
`--no-daemon` form; bounded `-c`/`--config` pairs after that flag are accepted for capture, never saved. Claude Code 2.1.319 and 2.1.321 use an official Mods live getter; OpenCode 1.18.31 uses an
official TUI plugin. No prompt is sent when restoring, and custom client flags, profiles and models
are not replayed. Only a fixed client and validated exact ID are saved, with a usable local directory.

Changes do not restart running consoles. Disabling recovery preserves the last saved snapshot;
lowering to directories removes AI metadata from the next successful save. A clean exit asks active
Claude/OpenCode reporters for a fresh read within one shared deadline; a missing confirmation keeps
the directory rather than recording an unconfirmed conversation. An unavailable saved target leaves
an explanation and a retained retry target. A client that rejects the target keeps its output visible;
typing, clicking its notice or pasting starts a fresh shell before any personal input reaches it.
Closing the console discards that console’s target. A crash recovers the last successfully saved snapshot.

## Directory of a new split

**Split right** and **Split down**, including their shortcuts and compact-menu entries, open the
new shell in the local working directory of the source console. A toolbar button uses its own
console even if another console has keyboard focus. A shortcut uses the focused console.

On Linux, Ivy uses the live foreground process directory when available. A local OSC 7 directory
report is used when native discovery is unavailable; a latest remote or invalid report prevents
using the local process directory. On macOS and Windows this currently requires OSC 7 reports from
the shell. Ivy does not install shell hooks or alter shell settings.

Without directory information the split opens in the usual default directory and explains that
on standard error. A known directory that is no longer available refuses the split and leaves the
original console in place. Directory removal during launch can still hit the dependency's home
fallback (D78). Shell startup files can change the directory after Ivy launches the shell.
New tabs retain their existing directory behaviour.

## Pane names and agent session titles

A console without a manual name follows the **terminal title published by its program**. Its
header and the board use the same name. A shell or another program can publish a title too; the
terminal does not infer which agent or session is running. Client prefixes and shortened names
are kept as published.

Double-click the console's name, or open its context menu and choose **Rename**, to set a manual
name. A nonblank manual name takes priority over later program titles and survives reopening the
application. Choose **Use terminal title**, or save an empty name, to resume following the latest
title. Cancel preserves the previous choice. Tab names stay manual.

Automatic titles are not saved: reopening the terminal starts fresh programs and waits for them
to publish their own titles. Before any title arrives, the name is `Console N`. An empty or invalid
latest title returns to that fallback. Titles are trimmed and limited to 128 Unicode scalars;
control characters are refused. An observed title is text only, never a command or an identity.

### Client setup

The client must publish its session name in its terminal title. Ivy does not change
client settings or read private session files to obtain a name.

- **Codex:** run `/title` and include the **thread** item. To keep only that item, the documented
  configuration is `[tui]` with `terminal_title = ["thread"]` in Codex's own `config.toml`.
  The documented default includes the spinner and project instead, so it need not show the session
  name. Use `/rename` to name the chat. See [Codex commands](https://learn.chatgpt.com/docs/developer-commands)
  and the [configuration sample](https://learn.chatgpt.com/docs/config-file/config-sample).
- **Claude Code:** the documented `terminalTitleFromRename` default is `true`, so `/rename` or
  `--name` can supply the terminal title. With that setting disabled, the title remains generated;
  with `CLAUDE_CODE_DISABLE_TERMINAL_TITLE=1`, title updates are disabled entirely. See
  [Claude Code settings](https://code.claude.com/docs/en/settings-reference#terminaltitlefromrename).
- **OpenCode:** enable terminal-title updates in the client. Current CLI documentation calls the
  setting `terminal.title`; check the documentation matching your installed version. The client
  can publish a prefix such as `OC |` and shorten long titles, which ivy keeps intact.
  See [OpenCode terminal settings](https://opencode.ai/docs/cli/config#terminal) and its
  [title publication code](https://github.com/anomalyco/opencode/blob/dev/packages/tui/src/app.tsx).

These sources describe client capabilities, not proof that every installed version has been
tested. Launch, rename, resume and switch behavior must be checked with the client version in use.
If a client does not publish a usable title, use a manual pane name.

### Reset and lifecycle limits

The last published title remains until another title or an explicit title-reset event replaces
it, or the console is recreated. A silent client exit does not identify a session ending. The
pinned terminal engine also clears its internal title on RIS (full terminal reset) without
publishing a title-reset event, so that reset alone does not clear the observed name. A shell
that publishes its own title can replace the agent's title on returning to its prompt.

## Connect agents

The **Connect agents** icon in the global title bar opens a setup guide. It is highlighted when no
console has a published panel. Once any console publishes a valid panel through MCP or `panel.json`,
the icon returns to its normal color. The same guide is available from the application menu.

Choose **Copy setup prompt** and paste it into the AI client running inside Ivy. The prompt asks
that client to check its inherited console identity, find the bridge, preserve its existing MCP
configuration, register the local stdio server if needed, and publish a test panel. It includes the
expected bridge path as JSON-encoded data. If the client needs a reconnect or restart to load new
tools, it explains that remaining step instead of claiming success.

**Manual setup and diagnostics** expands the published-panel and live-publisher counts, expected
bridge path, last file check and manual instructions. **Check bridge again** refreshes the check;
a missing sibling file does not mean the bridge is not installed somewhere else. Ivy only copies
text: it does not run these commands or edit the client's settings.

Tool discovery and publication are distinct: a client can know the tools without publishing a panel.
An empty console or ordinary shell is not an installation error. Close the guide with **×** at the top right or
Escape. Its clicks and keys, including those used to close it, do not reach the console. Opening the
guide changes no running programs or terminal sizes.

### Codex: forward identity and check the launch mode

In Codex's own `~/.codex/config.toml`, set the local stdio server's `command` to the verified
absolute bridge path and add `env_vars = ["PANEL_ID", "PANEL_DIR"]` to that server's table
(for example, `[mcp_servers.ivy]`). The [complete copyable Codex example](../README.md#codex-forward-identity-and-check-the-launch-mode)
is in the README. These settings belong to Codex, not Ivy's configuration file.

If an Ivy bridge entry already exists under another name, update that table and preserve its
command and other settings instead of adding a duplicate. `env_vars` forwards **variable names**
from the launching environment; on Windows also forward `PANEL_SERVER_PID`. Never save a console's actual `PANEL_ID` or `PANEL_DIR` in `env`.
See the [official Codex MCP configuration](https://learn.chatgpt.com/docs/extend/mcp?surface=cli).

In a newly opened ordinary Bash, Zsh or Fish console, type `codex`, `codex resume <session-id>`
or `codex fork <session-id>`. Ivy installs a console-local function after your shell startup and
uses the external client on your current PATH. On Linux, supported interactive sessions use the shared daemon after a bounded check for the remote
client options. The daemon/proxy protocol and the running MCP bridge's proof establish compatibility;
CLI and server versions do not control eligibility. Ivy never adds `--no-daemon` automatically.
Missing capabilities or failed shared setup stop the launch with a diagnostic. Other platforms and
advanced invocations preserve the original command with a panel-routing diagnostic. Ivy changes neither shell startup files nor Codex configuration.

Existing `codex` aliases or functions take precedence and produce a diagnostic. Explicit
`command codex`, absolute paths, unsupported shells and shells started with custom arguments bypass
this integration. Remote mode and administrative commands run unchanged. If automatic integration
is unavailable, check `codex --help` or `codex resume --help` and use the corresponding
`--no-daemon` form inside the intended console only when that command advertises it. Never persist
console identity values or pass an unsupported option.

Tool discovery alone proves no connection to a console. Successful pane-tool calls prove a usable
connection; observe a test status beside the intended console to confirm the target. To verify
independent routing, launch two Codex sessions in separate Ivy consoles with distinct test statuses
and confirm each appears only beside its originating console. Without that observation, report
native two-console verification as incomplete rather than claiming isolation is proved.

## Graphical settings

The global application menu in the integrated titlebar opens **Preferences**, including with a single tab.
The dialog groups Appearance, Cursor and Shortcuts,
with sidebar navigation on wide windows and horizontal navigation on compact ones.

Appearance groups **Theme & colors** together: the theme selector and a compact console-and-panel
preview sit side by side when there is room. The selector shows how many colors are customized,
because explicit colors remain applied above the selected theme. Open **Customize colors** to edit
or reset the six surface colors and expandable sixteen-color ANSI palette. Invalid color values
remain identified even when this group is folded. **Typography** follows with the lazily loaded
installed-font selector, size and text sample. The sample uses the selected font and point size
without changing the running consoles. Within the font list, Up/Down selects and scrolls to a family;
Enter dismisses the list without saving. Cursor and Shortcuts retain their existing controls.

Open the theme selector to search the offline catalog or filter it with **All**, **Dark** or
**Light**. Choose with the mouse or arrow keys; browsing updates only the draft and preview.
Escape dismisses an open theme, font or color popup before closing Settings.

The footer stays separate from scrolling content, with **Save and close** as its primary action,
**Save changes** as its secondary action, and Cancel and Restore defaults alongside them. Notices
and validation errors occupy a bounded area so they do not push saving outside the window.

**Saved changes apply without restarting ivy or its programs.** Opening Settings, editing
and Cancel change neither the running terminal nor the file. Restore defaults stages removal of
the supported overrides; only Save writes and applies them. Blank fields inherit the built-in default; `none` unbinds an action. Explicit
colours still override the selected theme. The cursor override retains its focus rules and its
fifteen-second inactivity stop.

**Save changes** writes and applies the draft while keeping Settings open. **Save and close** uses
the same save operation and dismisses Settings after success. An invalid value, unavailable font,
external-file conflict or write failure keeps the dialog and draft open with an explanation.

New or edited files saved through Settings declare `version=2`, using typographic points.
Legacy font sizes are converted when saving so their appearance stays the same.
Save explains invalid values and conflicting bindings before writing. Comments, unrelated entries,
unchanged supported entries, a byte-order mark and retained line endings survive. Changed keys are
rewritten consistently, including equivalent spellings; restoring a key removes its earlier
assignments as well. Existing line warnings are shown without making unrelated settings unusable.

If the file changed outside Settings, Save refuses and retains the draft: Cancel and reopen to load
the new file. A write or replacement failure leaves the old configuration in place. Comparison
cannot lock out an arbitrary editor writing between the final check and replacement; this is not a
cross-editor transaction. Symbolic links and unreadable, non-text, oversized or unsupported-version
files cannot be saved graphically; they need attention outside the screen.

The installed-font list is loaded only on explicit request. Merely opening Settings neither searches
fonts nor applies a font. Save prepares a newly selected font before writing; a missing or unreadable
new family leaves the file, draft and active settings intact. An unchanged family does not trigger
another lookup, including a startup request that already fell back to the built-in fonts.

Consoles, including those in background tabs, keep their programs, histories, identities and panels.
Font and size changes update their grids through the ordinary resize path. Removing an override
restores its factory behaviour; the old active value is not retained. Manual changes to the file
are still read on the next startup: this is not an external-file watcher.

Historical measurement batches retain their previous geometry. Explicit settings variants declare
the compact tab-strip regime and keep configuration I/O vetoed; reports from different chrome
regimes cannot be averaged. The config-free `settings-apply` variant uses four consoles to witness
colour, size, selected-family changes, unchanged-family reuse, reset and a failed preparation. Set
`MEASURE_SETTINGS_FAMILY` explicitly to an installed family for that probe; it performs no Save and
its costs are not measurements of configuration persistence.

## AI usage bar

Preferences → **AI usage bar** chooses six display items and used or remaining percentages.
The example preview changes with the draft and reads no account. Save applies the choices on the
following frame and keeps them after restart; Cancel changes neither the running chip nor the file.
The summary's **Customize the bar…** opens this section. Full AI usage remains in the application
menu even when every chip item is hidden.

```ini
usage.bar.items = claude_5h,reset,codex_5h,cost_today
usage.bar.percent = left
```

Missing display keys retain the existing conditional chip, including cost where collection is
already enabled. Use `usage.bar.items = none` to hide it. Items form a set in the fixed order above;
surrounding whitespace is ignored and repeated tokens collapse. Unknown or empty tokens reject
that assignment and report its line; other valid assignments apply. An invalid assignment leaves
a preceding valid value in force. `reset` can show Claude's five-hour reset without its percentage;
`agent_dot` decorates a selected provider percentage and creates no item on its own. Codex retains
its five-hour window or, if the plan has none, its shortest primary window. Exhaustion still says
when an allowance returns. Remaining percentages transform known values only: 82% used becomes
18% left and stays amber; unknown, expired and stale readings never become 100% left.

Display choices authorize no collection or allowance read. The two Codex source permissions are
independent, default off and disclosed separately: sign-in reads use the configured Codex sign-in
and send it only to chatgpt.com; client reads use the installed official Codex client. Only an
explicit saved permission resumes that operation after restart. Neither setting enables local
history collection or Claude allowance reporting. No credential or allowance observation is saved
in this configuration. Existing source precedence, identity checks and read-only access remain.

The existing Codex source controls also save the exact permission. Enabling waits for a successful
save. Disabling stops this window's reads and forgets its observation immediately, then saves the
revocation. If saving fails, the notice explains that the saved permission may resume after restart;
unrelated or older queued settings do not reactivate it in this window. A fresh explicit successful
enable is required. Settings drafts retain their Save/Cancel behavior.

Only configured provider items request periodic reads; opening a summary or AI usage can request
an already-authorized provider. Hiding a provider pauses that periodic demand without revoking its
permission. A narrow window that cannot draw the configured chip keeps its cadence. Collection and
the independent today/30-day accounting summary keep their existing consent. These preferences add
no platform allowance port, tokens-per-minute source or system tray integration.

## How it is written

```
# A line starting with a hash is a comment.
# Empty lines are nothing.

color.1 = #cf6a4c
background = #1d1f21
focus      = #6c9ef8
```

A line is `key = value`. The spaces around it do not matter.

**A comment takes the whole line and cannot go at the end of a value.** The hash is both the comment
character and the start of a colour, so a comment at the end would cut `color.1 = #cf6a4c` in half.
It is the same thing Kitty and Ghostty do.

## What you can set today

| Key | What it is |
|---|---|
| `color.0` … `color.15` | the sixteen colours a program can ask for. 0 to 7 the normal ones, 8 to 15 the bright ones |
| `background` | the console's background |
| `foreground` | the colour it writes with when the program does not ask for another |
| `cursor` | the cursor's **colour** — both the filled one of the console being typed into and the outline every other console draws |
| `divider` | the line that separates two consoles |
| `focus` | what marks out the console that has the keyboard |
| `panel` | the status panel's background |
| `theme` | a built-in set of all twenty-two colours; see the catalog below |
| `size` | the terminal font size, in points |
| `pane.title_size` | pane-title size in points; 6–24, default 9 |
| `tab.label_size` | tab-label size in points; 6–24, default 9 |
| `font` | the font family it paints with, by its name; omitted means the bundled Geist Mono |
| `usage.bar.items` | comma-separated chip items: `agent_dot`, `claude_5h`, `reset`, `claude_weekly`, `codex_5h`, `cost_today`; `none` hides all; omitted selects all conditionally available items |
| `usage.bar.percent` | `used` (default) or `left` for known chip and summary percentages |
| `usage.codex.sign_in` | explicitly allow Codex sign-in allowance reads across restarts: `on` or `off`; default `off` |
| `usage.codex.client` | independently allow official Codex client allowance reads across restarts: `on` or `off`; default `off` |
| `gentle.enabled` | enable Gentle: `on` or `off`; omitted means `off` |
| `font.ligatures` | programming ligatures from the selected compatible font: `on` or `off`; omitted means `off` |
| `startup.restore` | what the primary window restores on its next launch: `none`, `layout`, `directories`, or `sessions` |
| `cursor.blink` | whether the cursor blinks: `on` always, `off` never. Leave the line out and the program inside decides, over a default of «yes» |

When enabled, **New Gentle session** launches an installed `gentle-shell` in a new console using the focused console's working directory. Ivy searches absolute directories in its own desktop `PATH`, then the official `~/.gentle-shell/bin` bundle on Unix, then `~/.local/bin` on Linux. Shell startup files can give an interactive shell a different `PATH` from Ivy's; Ivy does not execute them for discovery or rewrite the client's environment. An npm installation still requires Node on the inherited desktop `PATH`; arbitrary custom npm prefixes must also be on that `PATH`. On Windows Ivy accepts an executable found in an absolute `PATH` directory; the official bundled `.cmd` launcher and npm `.cmd` shims cannot currently be launched by Ivy. Open those installations in an ordinary console instead. If the client or the active directory is unavailable, the new console shows the reason.

The ordinary console keeps Gentle's full TUI, keyboard input, slash commands and question answering. Ivy loads its bundled owner adapter with a literal `-e` argument for this launch; it does not edit Gentle profiles, credentials or provider settings. The existing information panel shows producer-declared activity, tasks, helpers, jobs, questions, changes and integration availability. Consumption remains in Ivy's existing usage display. Source update time and observation time are distinct: a quiet snapshot is not task completion.

Turning Gentle off in Settings stops observation for existing integrated consoles and removes only their own adapter contribution. The programs keep running and keep their input. Re-enabling requires a new explicit **New Gentle session** launch; failed observation does not retry automatically. Native session replacement can hand the same console to its next session only after the previous observer has acknowledged detaching. Another producer holding the panel is never displaced. A lost observer retains honest last-known/unavailable state rather than inventing completion. See [D139](02-decisions.md#d139--gentle-publishes-through-the-panel-of-the-console-that-launched-it).

The separate native-task controls below are retained historical functionality pending the retirement delivery in [epic #324](https://github.com/mashware/ivy/issues/324). They are not the ordinary-console adapter.

Use **New Gentle task** to write the initial request in Ivy. This starts a separate native task in the selected project. Questions identify their project and session, so you can answer while reviewing a different project. The installed Gentle client supplies its own authentication. See [D133](02-decisions.md#d133--start-a-native-gentle-task-explicitly-and-keep-review-replies-with-its-session).

The **Gentle conversation** window shows the submitted request, streamed replies, tool activity and the producer's task list beside your ordinary consoles. Choose a session in its selector and use **Send follow-up** when that session is ready. Questions retain their own answer controls. Closing this view leaves the client running; **Close session** ends it while keeping its last conversation readable. **Discard conversation** removes an ended conversation. History is in memory only and is not restored after Ivy restarts. Clipped text, disconnected clients and unavailable task observations are labelled explicitly. The [client matrix](gentle-client-matrix.md) separates observed runtime and desktop results from platform checks still pending.

Use **Review work** in the selected conversation to inspect its declared changes. **Refresh changes** asks the owning client; selecting a listed file reads that client's diff against HEAD at read time. Missing capability or a failed read is labelled unavailable and retains the previous review. Native sessions also appear under their repository on Board; their questions open their exact conversation.

The native review's **Document** and **Image** tabs open an explicitly typed local path, relative to that session's launch directory unless absolute. Each open keeps the observed content as a snapshot. Review comments and their preview keep that session and snapshot through project switches. **Send to session** requires the original session to be ready; acceptance removes only submitted comments or the submitted draft version. Busy, closed and uncertain destinations retain feedback. Uncertain delivery is never retried automatically; check the session before explicitly allowing another send. **Clear unsent feedback** is an explicit discard after any uncertainty is reconciled.

Choose **Stop task** to interrupt the current assignment in its session. Ivy reports what Gentle confirmed about the turn and its delegated work. Once Gentle confirms the conversation is idle, use **Send follow-up** to give it another assignment with its history intact. If work left by an earlier assignment cannot be distinguished from the current one, Ivy limits the stop to the current turn and explains which work it left alone. **Close session** ends the client. **Cancel question** dismisses only that question. The private reply channel accepts up to 64 distinct question IDs over the life of a native session. Start a new task if the session reaches that limit.

When a native session reports helpers, **Gentle helpers** opens their session-bound list. Each row shows the client's helper name, stable ID and reported state. At the client limit Ivy says that the list may omit additional helpers. A disconnected session retains its last received rows and identifies them as last known. A helper that leaves the reported window is not labelled completed on that basis.

Colours are written **`#rrggbb`**, in hexadecimal, and it makes no difference whether in upper or
lower case.

**With `version=2`, size is a typographic point value (1/72 inch).** The range is 3–72 pt,
with decimals supported; the default is 10.5 pt. At 96 logical units per inch, 11 pt becomes
14⅔ logical units before the desktop scale is applied. The same conversion applies to Settings
previews, pane titles and tab labels.

Files without a version, or with `version=1`, keep their original logical-unit interpretation.
Settings displays those values in typographic points and upgrades the file on an edited save,
preserving the existing visual sizes. There is no automatic rewrite on startup.

Changing the size **changes how many rows and columns** fit in your window, so the programs running
inside notice.

### Pane titles and tab labels

The two title sizes are independent of the font and size inside a console:

```
version = 2
pane.title_size = 18
tab.label_size = 7.5
```

Both accept finite point sizes from 6 through 24 and default to 9. Appearance → Typography
provides separate fields and samples. Blank fields inherit the defaults. Save applies the sizes
without restarting consoles and preserves them for the next launch; Cancel applies nothing.

The title strips grow with their measured text height, including the grids of consoles in
background tabs. Text is clipped before the existing control targets. Console numbering keeps
its previous size. Historical measurement runs keep their original chrome geometry.

Braille patterns in titles, including Codex's activity glyphs such as `⠸`, are drawn as dots rather
than requested from the installed font. This preserves the published title's text and animation;
it does not interpret a pattern as agent activity.

Other title symbols, including Claude's `◐`, use the bundled text fallback faces when Geist and
the proportional fallbacks do not contain them. No installed font or configuration is required.

### The blink, if you want it settled

```
cursor.blink = off
```

**The cursor blinks on its own**, in the console you are typing into and while the window has your
desktop's focus, and it **stops on its own** fifteen seconds after your last keystroke, staying
visible. Every other console keeps the still outline it always draws.

**The program inside can change that**, and most of them do: an editor that wants a still cursor asks
for one and gets it. That is the normal arrangement and you do not have to write anything for it.

This line is for settling the argument. **`off` never blinks and `on` always blinks**, whatever the
program asks for — leave the line out and the program decides. It is not a default, it is a ceiling:
a program cannot climb over it in either direction.

**One thing worth knowing before you need it**: what a program asks for **outlives it**. Leave a
full-screen editor that wanted a still cursor and the shell you come back to has a still cursor too,
until something asks otherwise — `reset` puts it back, and so does anything that restores the
terminal's defaults. That is what every other terminal does too, and `cursor.blink = on` is the line
that makes the question go away for good.

### Programming ligatures

```ini
font = JetBrains Mono
font.ligatures = on
```

Programming ligatures use a compatible selected monospaced font to join sequences such as `!=`,
`=>` and `===`. They start **off**. Set `font.ligatures = off` or remove the line to restore
independent characters. Missing or incompatible fonts keep normal drawing. Enabling this option
does not search for, install or select a font.

Preferences exposes **Programming ligatures** under Typography. Save applies and persists the
option without restarting programs; Cancel discards the draft, and reset restores off. Copy and
search retain the original characters, and terminal columns stay fixed. Selection, search and
cursor boundaries may separate a ligature into its characters.

### The font, by its name

```
font = JetBrains Mono
```

**Without this line the terminal paints with Geist Mono**, which ships inside Ivy together with
Geist for the interface, so it costs no search of your machine (D95).

Write it **as the font calls itself** — `JetBrains Mono`, not `JetBrainsMono` — with its spaces.
Upper and lower case make no difference.

**What that font does not carry, Geist Mono and the built-in ones still paint.** They stay behind it as a net, so a
kanji or an emoji your font does not have keeps showing.

**The icons of a `Nerd Font` are the exception**: there the font you installed for them keeps
winning, not the one you set here. That is where the drawings live and only whoever installed one
knows which is the right one.

If the family is not installed you are told and the terminal opens with the built-in ones. If it is
installed and its files cannot be read — a half-finished package update leaves them like that — you
are told **that** instead, so you do not go looking for a typo that is not there.

**It has to be a fixed-width font.** In a terminal every cell is the same width, taken from the `M`,
so a font whose letters measure different amounts leaves the columns out of line and the wide
letters spilling into the cell next door. You are told when that happens and the font is used
anyway: it is your file.

> **This is the only setting that costs anything on start-up.** Finding a font by its name means
> going through every font on your machine, which takes a few hundredths of a second. **If you do not
> write this line, nothing is searched** and the terminal opens exactly as fast as it does today.

**What you do not set stays as it was.** You can change a single colour and not write the rest.

### Choose a colour theme

```
theme = tokyonight
color.4 = #010203
```

The bundled catalog contains the following themes:

| Configuration name | Theme | Appearance |
|---|---|---|
| `ivy-night` | Ivy Night — the default | Dark |
| `ivy-day` | Ivy Day | Light |
| `tokyonight` | Tokyo Night (Night) | Dark |
| `gruvbox-dark` | Gruvbox Dark (medium contrast) | Dark |
| `catppuccin-mocha` | Catppuccin Mocha | Dark |
| `catppuccin-latte` | Catppuccin Latte | Light |
| `nord` | Nord | Dark |
| `github-dark-default` | GitHub Dark Default | Dark |
| `github-light-default` | GitHub Light Default | Light |
| `rose-pine` | Rose Pine | Dark |
| `rose-pine-dawn` | Rose Pine Dawn | Light |
| `rose-pine-moon` | Rose Pine Moon | Dark |

Ivy Night is the default: Settings shows it as «Ivy Night (default)», which omits the theme line. Names
ignore letter case. Each theme supplies all twenty-two colours. A colour you write yourself replaces
that one colour in the theme, whether its line comes before or after `theme`.

If you write `theme` more than once, the last valid name wins and the terminal reports the repeated
key. An unknown name is reported with its line number and the available names; other valid lines
still apply. With no `theme` line, Ivy Night is the base (D94).

The interface — title bar, tabs, panel, menus — takes its colours from whichever theme is in effect:
each surface is a role derived from the theme's twenty-two colours, so a person who picks Nord or
writes their own colours gets an interface built from that palette. Muted text is kept readable on
any background.

The catalog is part of the binary and works offline. External terminal palettes are converted during
development from a pinned source revision, with attribution and original license notices in the
repository. The terminal reads no theme files or online catalogs. External changes to the config
file are read at startup; saving through Settings applies the draft immediately.

The preview includes explicit color overrides, just as the running terminal will. **Use theme
colours** clears those staged overrides when you want the complete selected palette. Added external
palettes supply the ANSI colors, background, foreground and cursor; divider, focus and panel colors
are completed locally as recorded in D65, with focus taken from ANSI green since D94: blue is the
colour of a finished task nobody has looked at.

## The shortcuts

Change a shortcut in Settings or write `key.` followed by its name in the configuration file.

```
key.split-right = ctrl+shift+e
key.close-pane = none
```

| Name | What it does | Out of the box |
|---|---|---|
| `split-right` | splits the console in two, across | `ctrl+shift+d` |
| `split-down` | splits it down | `ctrl+shift+b` |
| `close-pane` | closes the focused console | `ctrl+shift+x` |
| `new-tab` | opens a tab | `ctrl+shift+t` |
| `close-tab` | closes the tab | `ctrl+shift+w` |
| `previous-tab` · `next-tab` | moves between tabs | `ctrl+shift+←` · `ctrl+shift+→` |
| `focus-left` · `focus-right` | focuses a neighboring console horizontally | `alt+shift+←` · `alt+shift+→` |
| `focus-up` · `focus-down` | focuses a neighboring console vertically | `alt+shift+↑` · `alt+shift+↓` |
| `maximize-pane` | maximizes the focused console or restores its layout | `ctrl+shift+m` |
| `scroll-page-up` · `scroll-page-down` | goes up and down the scrollback | `shift+pageup` · `shift+pagedown` |
| `scroll-to-top` · `scroll-to-bottom` | goes to the ends of the scrollback | `shift+home` · `shift+end` |
| `search` | searches the focused console's scrollback; pressed again, closes the search | `ctrl+shift+f` |
| `board` | opens or closes the board of every console, grouped by project | `ctrl+shift+o` |
| `board-left` · `board-right` | moves the Board selection horizontally | `←` · `→` |
| `board-up` · `board-down` | moves the Board selection vertically | `↑` · `↓` |

**A chord is written with `+`**, in any order and regardless of case: `ctrl+shift+e`, `shift+prior`,
`alt+f4`. Console shortcuts require at least one of `ctrl`, `shift` and `alt`. The four Board
directions can also use a plain key. They apply when the Board has keyboard focus in either view.
For example, setting `key.board-left = h` leaves the console's left shortcut and its typing alone.
Board reserves Tab, Enter, Escape, Space, Home and End for its existing controls.

Directional focus stays within the active tab. At an outer edge, or while the console is maximized,
the focus stays in place. Press the maximize shortcut again to restore the previous layout.

Keys are written the way the keyboard calls them: `e`, `f4`, `space`, `delete`, `home`, `end`,
`pageup`, `pagedown`, `left`, `right`, `up`, `down`. The usual abbreviations work too (`prior`,
`next`, `pgup`, `pgdn`, `esc`), and the arrows with their symbol (`←`, `↑`, `→`, `↓`).

**`Ctrl+C`, `Ctrl+V` and `Ctrl+X` cannot be bound to anything.** The desktop takes them before they
get here, so a shortcut with those chords would never fire and you would have no way of knowing why.
`Ctrl+X` is refused only without Shift: `Ctrl+Shift+X` does arrive, and it is the close shortcut.

### `none` gives you the chord back

```
key.close-pane = none
```

From then on that chord **reaches the program running inside**. It is what lets you get
`Ctrl+Shift+X` back for `vim` or for `tmux`.

### If two shortcuts tread on each other

A console action and a Board direction may share a chord. Within one context, **the last one
you write wins**, and you are told which action lost its binding. The Board open/close shortcut
is active in both contexts.

```
ivy: 'close-pane' is left without a shortcut: its chord goes to 'split-right', which comes later
```

### Copy and paste are not rebound: copy is only switched off

`Ctrl+Shift+C` and `Ctrl+Shift+V` **do not arrive as keys**: the desktop resolves them first and they
arrive already turned into a copy and a paste, **without even saying whether Shift was held**. There
is no chord to move, and that is why they are not in the table.

What you can do is **switch copy off**, which is what gives `Ctrl+Shift+C` back to `vim` or to
`tmux`:

```
key.copy = none
```

Any other value is rejected and you are told why — giving it another chord would be accepted and
would never work:

```
ivy: line 3: the chord for 'key.copy' is the desktop's and cannot be changed; the only thing you can do is turn it off with 'none'
```

**On Windows two more chords are the terminal's** (D115): `Ctrl+Insert` copies the marked text and
`Shift+Insert` pastes, as in Windows Terminal. `key.copy = none` switches off `Ctrl+Insert` as well,
and the program then receives it as `CSI 2;5~`. `Shift+Delete` is not a cut there: it reaches the
program, as on Linux and macOS. A shortcut you bind to `ctrl+insert` wins over the copy; one bound to
`shift+insert` only fires when the clipboard holds no text, because with text the desktop turns that
chord into a paste before it is a key.

## What happens if you get it wrong

**One badly written line does not take the file down.** It is ignored, you are told which one it is
and what is wrong with it on the error output, and **the rest is applied**:

```
ivy: line 7: 'purple' is not valid for 'color.3'
```

Up to twenty lines with problems are reported; if there are more, you are told how many were left
unlisted.

**A repeated key wins with the last one**, and you are told that too — so pasting one theme over
another does what you expect, and you do not spend half an hour changing a line that another one
further down is treading on.

**And if you forget the value** — `background =` — you are told exactly that, not that the equals
sign is missing: the equals sign is there, what is missing is the colour.

What does leave the terminal entirely as it comes out of the box, saying why:

- that it cannot be read, or that something with that name is not a file;
- that it is not text;
- that it is over 64 KiB;
- that it declares a version newer than the one this terminal understands.

That it **does not exist** is the only case that is not reported: that is the normal one.

## `version`

Use `version=2` for typographic font sizes:

```
version = 2
size = 11
```

An absent version or version 1 preserves legacy font-size units. The version may appear anywhere;
when repeated, the highest declared version selects the format. Any version newer than this reader
rejects the whole file. Older Ivy builds reject version 2 rather than silently shrinking its text.

If you write something that is not a number, you are warned about that line like any other and the
file goes on being applied.

## What still cannot be configured

**How fast the cursor blinks** — it is 600 milliseconds lit and 600 dark, in step with what this
desktop uses for every other window, and nobody has asked for another number. **What shape the cursor
is** either: that belongs to the program inside, which is the arrangement every terminal has.
Reloading the file without closing the terminal is left for later, and the reason is written down.

## Integrated window controls

The integrated titlebar and console headers use the active theme and explicit colour overrides.
Their surfaces derive from `background` and `panel`, their text from `foreground`, their separators
from `divider`, and active/hover marks from `focus`. Changing the named theme or saving colour
overrides updates these controls along with the consoles. No independent fixed chrome palette is
kept. Existing terminal foreground/background and ANSI colour behaviour is unchanged.

New tabs open one console. The application menu groups tab creation, splitting, the focused
console's information-panel toggle, Preferences and Keyboard shortcuts. Shortcut hints reflect
the current bindings and disappear when a chord is disabled. Interface labels keep their own
compact proportional type independently of the terminal font size.

Each console header includes its information-panel toggle, maximize/restore, close controls.
Double-click its label, or right-click its header and choose Rename. Double-click or right-click a tab label
to rename that tab. Both labels are optional inert layout metadata saved with the layout. Maximizing a
console temporarily hides its siblings; restoring reveals their original order and proportions.
Hidden programs keep running. Right-clicking a header retains its console action menu without an overflow button.


## Board

Configure a repository's versioned plan with:

```text
roadmap.backend = /path/to/project/plan.json
```

A `.json` extension (case-insensitive) selects the [Project plan document](04-panel-contract.md#project-plan-document),
the same JSON accepted by `plan_set`. Other extensions retain Markdown task lists; Ivy does not
inspect content to guess the format. Use JSON to declare milestone and deliverable IDs, completion
criteria, dependencies, marks, references, links, outside work and the plan source. A console publishing
`milestone: "H3"` and `deliverable: "MT-16700"` attaches to that identified deliverable.

Both formats reload automatically after saves, atomic replacement, deletion and reappearance.
The file must be regular UTF-8 and at most 256 KiB. Invalid JSON and oversized or unavailable files
show a roadmap diagnostic. Unsupported marks reported by the shared parser also show a diagnostic,
while the valid remainder stays on the Board. A published plan hides the file until `plan_retire`;
JSON files do not publish or persist a separate plan in Ivy's state. `roadmap.window` remains retired
(D93); JSON uses the same current Board visibility as a published plan.

The global **Board** control shows every console in every tab, including a console hidden by
maximization or a folded information panel. The default shortcut is **Ctrl+Shift+O**:

```text
key.board = ctrl+shift+o
```

Like other bindings, it can be changed or disabled with `key.board = none`, which returns the
chord to the program when the board is closed. The Shortcuts section in Settings edits the same key.
`key.overview`, the name before the board, is no longer understood and is reported as an unknown key.

A bar across the top of the board carries **Board**, the window's console and project counts, two
buttons that choose the arrangement — **By state** and **By milestone** — the **All / Claiming you**
narrowing, a field that filters consoles by console, tab or task name, and **Close**. **Claiming
you** keeps the consoles waiting for you, stuck, or finished with nobody having looked; its count is
taken over the whole window. Click the field to type in it; Enter leaves the field. In By state,
the first Escape leaves the field and the next closes Board; in By milestone Escape closes it immediately. A query holds at most 256 characters. In a narrow
window the bar stacks its controls on more rows. A key hint runs along the board's foot. Both
arrangements stay; the last one chosen is remembered in the file and opens the next board — the
first choice creates the file when there is none. Its value is `state` or `milestone`:

```text
board.arrangement = milestone
```

Any other value is reported and the board opens **By state**. A file Ivy cannot write — a symbolic
link, an unreadable file — is left as it is; the choice holds for the session and the board's foot
says it will not be remembered. `roadmap.window`, which sized a roadmap **By state** no longer shows,
is reported as an unknown key.

**By state** has one row per Git repository and five state columns: **Waiting for you**, **Stuck**,
**Working**, **Finished** and **Idle**. Repository rows sort by their strongest state, then name;
**Other consoles** stays last for consoles outside a repository. Each project's header shows its
colour, its consoles and how many sit in each claiming column; its roadmap lives in **By milestone**,
so a project known only by its roadmap file appears there and not here. Right-edge column badges count
that project's consoles.

**By milestone** shows one compact strip for the whole roadmap, then columns for active/claiming,
ready, outside and explicitly opened work. Relevant items appear by default; headers and remaining
counts expose the full milestone and its closing criterion. Cards use exact declared milestone/item
IDs, with milestone-level fallback for an unknown item and Off the plan for an absent/unknown
milestone. Off the plan consoles precede outside tasks. Plan-less projects use a responsive grid
capped at four columns; unreadable plans state their error. The full reader rules are below under
Board milestone reading.
By state cards open with their effective state, including Working/Idle marks; compact By milestone
cards show a band for claims only, with an observed wait duration when known. A project with a configured
roadmap file and no console keeps its columns there; a published plan shows while its project has a
console. Published plans override configured files as a
whole; retirement reveals the file again. Plain-string plan items retain their text and count toward
totals.

Both card arrangements use the first producer title, phase and available worktree branch. In By state, the body
retains native panel content, marks, references, styles, links and section summaries in Bellwether's
monospaced presentation, with aligned references and independent reader controls. Long
panels initially show eighteen source lines; their **Show all** exposes the remainder. Finished and Idle
cards start compact; **Show panel** opens them. Section-fold choices belong to the Board reader and
survive producer republishes independently of the sidebar. Freshness and publication-origin notices
remain visible. A console without a panel says **publishes nothing** and its card is dashed; an old
state nobody refreshes is veiled. When none has published, the screen says **No task state has been
published yet** and still includes every console. By state reports an empty narrowed result; By milestone retains the plan and its items while hiding filtered cards.

State comes only from published attention and supported explicit client declarations. An explicit
working signal suppresses a lingering panel wait; block and done retain priority, followed by an
explicit client wait, stale state, working, and finally idle. Native explicit Done can place a console
in Finished without a panel. Phase, body text and console output never determine state.

Waiting cards are ordered oldest observed first. The Board tracks an effective wait even while
closed, keeps its start across republishes and highlights it after five and fifteen observed minutes.
The card's hover disclosure labels the duration **observed wait**: time before observation or a
restart is unknown. Leaving
wait, replacing the shell or closing the console clears it. Silence alone does not move Wait or Done
to Idle; freshness/backing warnings remain visible.

The card's single outward diagonal arrow opens its console; its tooltip reads **Go to console**.
Reader controls use a pointing-hand cursor. Card backgrounds keep the normal pointer and still open
their console on click. Click a card, or move with the
arrows and press Enter, to open its console. The branch and its icon are aligned to the left of its footer.
Waiting is yellow, Stuck orange/red, Working blue and Finished green. Left/Right follow reading
order, Up/Down the grid, and Home/End the first/last card; selection reveals the required position in
both scroll axes. A card's fold, expansion or disclosed HTTP(S) link performs that reader action
without activating the console. The Board never executes producer action commands. Escape or the
Board control returns to the console. Console dimensions, programs, history, panel ownership
and hidden-console pump budgets are preserved. Settings and Board remain separate.

## File explorer

Choose the folder icon in the right tool bar to show **Files**; click it again or press Escape
while Files owns keyboard focus to hide it. Each console retains its own tree, selection and scroll
position. A usable change to that console's local working directory follows automatically, including
a shell's startup directory change. Remote/unavailable sources suspend local browsing.

Click a small folder chevron to expand/collapse it; double-clicking its name or pressing Enter
also toggles it without leaving the normal tree root. Folders show only their chevron; files show
their type's icon. Single-click a file, including a file symlink, to open it in the **File** tab of
the drawer: `.md` and `.markdown` in the Markdown reader, any other file as read-only code with line numbers and
colours from the theme. A binary, non-UTF-8 or larger-than-1 MiB file says so instead. Nothing
executes.

Type into **Search files and folders** to match names below the displayed folder, including
collapsed directories. Results show relative paths and match case-insensitively; contents are not
searched. Double-click a matching directory to expand its contents within the results; the search root stays the same. Escape clears the
query before closing Files. Queries are at most 256 characters. A bounded scan or unreadable folder
is reported rather than presenting partial results as complete.

The top-right **Refresh** icon reloads listings while preserving same-directory expansion/scroll.
When expanded folders fill the initial 8192-row budget, **Show more** reveals the next portion
without changing root or selection; a new directory resets the budget. Files has no pin, up, reset,
source-console line, changed-directory notice or local close button. Scrolling its body does not
dim the consoles.

Ctrl-click a local path printed in a console to reveal its directory in Files. A file is selected
in its parent and scrolled into view; directories open directly. A PNG or JPEG path is the
exception: it opens in the drawer's document tab instead (see below). Local `file://` links use the same
route. Relative paths use that console's reported directory or its known local directory; they
never fall back to the application's directory. Unknown/remote sources and missing paths report
unavailability. The clicked console becomes the active Files source. Web links still use their
existing Ctrl-click behavior; ordinary mouse gestures still select terminal text.

## File and Git diff viewers

Open a file from Files with one click. The **File** tab shows Markdown formatted and any other file
as read-only, coloured code; select text with the mouse or `Ctrl+A` and copy it without the line
numbers. The viewer retains its source console and updates saved content.

Above code, a header shows the path from the Files folder it was opened from down to the file. A
click on a folder in it shows that folder in Files: inside the tree Files shows, the folder is
expanded and selected and Files keeps its root; outside it, that folder becomes the root. **Open**
hands a regular file of a document type (`txt log md json yaml yml toml ini csv css rs c h cpp go
java kt swift cs ts tsx pdf png jpg jpeg gif webp`) to the system's default application, judged
where any link leads; anything else, or a name with a line break or a direction mark, is shown in
the file manager instead. The arrow beside Open offers **Open in File
Manager**, **Copy absolute path**, **Copy relative path** (off outside that Files folder) and **Wrap
lines**, which is off until you tick it. Neither Copy item copies a path that would not paste as
itself. Console path gestures reveal files in Files
as described above.

A PNG or JPEG file (`.png`, `.jpg`, `.jpeg`, any letter case) opens in the same document tab, from
Files with one click or by Ctrl-clicking its path in a console. A relative path is read from that
console's directory. The image is read once when it is opened: a program that later overwrites the
file does not change what is shown. It fits the drawer's width without being enlarged; Ctrl+wheel,
or Ctrl + two-finger scroll on a touchpad, zooms around the pointer. There are no scroll bars: the
wheel or two-finger scroll moves the image along an axis where it is larger than the drawer, or
back into the drawer where a zoom carried a smaller image past its edge, and Shift+wheel moves it
sideways. A middle-button drag, or Space + left drag, moves it in any
direction. Space must be pressed after the drawer has the keys, as after opening the image or
clicking it; a maximized drawer takes Space without a click. A plain left drag never moves the
image. A touch screen zooms it with two fingers and does not move it: on Linux, macOS and Windows
a touch reaches the terminal as touches and never as a scroll, and a one-finger drag is the plain
left drag. A wheel over a menu
open above the image, and a drag begun on it, belong to that menu. On GNOME with "disable
touchpad while typing" on, which is the default, holding Space blocks touchpad clicks, so with a
touchpad the image is moved with two fingers and zoomed with Ctrl + two fingers. While one image is
still being read, opening another says so instead of starting a second read.

A plain left drag on the image draws with the tool chosen above it — Arrow, Ellipse, Rectangle or
Marker, where a click places a numbered marker. Each marker has a note in the column beside the
image, after the same numbered disc, and the image a general note; a drawer too narrow for both puts
that column under the image. Undo (or Ctrl+Z, Cmd+Z on macOS, while no note is being written), the ×
beside a marker's note and Clear take marks back. **Send to <console> and press Enter**, at the foot
of the column, writes a copy of the image with the marks into that console's own folder
(`PANEL_DIR`) under the first free name `annotated-<n>.png`, then types the line shown under the
image into that console and presses Enter: the copy's path and the notes. In a plain shell that line
runs as a command, so read it before sending. If you typed something at that console since your
last Enter, Send types nothing and asks first, since the line would be joined to what you typed:
**Send anyway** sends as usual, **Type without Enter** writes the copy and the line but leaves Enter
to you, and **Cancel** keeps everything as it was. It knows only what this terminal itself sent
there, so Shift+Enter counts as an Enter, and a line you cleared with Ctrl+U or Esc still counts as
typed. From the click on Send until the line is typed, the
marks and notes cannot be changed, but **Cancel**, beside «Sending…» while the copy is written,
takes the Send back: the marks and notes stay and can be changed again, nothing is typed, and the
copy is removed once it is finished. Until then Send is greyed out and reads «Still finishing the
previous copy…». On a drawer too short for the column, a notice there is cut to one line and shown
whole on hover; shorter still, that line stays and the Send button is cut under it, or left out
where too little of it would show, the notice then saying on hover «Enlarge the drawer to send». The
original file is never changed, and the copies are removed when that console closes. While marks are
not sent, the image stays: opening another image or document, or closing its tab, says so. Only
empty authorities, localhost and the verified local hostname are accepted as local file links.

Each console header has a **Review changes** control beside its information-panel and maximize
controls. Its context menu offers the same action when the header is narrow. It opens the clicked
console's repository directly, including when another console has keyboard focus. No repository
path form is shown. On Linux, when the console has not published OSC 7 metadata, the current
foreground program's working directory is read from the operating system. An explicitly invalid or
remote OSC 7 directory does not fall back to an unrelated local directory. On other platforms the
console must publish a usable local OSC 7 directory. If its directory cannot be read, the review
shows that fact instead of choosing another console's repository.

**Files** opens on the left of the consoles from its title-bar button; **File** and **Git**
share a drawer below them, as two tabs. Open Files and File from the title bar (from its menu
when the bar is narrow), and Git from a console's review control. On first use, Git uses the focused console;
changing focus alone never retargets an open view. Choose a file in **Files**.
Ctrl-click a local console path to reveal its location in Files before opening the document; a PNG
or JPEG path opens in the drawer directly. Drag
the divider beside Files or above the drawer to resize them, or dismiss either with its button,
the drawer's **Close**, or Escape while it owns keyboard focus. Consoles resize alongside them and
keep their identities. Clicking a console returns typing there. A window too small for a surface
beside the consoles temporarily hides it, and its title-bar button says how to bring it back.
Selection, navigation and sizes are retained during the session and reset on application restart.

The drawer's **Maximize** control gives it the consoles' space without resizing them; **Restore**
returns it to its previous height. The global chrome and tabs remain available, and Files stays
beside the drawer, so choosing another Markdown file keeps both visible. Covered consoles keep
running with valid terminal grids and their full output budgets. The Board covers the whole
content area, Files included. Maximized reading is not saved across restarts.

Markdown displays headings, lists, tables, code and inline formatting. It refreshes every second
while open, including atomic file replacement; background refresh keeps the document in place.
Links, image descriptions and HTML remain inert. Documents must be UTF-8 regular files of at most
1 MiB; a single rendered paragraph, code line or table row must fit within 16 KiB. Failed reloads
show their error and preserve the last good document.

Git offers **Local** (tracked worktree against HEAD plus untracked regular files), **Unstaged**
(worktree against index), **Staged** (index against HEAD), and **Against base** (worktree against a
verified commit reference). The latter three cover tracked files. Choose files, unified or side-by-side
view, and previous/next hunk. Line numbers identify the old and new sides. Binary and skipped new files
have notices. Choose **Refresh** after further edits; it is disabled while review comments are pending.
The review is read-only: no staging, discarding or committing.

Use a line's **+** to add a comment. **Preview comments** shows the complete message, including
repository, comparison, source console and file/side/line references. **Insert into console** pastes
that message into the pinned originating console without adding Enter; review and submit it there.
The action refuses a closed origin or a console without multiline paste support and keeps the draft.
Clear or send comments before changing repository, comparison or origin.

Git output and included new-file contents share a 4 MiB limit. Each Git command has a five-second
timeout; errors appear in the viewer. Paths, modes, comments and width are transient and have no
configuration keys.


## Updates and release notes

The global application menu offers **Check for updates** and **What's new**, including with one tab
or a narrow window. Ivy checks public stable releases once per normal launch in the background.
A dot on the menu indicates a newer stable version. Opening the dialog and dismissing the dot do
not stop, resize or type into any console. **Dismiss notification** applies until the next launch.

The dialog shows the installed version and its bundled notes without a connection. Its version
selector also lists up to twenty recent published stable releases after a successful check.
**View download** and **Open release page** open the selected GitHub release in your browser after a
click. Ivy never downloads or installs an executable automatically.

No published releases, an up-to-date installation and a failed check are separate states. Retry a
failed check with **Check for updates**; repeated clicks cannot start concurrent checks. Remote
history is not cached between launches. No console content or credentials are included in requests.
The feature adds no configuration keys. See [Release publication](09-releases.md) for maintainers.

## Project identity in console headers

Each console header shows a colored strip and a plain CamelCase project name, followed by ` | `
and its existing console name (for example, `ProjectA | Linked worktree`). The project name has no
colored background. A repository, its nested folders and its linked Git worktrees share the same project identity.
Different local clones remain different projects, even if they use the same remote. A folder outside
Git uses that exact folder as its identity. Hover over the name for the full project path and console
name. Narrow headers clip text inside the label area and preserve the controls.

Accents come from the effective theme, including your color overrides. Focus, attention indicators,
console text and manual/program-published titles keep their existing meanings. Moving a console or
switching focus preserves its project color. Colors can repeat when suitable distinct theme colors
run out; project names still distinguish them. There is no project-color setting or persistent project
catalog.

Directory information follows the source console's local metadata: a remote or unusable OSC 7
report prevents local discovery; otherwise Linux's current foreground directory takes priority over
a local report. A fresh local report invalidates an older cached native observation without forcing
an extra process query. Other platforms require the program to publish a local OSC 7 directory. Without a
usable source, no project is shown. Repository lookup runs in the background and temporarily clears
the previous badge after navigation. It never renames a console or restarts its program.

Linux metadata is sampled on ordinary frames, at most once a second per console. This feature adds
no recurring idle repaint: a silent directory change without a new report can wait until another
normal update. Successfully resolved directories are not watched for repository creation or metadata
restructuring at the same path; changing directories causes a fresh lookup. Operational failures stay
neutral and may retry on later ordinary updates.

## Agent identity, activity and input attention

Integrations are explicitly off until enabled in **Connect agents → Activity and attention**, or by enabling the clients you use in this file (all three default to false):

```text
agent.codex.enabled = true
agent.claude.enabled = true
agent.opencode.enabled = true
```

Each value is `true` or `false`, with the normal line tolerance and duplicate-key diagnostics. The guide's **Save agent preferences** preserves unrelated file content and applies only these preferences. A change in the guide is not saved until that button is pressed. Disabling a client removes its contribution without removing a panel producer's document or attention.

A recognized, enabled client shows its mark beside the pane title. Explicit work makes the mark pulse; hidden pane headers and unfocused/minimized windows request no logo animation repaint. Manual console names still win over terminal titles. A displayed permission, question or authentication request adds `wait` to its pane and tab, including a background tab. A client's explicit replacement withdraws its own input claim; it cannot clear Flow's panel attention. Turn completion and errors are not translated to task completion or task blockers.

| Client version examined | Signal source | Setup | Live interoperability |
|---|---|---|---|
| Codex 0.167.0 | Native root OSC7501 | Enable in Ivy; review title selection below | Linux: permission approved once; Plan-mode question answered; native clear on quit |
| Claude Code 2.1.319 | Native root OSC7501 after capability reply | Enable in Ivy; leave terminal titles enabled | Linux: question answered; permission canceled; native clear on exit |
| OpenCode 1.18.31 | Official TUI plugin, visible route and local SDK lists | Explicit plugin installation and preserving `tui.json` edit | Linux: permission approved once; questions answered/canceled; independent waits in two panes; null on quit |

These installed-client paths were exercised on Linux on 2026-11-09. Codex's native declarations were captured from its official TUI in a standalone pseudoterminal. Claude and OpenCode were also exercised inside Ivy: screenshots confirmed pane/tab attention, and OpenCode's background-tab withdrawal and two-session isolation used one server and directory. Synthetic protocol/producer fixtures cover additional ordering, failure and concurrent-request cases; those are not additional live-client claims. Other versions and platforms remain unverified.

“Enabled” is a preference; an observed declaration is evidence of receipt. Neither proves the complete permission/question lifecycle or compatibility with a different version. Unknown clients retain their ordinary titles and show no invented identity. An absent native cleanup can leave the last claim visible: after thirty minutes without a new declaration it is dimmed and its animation stops. Silence, a keypress and viewing a tab never mean a question was answered. Unexpected OpenCode disconnection or incomplete refresh immediately dims its preceding wait; a fresh complete snapshot can confirm or replace it. After a TUI connection ends, a new native client declaration can replace its unconfirmed metadata; a probe or untagged clear alone cannot.

### Codex title selection

Codex's native lifecycle is independent of its title settings. To retain conversation/project names without a second activity indicator, merge this key into the existing `[tui]` table in the effective Codex `config.toml` (normally `~/.codex/config.toml`):

Use the [copyable Codex title selection](../resources/agent-integrations/codex/README.md). This belongs to Codex’s configuration, not Ivy’s.

Preserve unrelated settings and existing title items you want. If `terminal_title` already exists, remove `activity` (or its `spinner` alias) rather than blindly replacing customized items; optional `run-state`/`status` also adds lifecycle text. Restart Codex and resume the conversation. Ivy never edits that file or strips characters from a title. Claude automatically suppresses its duplicate activity prefix after successful native capability negotiation; disabling Claude terminal titles also disables its native status.

### OpenCode plugin

The guide previews a stable destination beneath Ivy's configuration directory: `agent-integrations/opencode/ivy-opencode.tsx`. **Install / repair** writes only that bundled asset. Copy its path into the existing `plugin` array in OpenCode's `tui.json`, preserving other entries, then restart OpenCode inside the intended console. Enable before starting; if the adapter received a refusal while disabled, restart OpenCode after enabling. The guide's copy button confirms completion with **Copied**. Configuration instructions and fixture commands accompany the [bundled adapter](../resources/agent-integrations/opencode/README.md).

The TUI plugin follows that TUI's displayed session, not every session on a server or in a directory. It reconciles root/direct-child prompts against the local pending-request API; these requests do not call a model or send prompt contents. On Windows it uses Ivy's bundled helper; after updating Ivy, repair the plugin and restart OpenCode. The helper's location and console identity are supplied by Ivy and must not be hard-coded. A missing/moved asset or helper, failed plugin load or lack of observed declarations remains setup-required/unverified; enabling the checkbox does not prove installation. Native adapter tests and installed-client desktop verification remain separate, as recorded in the bundled adapter's README. This support does not enable conversation recovery.

Before marking a client version live-verified, exercise working/idle, displayed permission and question open/reply/denial/cancellation, explicit clear/exit, manual-title preservation and independent routing from two consoles on a real desktop. Source fixtures and headless painting tests do not satisfy those checks.


## Existing agent connections after an update

MCP registration is a one-time operation per AI client. Ivy's Linux packages keep their bridge at
`/usr/lib/ivy-terminal/panel-mcp`; an ordinary package update does not rewrite the client settings.
A client already running can retain its loaded MCP connections and tool inventory. In Claude Code,
use `/mcp` to reconnect the existing server; `/mcp reconnect ivy` applies when its saved name is
`ivy`. If the running session does not list it, restart Claude in the same console and resume the
conversation. Do not close the terminal or repeat setup to refresh an existing registration.

**Connect agents** stays neutral when no panel has been published: lack of a publication does not
prove a configuration failure. Its initial guide explains reconnection; **Manual setup and
diagnostics** contains the first-time setup prompt. Copying a reconnect command only copies text,
without typing it into the program or editing client configuration.

## Editing a console search

While a console search is open, Left/Right move through its query, Home/Up and End/Down reach
the ends, and Ctrl/Alt+Left/Right move by words. On macOS, Command+Left/Right reach the ends.
Typing and pasting insert at the vertical caret; Backspace deletes before it and Delete after it.
Ctrl+W/Ctrl+Backspace delete the previous word, Ctrl+Delete the next, and Ctrl+U clears the query.
Enter/Shift+Enter still walk matches and Escape closes search. Configured application shortcuts
retain precedence. Shift movement moves the caret without selecting query text.

The caret follows the application's existing cursor blink setting and idle/focus rules. Search
options and the floating box's position are unchanged.

## Board milestone reading

**By milestone** shows every milestone in one compact strip and the relevant work in columns below.
Milestone bodies initially show their console cards without roadmap task previews;
click the milestone header to reveal all task items and the closing criterion. Click it again to
collapse the task details. Click a completed or later milestone in the strip to open it; click again or its close
control to remove it. **Show all** exposes the full roadmap in order. Only the columns scroll
horizontally when their minimum widths do not fit. Fourteen milestones fit the strip at 1440 points;
labels truncate on smaller windows or larger plans, with full details on hover.

The console filter hides cards only; it does not remove roadmap items or change milestone classes.
**Claiming you** limits the columns to claiming work; Show all temporarily takes precedence over
that column restriction. Tab visits the strip, columns/items and cards, arrows move within the
focused area, and Enter/Space opens a strip milestone. Enter on a card goes to its console. Escape
closes By milestone even while its filter is being edited. Opened milestones and expansion choices
survive closing/reopening Board for the session; they reset on application restart.

Console placement uses the producer's exact `milestone` and `deliverable` IDs. A known milestone
with an unknown item retains the card at milestone level; absent/unknown milestone IDs remain Off
the plan. Titles in different languages never establish identity. Compact milestone cards show the
producer title and up to three literal body lines, prioritizing explicit wait/block marks, plus
attention, freshness, branch and phase. The full panel remains in the console. A resolvable local
roadmap source opens in the read-only document viewer; unavailable sources explain why on hover.
Drag a vertical separator to adjust the two neighboring caption groups. Groups retain their
readable column minima; overflow scrolls horizontally. Each caption has Hide and Maximize/Restore
controls. Named Show controls above the columns recover hidden groups even when all are hidden.
Maximize temporarily shows one group; Restore layout returns the previous widths and visibility.
These choices are per project for the current app session. Show all temporarily bypasses them and
keeps its flat roadmap order. No new configuration keys are introduced.

## Claude subscription allowance snapshots

Open **AI usage → Sources**, then select **Enable for this unmanaged Claude profile**. Choose a launch
directory and preview the Claude Code statusline before launching it in an
Ivy tab. Allowance consent applies to the current Ivy window and starts off
in each new window. Local history has its own consent and uses its own data.

A launch previews the existing command and supported statusline options. Its
input, output and exit status stay with Claude Code. Ivy adds a private
settings overlay for this launch. Claude continues to resolve the other
statusline options. To change the original command,
use an ordinary Claude launch or preview it again before a new Ivy launch.
A custom statusline can hide some native Claude footer hints.

The five-hour and seven-day rows are independent. A snapshot may show usage,
a reset time, both or neither. A reset that has passed expires that window.
The account remains unverified. Disabling reporting clears Ivy's readings
and leaves the original command available to the running Claude launch.

| Client and platform | Evidence |
|---|---|
| Claude Code 2.1.332 · Linux native executable · POSIX `/bin/sh` | Verified installed-client startup, settings precedence, the file overlay, original output and cancellation. The signed-in client emitted both windows after one response. Fixtures cover measured zero, expiry, disconnect and isolated producers. |
| Later Claude Code versions · Linux | Accepted without a version pin: any executable reporting `<n.n.n> (Claude Code)` can be set up. Only 2.1.332 was verified by hand. |
| macOS and Windows | Setup unavailable in this delivery. |

The Linux receiver requires kernel peer process handles. Use this setup for
an unmanaged Claude profile. The **Setting sources** section in Claude
Code's `/status` shows any server-managed policy. A locally managed Claude
installation or an unresolved project statusline leaves setup unavailable.
Managed Claude policy keeps its native precedence. [Claude Code statusline](https://code.claude.com/docs/en/statusline)


## AI usage dashboard

Open **AI usage** from the application menu, or from the title-bar usage summary. The window offers **Overview**, **Models**, **Daily**, **Hourly**, **Allowances** and **Sources**. Close or Escape returns keyboard input to the console.

For historical views, select **All providers**, **Claude Code** or **Codex**, and 7, 30, 90 or 365 local calendar days. An optional exact model name applies to the shared historical scope. The header names the selected provider, dates and model, with each provider's collection time separately. Hourly always uses the last seven local dates; returning to a daily view restores its previous date range. Repeated local hours retain their UTC offset.

Overview shows the API-rate cost estimate, authoritative known token total, active dated days and busiest day by tokens. Its daily chart stacks observed model contributions and switches between tokens and estimated cost. Models lists token components and orders complete observed model estimates first; partial, unknown and combined remainder groups remain explicitly unranked. Daily lists newest dates first and names a token-leading model only when the available detail proves one.

An estimate is not a subscription charge. Missing rates, missing counters and arithmetic failures remain explicit; a partial known estimate is a lower bound. Missing values are unavailable rather than measured zero. Limited model detail, incomplete coverage and today's ongoing date remain labelled. The dashboard does not infer when missing historical files would have contributed.

Allowances shows the current source selected for each provider, with its own observation time, remaining share, reset and pace. Historical filters do not turn it into allowance history. An expired, stale, failed or unsupported reading keeps its status. Manage collection folders, independent sign-in and official-client grants, refreshes and reporting setup in **Sources**. Opening or filtering a view grants no permission. **Stop collection for all providers** retains imported history; **Clear all collected usage...** requires confirmation and clears all providers regardless of the displayed filters.

At narrow widths the headline cards reflow and tables scroll horizontally; the page body scrolls below the fixed header and navigation. Dashboard filters do not change the title bar's fixed today/30-day summary. No new configuration keys are added.
