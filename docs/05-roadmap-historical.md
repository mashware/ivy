# Historical roadmap

Archived when the [active roadmap](05-roadmap.md) replaced the previous planning cycle. The Gentle section also preserves bounded observations from the subsequently retired standalone direction.

In order. **Every phase is worth having on its own even if the next one is abandoned** — that is the
rule that decides what goes into each of them.

Phases 1 and 2 are broken down into milestones because they are the ones that are going to be built.
From 3 onwards they are headlines on purpose: spelling out what has not been touched yet is making
things up.

---

# Part I — What you have at the end of each phase

Nothing technical here. This is the part to reread whenever it is not clear whether something
belongs in one phase or the next: **if it is not described here, it does not go in**.

## Phase 1 — «This exists»

**What you see:** a window with two consoles side by side. To the right of each one, a narrow strip
showing where that task stands: the phase, the current step, whatever is blocked.

**What you can do:** an agent on the left working on one task, another on the right on a different
one, and know at a glance which is making progress and which is waiting for you without reading what
they write.

**What is missing:** everything else. No tabs, no copy and paste, no scrollback, nothing that can be
moved around. Two fixed consoles.

**Why it is worth having anyway:** it is the only phase that can say no. If with this in front of
you the feeling is «it gives me nothing that two windows would not have given me», the project stops
here having spent little. If it is «I do not want to go back», the rest is work, not a bet.

## Phase 2 — «This is my terminal»

**What you see:** the whole app, the one in the mockup. Tabs along the top, and inside each of them
however many panes you want, arranged however you want.

**What you can do:** one tab per project or per context, and inside it as many tasks in parallel as
will fit. **Drag a pane and drop it somewhere else** when the work changes shape — which no current
terminal offers and which is what started this project. Copy, paste, search, go up through the
scrollback. Fold the panel away, or give it whatever width you want. Close it and find it as you
left it. **And when something claims you in a tab you are not looking at, that tab's card says so**
— if it is waiting for you, if it is stuck on something else, or if it finished and nobody looked.

**And what a terminal takes for granted, because terminals are what this competes against**
(**D19**): that your fonts show up —the icons of an `ls` and Japanese, not empty boxes—, that you
can change its font, its size, its colors and its shortcuts, and that the mouse reaches the program
inside so you can click inside `vim`.

**And that it can be read outside of here**: the terminal speaks **English** — its configuration
keys, its messages and its code.

**And the everyday controls are visible:** each console's drag strip offers splitting beside it,
splitting below it, showing or hiding its information panel, and closing the console. A global
settings screen lets you change appearance, cursor behaviour and shortcuts without editing a file.

**What is missing:** the panel is still read-only. It tells you things, you cannot do anything from
it.

**Why this is the real milestone:** this is where WezTerm gets uninstalled. And it is the first
version that can be shown to somebody on Mac or Windows.

## Phase 3 — «The panel answers back»

**What you see:** the same thing, but the panel has buttons. «Continue», «run the tests», «open the
MR» — whatever the task itself declares makes sense at that moment.

**What you can do:** answer the agent without typing. And in the other direction, the agent can ask
the app for things: open itself a pane to run the tests separately, without touching the one it has
in front of it. And when a harness can declare that `/clear` ended the current session through its
existing MCP connection, that pane loses the old panel and the auxiliary consoles the session still
controlled; a console you took over stays. A compacted session is still the same session and keeps
everything.

**What changes underneath:** up to here the app was a screen to look at; from here on it is a place
to work in. And the work stops being only the agents': **any tool —a deployment, a CI, a company
script— can publish its state and its buttons there.**

## Phase 4 — «What needs something from me?»

**What you see:** a new screen above the tabs. Not consoles: a list. At the top whatever is waiting
on a decision from you; below it whatever is blocked; at the end whatever is moving along by itself.

**What you can do:** start the day there. With eight tasks spread across four tabs the problem stops
being doing them and becomes knowing which one to go to.

> **Corrected in August 2026.** This used to say «no tool in the landscape has this: they all show
> the tasks, none of them order them by what claims you», and it **stopped being true**: Herdr's
> sidebar accumulates state from agent to panel, to tab and to workspace, and orders by who needs
> attention ([07-landscape.md](07-landscape.md) → E8). What still nobody has is not the **order**,
> it is the **body**: why it is stuck, which step it is on and how much is left. This phase's list
> is ordered with `attention` (D18) and read from whatever the producer publishes.

**Why it is parked:** it only works if the state that arrives is trustworthy, and that is known
after using Phase 3 for a while. Before that it is laying out a pretty list with data you do not
trust.

> **Superseded in November 2026.** The screen this phase delivered (the Overview, D68) is replaced
> by Phase 6's board. The question it answers survives there, on the board's bar and on each card.

## Phase 5 — «Somebody watches for you»

**What you see:** Phase 4's list, but ordered and annotated by itself.

**What you can do:** delegate the watching. An agent that does not program — it only observes the
others and reports: «this one has been stopped for twenty minutes», «this one has finished and
nobody has reviewed it», «this one is running low on context».

**Why it is far off and it does not matter:** it needs no new piece, it is Phase 3 used a different
way. If it is never done, nothing extra will have been built to get there. That is on purpose.

## Phase 6 — «Everything in flight, on one board»

**What you see:** the Overview screen is gone and a board takes its place. One board for the whole
window, split into one section per project. In By milestone, each section opens with every milestone in one compact line, followed by readable
columns for active and ready work, outside work and milestones you open explicitly. Console cards
sit below their declared task; By state retains the console-state columns. Each console shows: what it is doing, which step it is on, and whether it is waiting for you,
stuck or finished. The bar on top still says how many consoles are claiming you. A project you have
a roadmap for shows up even when no console is open in it, with only its roadmap.

**What you can do:** decide what the board shows. You tell Ivy where each project keeps its roadmap
— once, in your settings — and the board reads it from there and repaints it whenever the file
changes. What an agent adds to its card is what you ask for in your own skill or instructions: a
table, a list of steps, a progress bar, a note. Things that change outside any agent — open pull
requests, a CI run, a deployment — come from a small script running in a console, which keeps them
current without spending a single token. Click any card to jump to its console.

**Why it replaces Phase 4's screen instead of improving it:** the Overview stacked each console's
panel and cut it to three lines. It knew nothing the panels did not already say, and it did not let
you see what you actually wanted to keep an eye on. The question «what needs something from me?»
stays answered — on the bar and on each card — but the screen around it now shows what *you*
choose.

**What it does not do:** it does not run anything somebody else published, it does not show web
pages, and it does not queue tasks that have no console yet (that is still the idea in «Tasks and
board», with no phase). Charts are not in it either: they can come later as one more kind of block
without changing anything else.

## Document views — «Read beside the consoles»

**What you see:** Files on the left of the consoles and a drawer below them with Markdown and Git
as tabs, both transient, plus the global Board over the whole content area, opened from the title
bar. Their space is reserved from the consoles'.

**What you can do:** browse files, read a Markdown file with formatting while an agent works beside
it and see its saved changes without reopening, look at a PNG or JPEG screenshot a console printed
(fitted to the drawer, zoomed with Ctrl+wheel), mark it and send a copy with the marks back to that
console, inspect Git changes, or open the global Board.
Markdown and Git sources are chosen explicitly and both views are read-only. Switching tools retains
their state. Resize, maximize or close the drawer, and resize or close Files, without restarting any console;
a surface that would leave a console under its floor is suppressed until the window grows, and its
title-bar button says so. Both return closed with their default sizes after restart.

This is a standalone addition requested after the terminal's core workflow; it does not change
what completing any of the five phases means. Installable plugins are outside this addition.

## Updates and release notes — «Know what changed»

**What you see:** a discreet dot on the global application menu when a newer stable Ivy version is
published. Nothing takes focus from a running console.

**What you can do:** check for updates explicitly, read the installed version's bundled notes even
offline, browse recent published release notes and open a release's download page. Dismissing the
notification keeps the notes accessible. Ivy does not install or restart itself.

This is a standalone addition, independent of phase completion. The release publication contract
and deliberate limits are recorded in D75 and [09-releases.md](09-releases.md).

## AI usage — «Compare local AI usage»

**What you see:** a global AI usage screen with Claude Code token categories,
model totals, a daily trend and an estimated cost based on bundled API list rates.

**What you can do:** choose local folders and enable collection, change the
displayed date range, stop collecting and clear the derived history. The screen
shows coverage and the last successful collection. Previously imported history
remains available when original logs disappear.

Claude subscription allowances have a separate opt-in. An explicit Claude
launch shows the statusline setup before it starts. The screen can show
independent five-hour and seven-day snapshots from that launch, with reset
times and account verification status.

This standalone addition leaves console and document drawer input and layout
independent. The first delivery covers local Claude history, with the storage
and consent decisions recorded in D127. Codex allowances add a separate, manually refreshed account
observation from an admitted official client, with explicit freshness and account context (D129).

## Where the cut is

| | |
|---|---|
| **Phase 1** | To find out whether it is worth it |
| **Phase 2** | For daily use — and the first thing that can be shown |
| **Phase 3** | It stops being a screen and becomes a place to work |
| **Phase 4** | What nobody else has |
| **Phase 5** | A gift, if it arrives |
| **Phase 6** | The overview shows what you chose to watch |

---

# Part II — How it gets built

## Phase order and state

This table tracks the phases described below. Only its named sections are delivery milestones;
`Loose ends` and `Ideas with no phase` stay outside the delivery sequence. States are `pending`,
`in progress` and `done`. Phase 2 remains open until F2.7, F2.14 and F2.15 are delivered. Phase 3 was deliberately
built before Phase 2 closed (#226); its completion does not close F2.7.

| Phase | State | Depends on |
|---|---|---|
| Phase 0 — Done | done | |
| Phase 1 — Minimal prototype | done | Phase 0 — Done |
| Phase 2 — A real host | pending | Phase 1 — Minimal prototype |
| Phase 3 — Bidirectional | done | Phase 1 — Minimal prototype |
| Phase 4 — Summary view | done | Phase 3 — Bidirectional |
| Phase 5 — Supervisor | pending | Phase 4 — Summary view |
| Phase 6 — Board | pending | Phase 4 — Summary view |

Phase 5 remains a headline, with no actionable items until its work is defined; Phase 6 carries
its milestones. Phase 5's closing criteria require an explicit completion mark; an empty item list
does not close it.

---

## Phase 0 — Done

- [x] Status panel working on top of WezTerm (`prototypes/flow-panel`)
- [x] `panel.json` contract defined and with a real producer (`flow`)
- [x] Two views: global (every task) and focus (one task, pinned)
- [x] Visual mockup of the app to judge proportions (`prototypes/mockup-terminal.html`)
- [x] Stack and architecture decisions ([02-decisions.md](02-decisions.md))

---

## Starting point

Checked on the development machine (2026-08-07):

| | |
|---|---|
| `rustc` / `cargo` | **1.97.1** — upgraded when F1.3 started (see below) |
| `git` | 2.53.0 |
| `inotify-tools` | not installed — and no longer needed (see F1.6) |

> **Corrected on 2026-08-07, when F1.3 started.** This table used to say «1.94.0 — ready, there is
> nothing to install», and it was incompatible with the `eframe` version pinned below: `eframe
> 0.36.1` demands `rustc 1.95`. It was checked with `cargo check` over a throwaway crate, and there
> was no way to write a single line of the `app` crate without resolving it. The toolchain was
> raised to 1.97.1 —what `rustup` was offering— instead of dropping `eframe` to 0.35: the framework
> version is the project's choice and the toolchain is the cheap thing to move. After the upgrade,
> `clippy` and the 8 tests of the workspace are still clean.

Crate versions resolved today against crates.io:

```toml
alacritty_terminal = "0.26"   # VT parser + terminal state
portable-pty       = "0.9"    # Unix PTY + Windows ConPTY
eframe             = "0.36"   # egui + native window
notify             = "8.2"    # file changes, cross-platform
serde / serde_json = "1"      # the contract
```

> **Amended on 2026-09-08: one of them is no longer resolved against crates.io.** `egui-winit`, which
> `eframe` pulls in, is served from a **copy in the tree** (`vendor/egui-winit`) with one `return`
> made conditional; everything else is the published 0.36.1 byte for byte. It is the first patched
> dependency in this repository, and it exists because the published version drops the `Ctrl+V`
> keypress whenever the clipboard holds no text — with an image on it, or empty — so the key reaches
> the program inside a console as nothing at all. Reported upstream as
> [emilk/egui#4065](https://github.com/emilk/egui/issues/4065), open since 2024, with the pull
> request that would settle it unmerged. **D33** carries the reason, what was discarded, and what has
> to happen for the directory to disappear. The sentence above — *the framework version is the
> project's choice* — still holds: what changed is that the choice now includes a version of our own
> when no published one will do.

### The prototype's UI is done with egui, not with GPUI

D3 left GPUI for the product and egui as an *option* for prototyping. For Phase 1 **egui** is
chosen, and it is worth writing down why, because it is a decision with an expiry date:

- What Phase 1 has to answer is **whether the whole thing holds up in your hands** — a real terminal
  with a panel beside it. That does not depend on the framework.
- egui is published on crates.io with versions and documentation. GPUI lives inside Zed's
  repository, with an unstable API and no documentation beyond its own code.
- Everything expensive in Phase 1 —the PTY, the grid, the contract— lives **outside** the painting
  layer (see the structure below). Changing framework afterwards means rewriting the `app` crate,
  not the project.

**When to jump to GPUI:** when egui stops giving the necessary performance or control, and not
before. The two concrete symptoms to watch for are in F1.3's risks.

> **Measured in F1.3, Aug 2026: neither of the two shows up.** The full repaint scales linearly —two
> consoles cost 1.96× one and the frame spends 36 % of its slot— and typing costs 36 µs. The jump is
> not due. What is left to check is the load these numbers do **not** cover: four panes and the
> panels painting at the same time, which is to say F1.4 and F1.6. The numbers, with what they prove
> and what they do not, are in the «Measured — 9 August 2026» annex of [D3](02-decisions.md).

### Structure

```
ivy/
├── Cargo.toml              workspace
├── crates/
│   ├── panel-contract/     panel.json types, reading, validation   ← depends on nothing visual
│   ├── term-core/          one pane = PTY + grid                   ← depends on nothing visual
│   ├── panel-control/      the control channel and its MCP binary  ← depends on nothing visual
│   ├── host-load/          the load the measurement batches run    ← not shipped, only measured
│   └── app/                window, panes, painting                 ← the only piece tied to egui
├── vendor/egui-winit/      the patched copy every build uses (D33)
├── scripts/                measure-frame.sh, which runs the measurement batches
├── docs/
└── prototypes/
```

The first two boxes are the ones to protect. If `app` gets thrown away and rewritten in GPUI,
`panel-contract` and `term-core` keep working exactly as they are.

---

## Phase 1 — Minimal prototype

**Goal:** find out whether the whole thing holds up in your hands. No tabs, no buttons.

**Success criterion:** using it for **half an hour of real work** without missing WezTerm for
anything other than tabs.

Size: **S** = one sitting · **M** = several · **L** = this is going to hurt.

| Milestone | State | Ticket | What gets built | How it is checked | Size |
|---|---|---|---|---|---|
| **F1.0** | done | [#1](https://github.com/mashware/ivy-history-private/issues/1) | `git init` and the workspace with the three empty boxes | a clean `cargo build` | S |
| **F1.1** | done | [#3](https://github.com/mashware/ivy-history-private/issues/3) | `term-core`: `portable-pty` launches the shell, reader thread, writing to the PTY | A test binary launches `zsh -l`, writes `ls\n`, prints the raw output | S |
| **F1.2** | done | [#5](https://github.com/mashware/ivy-history-private/issues/5) | `term-core`: the bytes go into `alacritty_terminal::Term`; dumping the grid to text | `vim` and `htop` produce a coherent grid; on resizing, it reflows | M |
| **F1.3** | done | [#8](https://github.com/mashware/ivy-history-private/issues/8) | `app`: painting the grid in egui — monospaced font, ANSI colors, cursor. Keyboard → PTY | `ls`, `vim` and **`claude`** can be used inside the window | L |
| **F1.4** | done | [#28](https://github.com/mashware/ivy-history-private/issues/28) | Two panes side by side, focus by click, draggable divider | Two live shells at once without treading on each other | M |
| **F1.5** | done | [#37](https://github.com/mashware/ivy-history-private/issues/37) | `PANEL_ID` / `PANEL_DIR` injected when each shell is launched; the directory is created and cleaned up on closing | `echo $PANEL_ID` gives different values in each pane | S |
| **F1.6** | done | [#39](https://github.com/mashware/ivy-history-private/issues/39) | `panel-contract` + `notify`: a panel to the right of each pane, repainted when the file changes, and a warning when what is shown is stale or could not be read | `flow` writes in one pane and only that one repaints | M |

### What Phase 1 leaves out on purpose

Long scrollback, mouse selection, copying, search, font ligatures, Kitty's graphics protocol, tabs,
buttons, MCP. All of that is Phase 2 or later. Putting it in here turns a one-week prototype into a
three-month one and does not answer the question any better.

### Concrete risks

| Risk | Where it shows up | What to do |
|---|---|---|
| **Glyph width** — CJK, emoji and combining characters knock the grid out of place | F1.3 | **There is nothing to port** (corrected, Aug 2026): the parser already resolves the width and marks the companion cell, and `term-core`'s reader exposes it as `CellWidth`. What is left for whoever paints is to **respect** the two columns, not to compute them |
| **Full repaint** — egui is immediate mode: it repaints everything every frame | F1.3 | **ANSWERED (Aug 2026): the symptom does not show up.** Two consoles cost 1.96× one —linear scaling— and the frame spends 36 % of its slot with the most naive painter possible. It only repaints when the PTY produces changes, as was foreseen. **Measured again in F1.4 with two real panes (Aug 2026), and the suspect changes:** with both consoles dumping at once the frame costs 5.92 ms and fits in the 120 Hz slot, but **only 0.74 ms of that is attributable to the framework** — 3.35 are spent by the parser swallowing its budget and the rest by an unoptimized painter of our own. The keyboard keeps responding while it lasts: 3.42 ms from the key to the byte, against the 36 µs with no dump. **It does not compare with the bench's 36 %**: that one measured full screens and continuous repainting, and this one a dump over nearly twice as many cells. **The worst case with two panes is still unmeasured**, and the p95 of the double dump already falls outside 120 Hz. Numbers and limits in the «Measured — 11 August 2026» annex of [D3](02-decisions.md) |
| **Key latency** — a terminal that feels slow to type in is useless | F1.3 | **ANSWERED (Aug 2026): 36 µs** from the key in the frame to the byte in the program. **There is no «key→pixel» number**: egui's events carry no stamp of their own and the clock of its input is «relative to whatever», so that span is not measurable from inside the process — publishing it under that name would have been making it up. What is measured, and broken down, is in [D3](02-decisions.md) |
| **Dead keys and IME** | F1.3 | Accept that it comes out mediocre in the prototype; it is Phase 2 |
| **Performance of the massive dump** (`cat` of a big file) | F1.2 | Cap how many bytes get processed per frame |
| **Windows** — ConPTY behaves differently | outside Phase 1 | Not touched until Phase 2. `portable-pty` abstracts it, but abstracting is not testing |

---

## Phase 2 — A real host

What turns the prototype into something used daily.

| Milestone | State | Ticket | What |
|---|---|---|---|
| **F2.1** | done | [#54](https://github.com/mashware/ivy-history-private/issues/54) | Tabs — **closed on 16 August 2026**. Eight deliveries; the frame measured with one and two tabs in [D13](02-decisions.md)'s annex |
| **F2.2** | done | [#68](https://github.com/mashware/ivy-history-private/issues/68) | Arbitrary panes — **closed on 17 August 2026**. Seven deliveries; the n-ary tree with weights and the three chords in [D14](02-decisions.md), and the frame measured with two and with four panes in its annex |
| **F2.3** | done | [#76](https://github.com/mashware/ivy-history-private/issues/76) | **Dragging panes with the mouse** to rearrange them — **closed on 18 August 2026**. Three deliveries; the gesture, its atomicity and the identity of the drag in [D15](02-decisions.md), and the frame measured while dragging non-stop in its annex |
| **F2.4** | done | [#80](https://github.com/mashware/ivy-history-private/issues/80) | Folding the panel away per pane and **narrowing its width by dragging** — **closed on 19 August 2026**. Three deliveries; the per-pane width, the gesture's minimum and folding as a separate state in [D10](02-decisions.md), and what the gesture costs measured in its annex |
| **F2.5** | done | [#84](https://github.com/mashware/ivy-history-private/issues/84) | Saving and restoring the layout on opening — **closed on 24 August 2026**. Eight deliveries; the file of its own, its version and what is not understood in [D16](02-decisions.md), and in its annex what it costs to open with the consoles you left: **5.42 ms once only and before the first frame**, with batch `L` measuring it and `H` as the control |
| **F2.6** | done | [#102](https://github.com/mashware/ivy-history-private/issues/102) | Scrollback, selection and **copying**, and forwarding the mouse to the program inside — **closed on 25 August 2026**. Four deliveries; the scrollback's ceiling chosen with the measurements in front of us in [D21](02-decisions.md), how the left button is shared out in [D20](02-decisions.md), what «the text» that gets copied is in [D22](02-decisions.md), and who keeps each gesture —with the report's encoding, which the library does not bring— in [D23](02-decisions.md). Pasting had been brought forward out of phase ([#46](https://github.com/mashware/ivy-history-private/issues/46)), see D11. In the annexes: the scrollback costs **+39 % more interpreting and +1.2 % of the full round trip**, having text marked **50–60 µs per frame and console** —declared **without isolating it**— and encoding a gesture for the program and writing it to it **5.1–5.3 µs**, that one isolated in a series of its own |
| **F2.7** | pending |  | First compilation and real test on **macOS and Windows**. The keyboard is checked by hand against the list in [D53](02-decisions.md), because no test here can reach the stretch from the desktop's key to the framework's event; that decision already names the rows expected to differ on each platform. The control channel is exercised on each platform with its public endpoint removed before the channel: dropping it must return within its bound and leave no listener worker alive. **One thing that will read green on the new platforms without having run**, carried here when the debt file that held it was deleted (#150): every test that returns early on `hold_a_paste_on` or on `the_longest_line_a_reader_keeps()` being `None` — `grep -n "hold_a_paste_on\|the_longest_line_a_reader_keeps" crates/app/src` finds them, in more than one form — returns before asserting anything off Linux, where that boundary is `None` — decide between a per-platform boundary, a reported skip, or a panic where none is declared. On Windows a console's end of file now comes from closing its pseudoconsole when its program ends or the console is closed ([D111](02-decisions.md), #163); its tests run in the prerelease Windows job, and watching a window close itself on a Windows desktop is still this milestone's |
| **F2.8** | done | [#97](https://github.com/mashware/ivy-history-private/issues/97) | **The panel says when it claims you, and the tab accumulates it** — **closed on 24 August 2026**. Three deliveries; the `attention` field and who declares it in [D18](02-decisions.md), the three measured symbols and the color table of its own in [D9](02-decisions.md)'s annex, and in D18's annex what the bar costs now that its card accumulates: **between 2.35 and 2.69 µs per frame**, measured with two tabs and the four producers claiming. The system notification was left out on purpose, until the field has producers |
| **F2.9** | done | [#110](https://github.com/mashware/ivy-history-private/issues/110) | **The system fonts** — **closed on 25 August 2026**. Four deliveries; CJK, the icons of an `ls` and **color emoji** stop coming out as boxes. That they be looked up **when they are needed** and not at startup was decided by a measurement ([D24](02-decisions.md): 23.5–31.0 ms at startup against 4.0–5.7 lazily), and color emoji goes its own way because **epaint cannot rasterize color** ([D25](02-decisions.md)). Two findings that reordered work: `Fonts::has_glyph` **lies** —it returns `false` for `'a'`—, and an icon font placed in front took **three letters out of every five** away from the terminal. In the annexes: drawing with emoji on screen costs **356 µs against the control's 269**, after the atlas and the pass of its own brought it down from 743. `COLR` —what Windows uses— and skin tones are left out, with their reason |
| **F2.10** | done | [#118](https://github.com/mashware/ivy-history-private/issues/118) | **Configuration** — font, size, colors and shortcuts — **closed on 6 September 2026**. It is the first thing anybody does on installing a terminal, and until **D19** it did not appear in this roadmap. Four deliveries: the file with its twenty-two colors, the font size with a veto of its own under the measurement gate, the twelve shortcuts —and `none`, which gives a chord back to the program inside— and the font **by its name**. The file is written by hand and **tolerates being broken**: a line that is not understood is said with its number and the rest is applied. Asking for a family is the one setting that costs anything on opening, so the machine is enumerated **only** when the file names one, which is what keeps **D24** standing; the report declares which of the two happened and the bench invalidates a run that paid it. Its own ceiling bit back: **D28**'s ratchet refused the last delivery's ten lines in `lib.rs`, and reading the settings file left it for `settings.rs` |
| **F2.12** | done | [#122](https://github.com/mashware/ivy-history-private/issues/122) | **The whole repository in English** — **closed on 5 September 2026**. — the project's own code, the comments, the tests and the documents have been **in Spanish since the first commit**, and that decision **is not written down anywhere**, which is what let it grow. It moves everything to English, configuration keys and messages included, **with no backwards compatibility**: nobody has this terminal installed, so there is no file out there whose anything has to be respected, and it is the only window in which it comes free. Commits, branches and PRs move to English **from now on**, without waiting for the milestone. **It is run first of what is left of the phase** — see below. [#122](https://github.com/mashware/ivy-history-private/issues/122), **D27** |
| **F2.11** | done | [#234](https://github.com/mashware/ivy-history-private/issues/234) | **A header per pane** — Tilix style: the handle to drag it by, its close button, and at a glance which one has the focus — **closed on 18 September 2026**. Five deliveries; it comes out of **D20**, where it was discarded **as part of F2.6** for the price it puts on every published batch, and the milestone paid that price rather than argue it away: the strip in [D45](02-decisions.md), gated off every measured run and switched on for a batch of its own, and the close button — with no confirmation, absent on a pane with no sibling — in [D46](02-decisions.md). **The third of the original three things had already landed, outside the milestone** ([#209](https://github.com/mashware/ivy-history-private/issues/209), **D36**): only the console being typed into fills its cursor, and a window that lost the desktop's focus outlines every one of them. In the annexes: two runs of batch `T` against its control `C` on merged `main` put the strip at **between 524 ns and 1.03 µs per frame** — under a thousandth of 1 % of the 60 Hz slot — with `T`'s grid one column narrower than `C`'s, declared rather than subtracted |
| **F2.13** | done | [#177](https://github.com/mashware/ivy-history-private/issues/177) | **Search in the scrollback** — **closed on 11 October 2026**. One delivery ([#177](https://github.com/mashware/ivy-history-private/issues/177)); everything it decided is in [D61](02-decisions.md): `Ctrl+Shift+F` searches **the focused console** for literal text, `Enter` and `Shift+Enter` step through the history, **the match is the selection** — so copying it goes through **D22**'s rules with nothing of its own — and every match on screen is marked while the query is typed. The line it paints sits **over** the console, never cut out of it, so opening a search resizes nothing. A press that finds nothing walks the whole history once (11.8–13.6 ms at its median, accepted and written down); marking is per frame and bounded. Measured with a batch of its own, **`E`**, against `C`: the marking is **60–65 µs a painting** and the left console's paint span shows no difference from the control measurable from two runs. Closing the measurement also closed a declared hole: the keyboard's pass is now timed on every frame somebody types in |
| **F2.14** | done | [#320](https://github.com/mashware/ivy-history-private/issues/320) | **Visible pane controls** — extend the existing drag strip with split-right, split-down and information-panel visibility controls on the left, and the existing close control on the right. Keep a usable drag handle between them. Scope and acceptance criteria below |
| **F2.15** | done | [#322](https://github.com/mashware/ivy-history-private/issues/322) | **Graphical settings** — a global settings screen for the options already supported by the configuration file, grouped into appearance, cursor and shortcuts. Scope and acceptance criteria below |

### F2.14 — Visible pane controls

**Requested on 7 November 2026.** Make the existing pane operations discoverable with the mouse,
using the strip that already moves a console rather than adding another row.

- Recommended order on the left: **split right**, **split down**, **show/hide information panel**.
  Use layout icons and tooltips that say where the new console appears; “vertical” and “horizontal”
  alone are ambiguous. Keep **close on the far right**, separated from the frequent operations.
- The space between the groups remains the drag handle. Pressing a control never starts a drag or
  sends input to the program. Each control acts on **its own console**, including an unfocused one.
- Splitting uses the existing minimum-size rules and is visibly unavailable when it cannot fit.
  Toggling the panel restores its previous width and preserves its document and producer connection;
  panel visibility remains part of the saved layout.
- Keep **D46**'s existing close behaviour: the last console in a tab has no close button. At narrow
  widths, define a compact presentation that keeps the controls reachable and leaves a usable drag
  handle; controls must never overlap or turn a drag into a close.
- Verify both split directions, toggling twice, dragging, closing and an unfocused target, including
  narrow panes and layout restoration. Extend the header's own measurement batch and declare the
  added work without changing the published control batches' regime (**D45**).

### F2.15 — Graphical settings

**Initial implementation: [#322](https://github.com/mashware/ivy-history-private/issues/322).** The first staged dialog applied saved changes after restarting, with functional desktop checks verified on Linux. **Visual/live-application follow-up: [#324](https://github.com/mashware/ivy-history-private/issues/324).** A compact dialog opens from a gear at the right of the shared tab strip, including one tab; the system titlebar remains native. Save applies the supported settings without restarting running programs. See [D63/D64](02-decisions.md) and [configuration](08-configuration.md).

**Requested on 7 November 2026, in the same phase as F2.14.** Give the person a settings screen for
what is already configurable, accessible from a **global window control even with a single tab**.
It belongs to the terminal as a whole, so it does not take a fifth slot in every pane's strip.

- **Appearance:** installed font family, font size, built-in theme and individual colour overrides.
  **Cursor:** follow the program, always blink or never blink. **Shortcuts:** the existing bindings,
  their conflicts, handing a chord back to the program, and the separate copy switch.
- Recommend explicit **Save** and **Cancel**, with a way to restore defaults. Invalid values are
  explained beside the field before saving. Opening or cancelling settings changes nothing; show
  which saved changes apply immediately and which require restarting the terminal. Settle that
  boundary during design rather than implying that file reload already exists.
- Use the existing **plain-text `config` file**, documented in [08-configuration.md](08-configuration.md),
  as the shared configuration for the screen and hand editing (**D26**). `layout.json` still stores
  only the arrangement; `panel.json` still belongs to the state producer. No second settings store.
- Design saving before implementation: preserve comments and unrelated entries, detect edits made
  outside the screen, and report a failed save without claiming success or losing the previous file.
  The UI must preserve the existing theme/override rules and shortcut limitations.
- Verify persistence after restart, cancellation, defaults, validation, external edits and save
  failure. Opening settings must not stop the consoles; font discovery stays lazy, and the existing
  settings veto under measurement remains in force. Any new timed work is declared.

These two milestones are separate deliveries. Their addition does not close F2.7 or change
the completed scope of F2.11 and F2.10. Their order relative to portability is left for scheduling;
macOS and Windows validation remains required.

**Where this list comes from, since D19.** The bar to clear before publishing is that of a WezTerm,
Ghostty or Kitty user — **not** that of an Orca user. That is what puts F2.9 and F2.10 into the
phase and what leaves out the built-in browser, the mobile app, the editor and the spread of agents:
the whole list of what is left out, with who has it, is in **D19**.

**F2.12 was done before F2.10, F2.7 and F2.11, and its number is not recycled either** — for the
same reason as F2.8 further down. It went in front because **the more code there is, the more
expensive it gets**: 43 860 lines of our own at the time, and every milestone adds to them. And
because during the migration any open branch conflicts on everything, so it demanded a clean tree —
which is why F2.10 was held at three deliveries out of four, with choosing the font by its name
waiting until the migration was finished. Both are closed now, a day apart.

**F2.13 appeared in September 2026 and its work is not new: what was missing was the milestone.**
It came out of reading Part I against this table — the phase promises «copy, paste, search, go up
through the scrollback» and three of the four had an owner. **Its place in the order is not decided
here**, only that it exists and that it is a milestone and not a corner of somebody else's.

**Opening a link is not a milestone, and it landed outside the table on purpose.** Every terminal
this phase measures itself against opens the addresses a program prints, and until
[#257](https://github.com/mashware/ivy-history-private/issues/257) this one showed them in the console
and could do nothing else with them, and the panel did not even show its `line.link`: it had been
read and left unpainted since F1.6. It is the D19 bar, not an idea coming in through the front door: `Ctrl`+click on an
address or an OSC 8 hyperlink in a console, a click on a panel's link label, and only `http` and
`https` reaching the desktop's browser. What it decided — the gestures, the painted snapshot a click
resolves against, and the one boundary every address crosses — is **D51**, and batch `W` is what
declares its work to the bench.

**F2.8 is done before F2.6 and F2.7, and the number is not recycled.** Milestone identifiers live in
commits, decisions and in the knowledge store, so renumbering costs more than accepting that the
table is out of order. The reason for bringing it forward: it is the only thing in Phase 2 that
touches **the leg that differentiates**, and August's landscape left two competitors a single field
away ([07-landscape.md](07-landscape.md) → E7 and E8). Scrollback and portability are terminal, and
the terminal is no longer what has to be defended.

F2.3 is the whole reason the phase exists: it is the gap that led to considering this, and it is
what justifies not having taken an off-the-shelf multiplexer.

F2.7 cannot be delayed any further than here. The later it is tested on the other two platforms, the
more expensive every assumption that turned out to be a Linux one gets.

---

## Phase 3 — Bidirectional

Delivered by [#226](https://github.com/mashware/ivy-history-private/issues/226); the scoping boundary
is recorded in **D44**. macOS and Windows validation remains F2.7's work.

- [x] `actions`: buttons declared in the contract that write to their pane's PTY (**D42**)
- [x] **MCP** server with `panel_set`, `panel_get`, `panel_patch`, `panel_retire`, `split_open`,
      `split_read`, `split_close` — the three `split_` verbs keep that word on purpose (**D44**)
- [x] Scoped by the pane's endpoint and the live connection: each agent reaches its own pane and only
      the auxiliary consoles that connection opened

`panel_retire` is the intentional session boundary (**D50**), not another spelling of disconnect.
It clears the document, actions, attention and hold together, detaches untouched auxiliary consoles
that connection owns, preserves the ones the person took over, and answers before their
pseudoterminals are destroyed. A crash or accidental disconnect still preserves the last document
and every console; `/compact` does nothing. The observed file snapshot present at retirement is
suppressed in terminal-owned state rather than deleting `panel.json`, because the file cannot say who
produced it.

Automatic `/clear` retirement is only promised where a harness integration proves that its explicit
lifecycle event invokes this tool on the already-connected MCP server. This repository supplies the
operation but no harness adapter; unsupported integrations remain unsupported rather than opening a
fresh connection or inferring lifecycle from content. The operation is also absent on Windows with
the rest of the control channel until F2.7 proves the named pipe on a real host.

**Do not start without rereading the security table in [03-architecture.md](03-architecture.md).** A
file that declares commands and a button that runs them is code execution in the user's shell; the
command has to be seen before it is run.

---

## Phase 4 — Summary view

Done when: the summary view shows every task in every tab, ordered by what claims attention.

**Parked on purpose.** It depends on the panes and the contract being well worn in.

The screen that answers *«what requires something from me right now?»*: every task in every tab,
ordered by what is waiting on a decision, what is blocked, and what is moving along by itself. The
seed already exists — it is `flow-panel`'s global view — but the good version needs the activity
indicator and the state of every pane at once.

---

## Phase 5 — Supervisor

Done when: a console agent observes the state of every pane and directs the others over MCP.

**Far off, and it is fine that it is.** An agent that observes the state of every pane and directs
the others.

The important part: **the infrastructure is the same as Phase 3's**. The buttons and the supervisor
use the same channel. If it is never done, nothing has been lost.

> **And now there is an external reason for it to stay that way.** The supervisor **cannot be a call
> of ours to a model**: since **4 April 2026** Claude subscriptions do not cover third-party tools,
> so an agent the app called over the API would be paid for by the user separately — exactly what
> **D4** exists to avoid. The supervisor has to be **another console agent**, in its own pane,
> speaking MCP like any other. See [02-decisions.md](02-decisions.md) → D4.

---

## Phase 6 — Board

Done when: the Overview screen no longer exists, and the board shows every configured project with
its roadmap window and every live console's card, with blocks published by agents over MCP and by
scripts through the file transport.

The decision, its reasons and what was discarded are in **D85**. Milestones in delivery order; each
one leaves a usable board.

- [x] **B1 — The board replaces the Overview.** Same entry points (the global control and
  `key.overview`, renamed `key.board`, default `ctrl+shift+o`). One global board, sections grouped
  by project identity (D79: the common Git directory, so worktrees share a section); consoles with no
  project go to «Other consoles». Every live console gets an automatic card built from its existing
  panel document: title, claim, phase and its first steps. The bar keeps the claim counts. Activating
  a card focuses its console, with D68's rules for reordering, vanished targets and maximized
  layouts. Nothing new is published yet, so this milestone needs no contract change. The Overview's
  code, its measurement span and its batches are removed or renamed in the same delivery. — done (#40)
- [x] **B2 — Project roadmaps from a file and published plans.** `roadmap.<name> = <path>` and
  `roadmap.window = 2 3` (two done, three next by default). Markdown task items (`- [x]` / `- [ ]`)
  form the fallback plan; the first unchecked one is in progress. A configured project's section
  shows its published plan when present, otherwise its file plan. The published plan wins whole and
  is persisted per project; `plan_retire` re-exposes the file. The file is watched and repainted on
  change, read off the window thread with a size bound, and rendered inert like the Markdown viewer
  (D72). A configured project with no open console still has its section. A missing file, or one
  with no task items, says so in its block. — done (#53)
- [ ] **B3 — Blocks published by producers.** New MCP tools put and remove a block by an id the
  producer chooses, scoped by `PANEL_ID` like everything else on that channel; the same document can
  be written as a file in `PANEL_DIR`, so a script that does not speak MCP publishes too (D17). Five
  kinds: Markdown, steps, progress, table and a list with states. Each block carries when it was
  written and how long it stays fresh; an old block is dimmed, never removed. A block belongs to the
  console that published it and leaves the board when that console closes. The contract is written
  into [04-panel-contract.md](04-panel-contract.md) before any code reads it.
- [ ] **B4 — Two real producers.** A script example that publishes open pull requests from
  `gh pr list` on a loop, and a skill snippet that has an agent publish its work's steps. Both live in
  the repository and are what the documentation points to.

**Measured like every other screen.** The board's projection, file reading and paint enqueue are
named in the frame report and subtracted once (D13); its batches declare open and closed regimes the
way D68's did. No figure is claimed before repeated valid runs.

**Out on purpose.** Charts (a later block kind, with no case yet), per-tab boards (they would be
mostly empty), web content of any kind, buttons or commands inside blocks, and tasks without a
console.

---

## Document views — Standalone addition

- [ ] **V1 — Shared Files, Markdown, Git and Board sidebar** ([#73](https://github.com/mashware/ivy-history-private/issues/73),
  with Markdown and Git review viewers from [#337](https://github.com/mashware/ivy-history-private/issues/337)).
  Files on the left and a transient drawer below open explicit paths, including local Markdown paths
  clicked in a console, which Files reveals. A PNG or JPEG path clicked in a console, or activated
  in Files, opens in the document tab instead, pinned to that console, decoded once and bounded;
  arrows, ellipses, rectangles and numbered markers drawn on it go back to that console as a copy in
  its own folder plus one submitted line (D113, [#178](https://github.com/mashware/ivy/issues/178)).
  Markdown refreshes on save. Git presents files and hunks in unified or split form, with local and
  base comparisons. Review comments are previewed before insertion into the pinned origin console.
  Files uses #72's pane-keyed explorer; Board remains global. D72 records input isolation, bounded
  loading, responsive suppression and measurement contracts (the rail was removed in #93). Native desktop
  validation remains distinct from headless proofs.

## Updates and release notes — Standalone addition

- [ ] **U1 — Update notifications and release history.** One background stable-release check per
  ordinary launch, an application-menu badge, manual checking and an inert in-app notes dialog with
  bundled installed notes. Explicit links open GitHub release pages; no automatic installer. D75.
  Implementation and validation are tracked on the `update-notifications` branch.

## AI usage — Standalone addition

- [x] **A1 — Claude local usage overview.** One opt-in view with bounded
  background collection, retained normalized accounting, date filters,
  bundled estimates, explicit stop and clear, and named frame costs. D127. (#262)
- [x] **A2 — Claude subscription allowance snapshots.** A previewed statusline
  overlay for verified native launches, independently expiring observations,
  separate consent and immediate revocation. D128. (#264)
- [x] **A3 — Codex official allowances.** Independently enable and refresh account-bound
  snapshots, preserve each quota window, and show freshness only for a verified observation. D129. (#265)

- [ ] **A4 — Codex local history and comparisons.** Separate local opt-in,
  retained Claude history, and hourly, daily and monthly comparisons by
  provider and model. D130. (#263)

## Loose ends

- [ ] Decide the project's name — parked until the prototype is in front of us
- [ ] `flow-note "text"` — a short command to write into the panel of the current branch's task
- [ ] A hook that publishes the state automatically at the end of every step, instead of by hand
- [ ] Tie off two loose ends of the contract: `actions`, and making `header: false` not depend on
      `meta.json` (see [04-panel-contract.md](04-panel-contract.md))
- [ ] Review the terms of use before distributing to third parties (automating subscription sessions
      is a gray area; see [02-decisions.md](02-decisions.md) → D4). **Sharper since April 2026**:
      hosting the official binary is clearly inside —it uses its own session and we do not touch its
      token— but **automating it** from outside is not resolved in writing
- [ ] **A bridge between opencode and `panel.json`** — its backend exposes HTTP with events and its
      sidebar already computes what the panel wants to paint. It would be the contract's second
      producer without touching a line of its code (see [06-references.md](06-references.md))

~~Install `inotify-tools`~~ — it falls with F1.6: the `notify` crate does the same thing and on
macOS and Windows too. As long as the panel keeps running on top of WezTerm, polling by `mtime`
every second works and does not get in the way.

---

## Ideas with no phase

Things we like that **have no phase assigned**. They are neither debt nor commitment: they are
written down so as not to lose them and so that nobody sneaks them into a phase «while we are at
it». If one of them ever goes in, it will be through the front door — with its slot in Part I and
its decision in `02-decisions.md`.

### Tasks and board

**The idea.** That a task be a thing with a name of its own, not just «whatever is running in that
pane»: it is created before having a console, it is queued, it is linked to another one («when this
one finishes, start that one»), and it is seen on a board with columns. It is what Cline Kanban
does, and the **dependency chains** part is genuinely good — it solves chaining work without writing
a script.

**Why it does not go in now.** It clashes head-on with the shape of phases 1–3, and the clash is a
deep one, not one of scheduling:

- Here the unit is **the pane** — a live console, with its `PANEL_ID` and its `panel.json` (D7). A
  queued task does not have a console yet, so it does not have a pane, so it has nowhere to publish.
  Putting tasks in forces inventing a second unit above the pane, and that is a new data model, not
  a new screen.
- «When this one finishes, start that one» demands that the app **know** that something finished.
  That can only come from the contract, published by whoever does the work — never deduced (D6).
  Before Phase 3 is worn in there is no state to trust for triggering anything, and triggering
  processes off an unreliable signal is worse than not triggering.
- Phase 4 already covers 80% of the value without any of this: **ordering by what claims you** is
  more useful than a board, and it needs no task model — only the state that already arrives.

**What would make it go in.** That after using Phase 4 for a while something is still missing, and
that something is concrete: queuing work that does not have a console yet, or chaining without a
script. If what is missing can be solved by ordering Phase 4's list better, no board is needed.


## Gentle standalone experiments (retired 3 December 2026)

The separate Gentle conversation was rejected in [#324](https://github.com/mashware/ivy/issues/324): it removed useful interaction from the complete TUI rather than integrating that TUI with its existing Ivy information panel. D133 retains the historical reasons and discarded alternatives; D139 defines the supported ordinary-console adapter. Retirement removes the executable RPC experiments and their standalone study/validation documents. The observations below preserve useful evidence, not operational instructions or acceptance of the corrected product direction. The [current client matrix](gentle-client-matrix.md) separates ordinary-console evidence from remaining checks.

### Historical feasibility and protocol observations

The documentary study examined Ivy `bd89e654` and public Gentle interfaces; it ran no client or signed-in account. Gentle's desktop client demonstrated a private RPC child per session, while OSC 7501 activity could signal attention without carrying a complete interactive exchange. Neither bridge usage counters nor a capability name established entitlement, billing or a live source owner. The study selected a private session host rather than embedding Tower; that product direction was subsequently superseded.

On Linux, two Gentle Shell 5.1.0 / Pi 1.6.1 processes accepted their own current selection IDs and rejected foreign, completed and prior-process IDs. Cancellation resolved the original question; dropping a process after sending a reply left delivery unknown. The UI callback omitted the structured helper ID known to the task runner, so nearby activity or a title could not safely identify a helper. Task-mode helpers could ask; background-mode dialogs were cancelled. These were process observations using deterministic fixtures, not proof that writing stdin established continuation. [Routing experiment #286](https://github.com/mashware/ivy/issues/286).

The same installed versions showed that foreground abort could leave a delegated helper and its model stream running. Targeted cancellation settled the owning helper, a neighboring session rejected the foreign ID, and its own work completed independently. Stopping one background shell job left its neighbor running. A follow-up retained its original session ID and message history. In a separate Linux shutdown observation, TERM followed by group KILL after a 750 ms grace period ended the launcher, made the detached child's pidfd readable and closed its model stream while the neighboring session completed. Reaping a launcher alone could not prove that every helper exited. [Stop work #296](https://github.com/mashware/ivy/issues/296) · [Helpers #298](https://github.com/mashware/ivy/issues/298).

### Dated runtime and desktop evidence

| Date and environment | Observed result | Boundary |
|---|---|---|
| 28 November 2026, Ubuntu 26.04, Node 24.14.1; Gentle Shell 5.1.0 and 5.0.0 / Pi 1.6.1 | Two isolated clients emitted Unicode deltas, authoritative final text, todo activity and producer-issued numeric IDs; follow-up kept its session while its neighbor stayed unchanged | Deterministic loopback model, temporary profiles, no subscription account; 5.0.0 supported the exercised snapshots and was not a missing-capability witness |
| 28 November 2026, Linux X11/Xvfb, Gentle 5.1.0 | Release desktop showed streaming, producer tasks, independent console input, same-session follow-up, user-close and child-loss states | Isolated virtual desktop and local model; no official-provider login or other OS |
| 28 November 2026, two worktrees with spaces, Gentle 5.1.0 | Declared changes/diff returned the owning worktree and refused traversal; desktop question B received only B's reply while A retained its image and review position; A alone received previewed review feedback | Profiles outside worktrees: Gentle excluded HOME/broad user directories from change roots; opaque roots were not local paths. [Conversation PR #303](https://github.com/mashware/ivy/pull/303) · [Review PR #305](https://github.com/mashware/ivy/pull/305) |
| 28 November 2026, production-frame fixtures | Receiver bytes established exact session routing, retained visible review position, changed comments surviving delayed acceptance and busy/closed destinations retaining feedback; a 640-delta, 2,621,440-byte flood produced visible clipping without losing background questions or independent console input | Python RPC fixtures established receiver/display behavior, not an installed-client desktop or performance result |
| 29 November 2026, Linux X11/Xvfb, Gentle absent from desktop PATH/bundle | Ordinary launch showed a discovery error; the former native launch retained the request and a disconnected history | Failure reporting only |
| 29 November 2026, Gentle Shell 4.0.0 / Pi 1.6.1 / Node 24.14.1 | Shell-only installation ran in the ordinary console but desktop discovery refused it; isolated bundle lookup completed a local-model turn and marked task/helper/change capabilities unavailable | Actual older installed client; no external provider |
| 29 November 2026, official Claude Code 2.1.332 with optional Gentle AI 5.1.0 | Ordinary-console keyboard input received the response defined only in the temporary generated project configuration; a fresh shell produced an external file witness afterward | Existing first-party login reused; no fresh browser sign-in, ecosystem-wide validation or keyboard-only client-exit proof |
| 30 November 2026, Linux X11/Xvfb, Gentle 5.1.0 / Pi 1.6.1 / Node 24.14.1 | Before discovery correction, shell startup found `~/.local/bin` but desktop actions did not; afterward both launch forms completed local-model turns in a project with spaces; disabled integration exposed neither action nor started a client | Fresh release binaries with retained source/hash evidence, private profiles; Node on desktop PATH; arbitrary prefixes, missing Node and provider authentication excluded. D131 retains the bounded discovery decision |

The 29 November desktop artifact had SHA-256 `35ad8f110d1abb68dac149a0c7efe7dfb3523477d9be00029529232961f9ca79`, retained from the preceding delivery. Runtime/tests were unchanged between tested `148ad1e3` and delivered `32606cee`; reuse of that binary identified the observed artifact rather than establishing reproducible builds. The Gentle AI archive checksum matched its published checksum and its three setup checks passed. The project-only instruction mapped `Ivy native console witness` to `IVY_GENTLE_INTERACTIVE_OK`; the independent shell witness was `ordinary-console-after-official-ok`. No credentials or account identifiers were published. Ctrl-C twice did not exit the official client's vim-mode interface; its owned process was terminated separately.

A read-only Claude Code 2.1.332 authentication check on 28 November reported existing first-party login. That metadata alone did not establish interactive use; the 29 November keyboard witness supplied the narrower interactive observation above. Native macOS/Windows desktop discovery, paths, lifecycle and official-client interaction were not exercised and were explicitly deferred on 29 November. Linux builds and deterministic fixtures do not establish another platform's desktop behavior. These standalone observations do not complete [#280](https://github.com/mashware/ivy/issues/280) or the real Codex account acceptance remaining in #324.


### Historical engineering observations from the retired host

These observations preserve evidence from the removed standalone implementation. They are reusable engineering lessons where stated, not current installed-adapter contracts or retained executable fixtures.

- **Fixture geometry, 1 December 2026:** a settled reply could precede independent helper discovery. A genuine `commands=[]` receipt added an unavailable-helper label and moved the composer hint from [494.6,496.5] to [494.6,519.5]. The stale-coordinate path failed the empty-draft assertion; the current-coordinate path passed exact independent receiver checks with production unchanged. Synchronizing the real helper response through a file handshake established geometry without assigning focus or guessing a delay. A separate child-receiver mutation failed exact bytes. Former evidence: `native_transcript_composer_and_neighbor_console_own_their_input_under_flood`, `helper_rows`, the deleted conversation view and helper monitor. This established a valid race, not the exact schedule of an older intermittent failure.
- **Authoritative stream blocks, 30 November 2026:** integrity-verified Pi AI 1.6.1 declarations, `pi-messages.js` and `openai-responses-shared.js` treated block-end content as authoritative. A Gentle 5.1.0 trace contained an already-populated initial snapshot followed by the same first delta. Initial blocks therefore needed stable producer indices and final replacement, rather than flattening every initial block into index zero. Six former `text_end_*` cache-effect witnesses failed when final admission was removed, including duplicated-prefix and initial-neighbor cases. Assertions before whole-message completion exposed defects that empty-start or final-message-only fixtures could hide. Former symbols: `ConversationStore::observe`, `Display::observe`, `Display::poll`.
- **Two bounded handoffs, recorded 28 November 2026:** folding display traffic only between supervisor and GUI left the reader-to-supervisor control boundary vulnerable to the same stall. Saturating each boundary and checking shutdown independently detected the defect; ordinary successful streaming could not. The retired decoder also required byte-budget and exact pending-class admission before applying `changed` or `session_switching` ownership effects. Foreign-response negative witnesses needed an admitted sequence-rewind positive control. These were the private RPC graph's boundaries, not claims about the installed adapter's queues or sequence protocol.
- **Layered diff and text budgets, recorded 28 November 2026:** the standalone decoder distinguished 256 KiB decoded UTF-8 diff text, 2 MiB decoded inner responses and 4 MiB twice-encoded outer JSONL records; ordinary control envelopes stayed at 128 KiB. Only an exact pending diff read admitted the larger class. ASCII and escaping-expansion witnesses exercised all three budgets. Separately, Gentle 5.1.0 clipped task text in UTF-16 units: a valid 500-character CJK title occupied 1,500 UTF-8 bytes. Protocol admission and explicitly marked display clipping were distinct. Those exact retired decoder budgets are not current ordinary-panel contracts.
- **Platform callers, recorded 28 November 2026:** native Windows CI in [PR #303](https://github.com/mashware/ivy/pull/303) failed E0425 before tests after extraction left a cfg-disabled sibling using its old helper path. Explicit sibling paths and `pub(super)` visibility required platform compilation; green Linux tests could not establish the Windows caller. Former evidence was the deleted `transport/process.rs`, `process/owned.rs` and `process/windows.rs` graph.
- **Repeated-frame fairness, recorded 28 November and 1 December 2026:** repeated egui passes could recreate a per-frame transcript allowance or advance rotation after exhaustion, repeatedly putting one session first. Two continuously backlogged sessions across repeated passes and consecutive frames exposed starvation that a single backlog could not. This is historical transcript evidence, not a current transcript cap, console pump-budget change or performance claim.
- **Worker observation time, recorded 28 November 2026:** the native review's completed file read could wait while its view was hidden. Capturing observation time and fingerprint with content in the worker avoided falsely fresh bytes at later GUI consumption; delayed-consumption witnesses covered text and images. The native wrapper and its snapshot-specific result contract were retired. The surviving generic loader alone does not establish that timestamp/fingerprint contract.
- **Helper snapshots, 27 November 2026:** the former Gentle 5.1.0 RPC monitor observed a maximum 50-helper full projection, shared desktop event sequences and session-switch epochs. A newer helper push superseded both a pending list reply and its timeout. A Desktop-only Pi host could advertise `list_subagents` yet answer `agents_unavailable`; capability advertisement was not owner evidence. [#298](https://github.com/mashware/ivy/issues/298) included owner/reset and late-timeout regressions plus independent two-client cancellation. Those private RPC rules remain historical and must not be attributed to the installed owner transport.
