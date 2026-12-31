# Skwir documentation

## Using Skwir

- [User guide](guide.md): the window, moving around, views, files,
  searching, tags, previews, settings.
- [Previews](previews.md): what each kind of file shows, and the optional
  programs it needs.
- [The desktop's shelf on the session bus](shelf-service.md): what a
  desktop serves for its shelf and Skwir's to be one.
- [README](../README.md): installing, scripts and agents, plugins from
  outside Skwir.

## Writing a plugin

- [Writing a plugin](plugins/README.md) and [its protocol](plugins/protocol.md).

## Contributing

- [CONTRIBUTING](../CONTRIBUTING.md): reporting problems, building,
  checking.
- [AGENTS.md](../AGENTS.md): the principles and engineering rules, for
  people and agents alike; [invariants/](invariants/): the binding rules
  of each area.
- [Decisions](adr/README.md): the ADRs, one per door closed.
- [PLAN.md](PLAN.md): phases, gates, status and what is left;
  [STATUS-LOG.md](STATUS-LOG.md): the dated record of what was built,
  measured and checked.
- [PORTING.md](PORTING.md): what is still Linux-only;
  [HELP-WANTED.md](HELP-WANTED.md): helping with macOS and Windows.
- [RELEASING.md](RELEASING.md): preparing a release, building and
  checking its packages, the GitHub draft and the AUR.
- Design records and measurements: [the preview frame](preview-frame.md),
  [PDF engines compared](pdf-comparison.md),
  [video playback](video-playback.md),
  [indexing and AI](indexing-and-ai.md) (a design, not built: the
  harvest, the extract provider, trigrams, vectors, model providers,
  suggestions and organizing),
  [internationalisation](i18n.md) (research, nothing decided: messages
  as data, Fluent against gettext and the rest, ICU4X, right-to-left
  limits, translators).
