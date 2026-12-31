# The desktop's shelf, on the session bus

Some desktops have a shelf of their own: a small card you drop files on,
to pick them up again elsewhere. Skwir has one too. Where the desktop
serves the interface below, the two are one shelf
([ADR-185](adr/185-one-shelf-with-the-desktop-s.md)): a file put on
either, or taken off it, is so on both, and one Skwir renames or moves is
found under its new name.

Mandara's floating shelves (its Stash plugin) serve it. Any desktop, or
any program that keeps a shelf, may.

| | |
| --- | --- |
| Bus | the session's |
| Name | `sh.mandara.Shelf1` |
| Object | `/sh/mandara/Shelf1` |
| Interface | `sh.mandara.Shelf1` |

The name is owned while the shelf is there, and only then. Skwir never
starts a program to have it.

```xml
<interface name="sh.mandara.Shelf1">
  <method name="List">
    <arg name="revision" type="t" direction="out"/>
    <arg name="cut" type="b" direction="out"/>
    <arg name="shelves" type="a(tba{sv}a(tsba{sv}))" direction="out"/>
  </method>
  <method name="Add">
    <arg name="shelf" type="t" direction="in"/>
    <arg name="uris" type="as" direction="in"/>
    <arg name="revision" type="t" direction="out"/>
    <arg name="files" type="a(stt)" direction="out"/>
  </method>
  <method name="Remove">
    <arg name="items" type="at" direction="in"/>
    <arg name="revision" type="t" direction="out"/>
  </method>
  <method name="Moved">
    <arg name="files" type="a(ss)" direction="in"/>
    <arg name="revision" type="t" direction="out"/>
    <arg name="became" type="as" direction="out"/>
  </method>
  <signal name="Changed">
    <arg name="revision" type="t"/>
  </signal>
</interface>
```

- **`List`** gives every open shelf, oldest first: its id, whether it is
  minimized, what else is said of it, and its files, each an id, a
  `file://` URI, whether it is a folder, and what else is said of it. What
  is said besides is a dictionary, empty today, so that something can be
  added: a reader passes over a name it does not know. What else a shelf
  holds (a text, a link, a picture it keeps itself) is no file and is not
  listed. Of all the shelves 5,000 files are listed at most; `cut` says
  that they hold more, and then a file not listed may still be there.
- **`Add`** puts files on a shelf by reference: `0` is the newest open
  one, and a new one where none is open. It answers for each file, in the
  order they were named: what became of it, the shelf it is on and its
  item there (`0` and `0` where it is on none). At most 500 in a call.
- **`Remove`** takes items off by their ids, whatever shelf they are on.
  An id not there is ignored. The files stay where they are. At most
  5,000 in a call.
- **`Moved`** says that files are elsewhere now: the URI each had, and
  the one it has. Every item of such a file follows, all at once, so two
  that changed places do. It answers for each file, in their order. Told
  of a folder, only an item that is that folder follows, not one inside
  it. Where one stays, one that takes its name stays too, with the same
  answer. The items of closed shelves the desktop can bring back follow
  as well. At most 5,000 in a call, each file once.
- **`Changed`** says that `List` would answer otherwise, once for changes
  made close together, with the last revision.

What became of a file, as `Add` and `Moved` say it:

| | |
| --- | --- |
| `added` | on the shelf now |
| `held` | on a shelf already, and not added again |
| `full` | left out: the shelves take no more |
| `moved` | its items are at its new place |
| `unheld` | no shelf has it where it was |
| `missing` | nothing is there: left out, or left as it was |
| `unreachable` | its drive did not answer: nothing was done, then or later; it may be asked again |
| `invalid` | no URI of a file on this computer |

A word a reader does not know is one of a file nothing was done with. A
file that is refused never keeps another from what was asked of it.

What holds for all of them:

- **A URI** is a file's on this computer: `file:///…` or
  `file://localhost/…`, percent-encoded byte by byte, absolute, with no
  `.` nor `..`, and never the root's. A call for a shelf that is not open
  is refused whole (`org.freedesktop.DBus.Error.InvalidArgs`), and one
  that names too many files too (`LimitsExceeded`).
- **Calls are done in the order they come**, each before the next is
  begun, `List` among them: a list shows all that was asked before it, and
  nothing asked before it is done after it. So a call that answered is
  done, and where an answer was lost, the next list shows what became of
  it. It is read before anything is told again: a second `Moved` could
  follow another file that has the old name by now.
- **No drive is waited for long.** Mandara looks at a file for a second,
  and at those of a call for 3. One that takes longer is `unreachable`, as
  is every other on its drive, at once, until that answers; files
  elsewhere are done as ever. `List` and `Remove` look at no file.
- **The same call again**, while the first still waits and nothing else
  was to change since, is that one. Mandara lets 16 calls wait and refuses
  more (`LimitsExceeded`).
- **A revision** grows with each change for as long as one program (one
  unique name on the bus) owns the name, and says nothing across two.
- **An item's id** is never given to another item. It stays the item's
  while the file moves.

## What a follower does

A change is never answered with a change. Skwir keeps what the desktop
held when it last read it; what its own shelf has besides, or no longer
has, is what it still has to tell. What it reads is laid over both, so
what came from the desktop differs from nothing and is not told back. A
`Changed` whose revision was read already is not read again.

It tells what was taken off first, then what moved, then what is new.
What is `unreachable` is asked again after 1, 2, 4, 8 and 16 seconds, and
holds back nothing meanwhile. What is `missing`, `full` or `invalid` stays
on Skwir's shelf alone, and is offered again under another name; of a move
answered so, the old name is taken off and the new one added.

A list cut short takes nothing off Skwir's shelf: only a file that is on
no whole list was taken off.

A file on an encrypted drive, or encrypted by itself, is not told
([ADR-172](adr/172-encrypted-files-and-vaults-through-installed-tools.md)): the desktop's shelf would
keep its name once the drive is locked. One moved into such a drive is
taken off the desktop's shelf, and stays on Skwir's.

Skwir waits 5 seconds for an answer. What it gave in a call that never
answered counts as given until a later list is answered: a file taken off
its shelf meanwhile, and on that list, is taken off there too.

Where the name changes hands, two shelves are joined: a file on both is
one item, by its path, and nothing is taken off either, but for what the
user took off Skwir's meanwhile, where the new owner lists the same item
under the same id. Where the name goes away, Skwir keeps what it had.

Only a Skwir with a window follows a shelf, never `skwir cmd` or `skwir
index`. It asks the bus who serves one as something is put on its shelf or
the shelf is opened, and with either so, as its window comes to the front.
Where nobody does, that question is all it costs.
