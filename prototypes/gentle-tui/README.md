# Ordinary Gentle TUI and Ivy panel ownership experiment

This experiment keeps Gentle's real TUI as the input surface and observes its
producer-declared state. It is not a production adapter and does not replace the
console with a separate native conversation.

The initial capability check uses a real PTY with private profiles, no account
credentials and no model requests. Its synthetic pane identity is explicitly
**not** evidence of Ivy routing or desktop focus. A custom slash-command receipt
proves that Gentle consumed the input rather than merely echoing it.

```sh
python3 /absolute/path/to/prototypes/gentle-tui/probe.py --node /absolute/path/to/node --launcher /absolute/path/to/gentle-shell.mjs --evidence /absolute/path/to/new-evidence-directory
```

The output directory must not already exist. `owned-paths.json` records its private
scratch directory; evidence is retained for inspection. The launcher and runtime
are explicitly supplied and hashed. This probe currently requires Linux.

Two real Ivy panes, visible mapped panels, focus/input isolation, declared state
transitions, competing-producer refusal and full lifecycle acceptance remain
pending until the complete experiment has run. Source capability is not runtime
acceptance.
