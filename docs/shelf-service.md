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
| Name | `org.mandara.Shelf1` |
| Object | `/org/mandara/Shelf1` |
| Interface | `org.mandara.Shelf1` |

The name is owned while the shelf is there, and only then. Skwir never
starts a program to have it.

```xml
<interface name="org.mandara.Shelf1">
  <method name="List">
    <arg name="revision" type="t" direction="out"/>
    <arg name="shelves" type="a(tba(tsb))" direction="out"/>
  </method>
  <method name="Add">
    <arg name="shelf" type="t" direction="in"/>
    <arg name="uris" type="as" direction="in"/>
    <arg name="revision" type="t" direction="out"/>
    <arg name="on" type="t" direction="out"/>
  </method>
  <method name="Remove">
    <arg name="items" type="at" direction="in"/>
    <arg name="revision" type="t" direction="out"/>
  </method>
  <method name="Moved">
    <arg name="files" type="a(ss)" direction="in"/>
    <arg name="revision" type="t" direction="out"/>
  </method>
  <signal name="Changed">
    <arg name="revision" type="t"/>
  </signal>
</interface>
```

- **`List`** gives every open shelf, oldest first: its id, whether it is
  minimized, and its files, each an id, a `file://` URI and whether it is
  a folder. What else a shelf holds (a text, a link, a picture it keeps
  itself) is no file and is not listed. Nor is a file past the first
  5,000 of all the shelves, where the user dropped more.
- **`Add`** puts files on a shelf by reference: `0` is the newest open
  one, and a new one where none is open. A file already on a shelf is not
  added again; one that is not there, or that there is no room for, is
  left out. It answers the shelf the new ones are on; where none is new,
  the one that has them already; `0` where no shelf has any. At most 500
  in a call.
- **`Remove`** takes items off by their ids, whatever shelf they are on.
  An id not there is ignored. The files stay where they are. At most
  5,000 in a call.
- **`Moved`** says that files are elsewhere now: the URI each had, and
  the one it has. Every item of such a file follows, all at once, so two
  that changed places do. Told of a folder, only an item that is that
  folder follows, not one inside it. A file that is not at its new place
  is left as it was. The items of closed shelves the desktop can bring
  back follow too. At most 5,000 in a call.
- **`Changed`** says that `List` would answer otherwise, once for changes
  made close together, with the last revision.

What holds for all of them:

- **A URI** is a file's on this computer: `file:///…` or
  `file://localhost/…`, percent-encoded byte by byte, absolute, with no
  `.` nor `..`, and never the root's. A call with another is refused whole
  (`org.freedesktop.DBus.Error.InvalidArgs`), as is one for a shelf that
  is not open; one that holds too much is refused with `LimitsExceeded`.
- **Calls are done in the order they come**, each before the next is
  begun, `List` among them: a list shows all that was asked before it, and
  nothing asked before it is done after it. So a call that answered is
  done, and where an answer was lost, the next list shows what became of
  it. It is read before anything is told again: a second `Moved` could
  follow another file that has the old name by now.
- **A call that failed is not done, then or later.** Mandara looks at the
  files `Add` and `Moved` name for 3 seconds at most. On a drive that does
  not answer, the call then fails (`org.freedesktop.DBus.Error.Failed`),
  and so does each later one that names files, at once, until the drive
  answers. `List` and `Remove` look at no files, but wait for the calls
  before them, each of which may take those 3 seconds.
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

Skwir waits 5 seconds for an answer. What it gave in a call that never
answered counts as given until a later list is answered: a file taken off
its shelf meanwhile, and on that list, is taken off there too. An `Add`
refused for one URI (`InvalidArgs`) is sent again file by file, so that
one keeps none of the others back. A `Moved` refused so is not, as files
that changed places are followed at once or not at all: their old names
are taken off and their new ones added.

Where the name changes hands, two shelves are joined: a file on both is
one item, by its path, and nothing is taken off either, but for what the
user took off Skwir's meanwhile, where the new owner lists the same item
under the same id. Where the name goes away, Skwir keeps what it had.
