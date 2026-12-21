# ADR-164: The keyboard reaches every part, and shows where it is

Status: accepted 2026-12-06 from issue #36 (playing, pausing and skipping
from anywhere; F6 passing the player under the preview; nothing showing
which part has the keyboard), with the user's choices below. Built on
Linux and checked there on Xvfb (`just frames-check`, its keys steps);
the pinned player's keys and the preview's player in a window not tried
(no film or track played in the check); macOS and Windows not compiled.
Amended 2026-12-21, issue #53 (decision 8).

## Context

- **The players' keys worked only once a player had the keyboard**
  (`keymap.rs`, the `media` and `player` places): Space, ←/→, Shift+←/→, M,
  ↑/↓. Their commands (`ui.player`) acted on the pinned player whatever
  had the keyboard, else on the preview's track when it was a sound, not
  a film; the palette's previous and next went to the preview's alone
  (`ui.media_step`).
- **A row's + on the Keyboard page** gave new keys where the action's
  first key worked (`Action::context`): a player's keys could not be made
  to work from the files. The New Shortcut form could, through its
  Anywhere.
- **F6 went round the sidebar, the files, the timeline and the preview**,
  never the pinned player, which Tab alone reached. Escape went back to
  the files from the sidebar, the timeline and Activity; in the preview's
  player it closed the preview.
- **Nothing showed which part had the keyboard** but the sidebar, whose
  own cursor is drawn only while it has it.
- Other file managers' panel keys are pure toggles (Dolphin's F9, F11;
  Nautilus' F9; Explorer's Alt+P; Finder's ⌘⌥S); the focus goes round
  by F6 or Tab, or straight to the address (Alt+D, Ctrl+L).

## Decision

1. **What plays is one target** for `ui.player`, the palette's Player
   rows and the desktop's media keys: the pinned player, else the
   preview's, a film's as a track's (`Shell::playing`). Previous and next
   step what plays (`player_step`); the preview's own Shift+←/→ step its
   tracks (`ui.media_step`, "Preview: next track"). What the desktop is
   told plays stays the preview's sound alone (`publish_now_playing`).
   No keys anywhere by default for them (the user's choice): the palette
   offers them, and keys of one's own.
2. **A row's + gives keys that work anywhere in the window** when asked:
   a check, Anywhere in the window, in the bar (`KeyEditor::anywhere`),
   for an action whose keys work in a place.
3. **F6 goes round the pinned player too**, after the preview, while it
   shows, then Activity while it is open (2026-12-07). Escape goes back to the files from every part (the preview,
   its picture, map and model, the pinned player), but in peek, a viewer,
   the whole screen and another program's dialog, whose Escape closes
   them (the user's choice). The preview's player leaves the whole screen
   first (`ui.media_escape`, its words given a new id).
4. **Each part has a command that takes the keyboard there**, showing the
   part first where it is hidden, and back to the files from it: Focus
   file list, Focus sidebar, Focus preview, Focus player (the pinned one,
   else the preview's), Focus timeline, and Activity's own. Their keys are
   Alt and a letter (the user's choice): Alt+F, Alt+S, Alt+P, Alt+M,
   Alt+T, Alt+A, and Alt+D the address as in browsers (`GO_TO_KEYS`).
   None on a Mac, where Option and a letter types a character and
   Control with Option is VoiceOver's. In the terminal they are its
   programs'; a dialog's own Alt+A wins inside it.
5. **The panels' keys stay pure toggles** (F9, F11, F7): they show and
   hide, as other file managers' do. F4 keeps taking the keyboard in and
   out of the terminal.
6. **Where the keyboard is, shown** (`keys_shown.rs`): found once a frame
   (`Shell::keys_part`). While another part holds it, the files' selection
   is drawn on `highlight` in their own colors (`Look::quiet`), as Dolphin
   and Finder draw a list without the keyboard; a menu, a dialog or a
   field takes nothing from it. The part a key moved the keyboard to (F6,
   Escape, an Alt key, Tab to the other pane) is outlined in the accent,
   until a press of the pointer (`keys_by_key`).
7. **Tabs by number stay Alt+1–8, Alt+9 the last** (already bound,
   `ops-basic`). **Views stay Ctrl+1–3**, as in Dolphin, Nautilus, Nemo
   and Thunar: a Ctrl+Shift+digit cannot be bound, gpui leaving out the
   Shift a digit takes (US `ctrl-!`), and AZERTY's Ctrl+Shift+& arriving
   as `ctrl-1`, Ctrl+&'s own.
8. **The arrows walk the files in peek and a viewer's window, over what
   plays too** (2026-12-21, issue #53, the user's choice). A film or a
   track arriving took every key of the player's: Down lowered the volume
   and the walk stopped there, against what the guide says of both. A
   previewer's arrows go from file to file (PowerToys Peek, QuickLook for
   Windows, Finder's behind Quick Look), a player's seek and set the
   volume (QuickTime). So Up and Down always walk. Left and Right walk
   until the user plays or clicks the film, a picture to pass until then,
   and then seek. Gwenview's Up and Down walk and its Left and Right
   always seek, and its users say they get stuck on a film (KDE bug
   493211): not chosen. A film playing by itself on arrival is not the
   user playing it. Ctrl (Cmd on a Mac) and an arrow is the player's
   always, as Ctrl+←/→ were in peek; Space plays and pauses, as before.
   In the panel and on the whole screen the arrows stay the player's.

## Consequences

- The reporter's case: from the files, Alt+M then Space plays or pauses,
  Escape comes back; or keys of their own for "Player: play or pause"
  and its kin, anywhere. The window's keys for the player and the
  palette's Player rows reach a film in the preview now as they reach a
  track; the desktop's media keys reach what is announced to it (the pin,
  else a track the preview plays): a film in the preview, never
  announced, takes them only pinned (corrected 2026-12-07).
- Alt+F, Alt+S, Alt+P, Alt+M, Alt+T and Alt+D are taken in every place
  but the terminal; Alt+A is the dialog's inside it.
- A Mac has the commands and no keys for them: the palette offers each
  (Focus preview, Focus player, Focus timeline among them), and so the
  Keyboard page, for keys of one's own.
- A part shown first (the preview off, the timeline closed, the pin in
  the footer, whose panel is opened) takes the keyboard once what it
  shows is in place, at the end of the sync that settles the window
  (`keys_shown::Wanted`), however long that takes; a click, another key
  or the keyboard moving meanwhile drops it (2026-12-07).
- Activity, open over the files, is a part as the others (2026-12-07):
  last in F6's round, outlined, the files quiet while it has the
  keyboard; Alt+A folds it from inside.
- A dialog open over the files takes the keys: the window's (these Alt
  keys, F6, Ctrl+L) do nothing behind it (`Shell::dialog_takes`,
  2026-12-07).

## Checked

See STATUS-LOG.md, 2026-12-06.
