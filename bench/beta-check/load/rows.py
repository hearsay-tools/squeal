"""Counts the rows each transaction changed, from the frames that recorder.py kept.

A row counts once when it is added, removed or changed. A row written again with the same bytes does not count: the
bytes written show that. Entries of secondary indexes do not count. Rows on a page that is free at the end cannot be
named, they are under `?`."""
import collections, contextlib, sqlite3
from recorder import BLOCK, FRAME, PAGE, STORES

TABLE_LEAF, INDEX_LEAF, TABLE_NODE, INDEX_NODE = 13, 10, 5, 2


def varint(b, i):
    n = 0
    for k in range(9):
        c = b[i + k]
        if k == 8:
            return n << 8 | c, i + 9
        n = n << 7 | c & 127
        if c < 128:
            return n, i + k + 1


def be(b, i, n=2):
    return int.from_bytes(b[i:i + n], 'big')


def pointers(page, number):
    """(kind of page, offsets of its cells). A page that maps pointers for auto-vacuum is none."""
    at = 100 if number == 1 else 0
    kind = page[at]
    if kind not in (TABLE_LEAF, INDEX_LEAF, TABLE_NODE, INDEX_NODE) or number >= 2 and (number - 2) % (PAGE // 5 + 1) == 0:
        return None, []
    first = at + (12 if kind in (TABLE_NODE, INDEX_NODE) else 8)
    return kind, [be(page, first + 2 * i) for i in range(min(be(page, at + 3), PAGE // 2 - 60))]


def cells(page, number):
    """The rows on a page as bytes. Of a long row only the part on this page."""
    kind, places = pointers(page, number)
    out = []
    if kind in (None, TABLE_NODE):
        return out
    for at in places:
        if not 8 <= at < PAGE - 3:
            return []                           # a free page that only looks like one of a tree
        size, i = varint(page, at + 4 if kind == INDEX_NODE else at)
        start = at + 4 if kind == INDEX_NODE else at
        if kind == TABLE_LEAF:
            _, i = varint(page, i)
        most = PAGE - 35 if kind == TABLE_LEAF else (PAGE - 12) * 64 // 255 - 23
        if size > most:
            least = (PAGE - 12) * 32 // 255 - 23
            part = least + (size - least) % (PAGE - 4)
            size = (part if part <= most else least) + 4
        out.append(page[start:i + size])
    return out


def trees(path):
    """page -> table name, or None for a secondary index."""
    raw = path.read_bytes()
    with contextlib.closing(sqlite3.connect(path.as_uri() + '?mode=ro&immutable=1', uri=True)) as db:
        roots = db.execute('select type,tbl_name,rootpage from sqlite_schema where rootpage>0').fetchall()
    owner = {1: 'sqlite_schema'}
    for kind, name, root in roots:
        todo = [root]
        while todo:
            number = todo.pop()
            page = raw[(number - 1) * PAGE:number * PAGE]
            if len(page) < PAGE or number in owner:
                continue
            owner[number] = name if kind == 'table' else None
            what, places = pointers(page, number)
            if what in (TABLE_NODE, INDEX_NODE):
                at = 100 if number == 1 else 0
                todo += [be(page, x, 4) for x in places] + [be(page, at + 8, 4)]
    return owner


def changes(folder, final):
    """Yields (time, store, Counter of rows by table, pages, generations not seen) for each transaction."""
    bases, owners, known = {}, {}, [{} for _ in STORES]
    for i, name in enumerate(STORES):
        base, last = folder / f'{name}.base', final / f'{name}.sqlite'
        bases[i] = base.read_bytes() if base.exists() else b''
        owners[i] = trees(last) if last.exists() else {}
    with open(folder / 'frames.bin', 'rb') as f:
        while block := f.read(BLOCK.size):
            at, store, lost, count = BLOCK.unpack(block)
            raw, new, pages = f.read(count * FRAME), {}, 0
            for n in range(count):
                x = n * FRAME
                new[be(raw, x, 4)] = raw[x + 24:x + FRAME]
                pages += 1
                if raw[x + 4:x + 8] == b'\0\0\0\0':
                    continue
                yield at, STORES[store], differ(new, known[store], bases[store], owners[store]), pages, lost
                new, pages, lost = {}, 0, 0


def differ(new, known, base, owner):
    added, gone = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
    for number, page in new.items():
        old = known.get(number) or base[(number - 1) * PAGE:number * PAGE]
        known[number] = page
        name = owner.get(number, '?')
        if page == old or name is None:
            continue
        added[name].update(cells(page, number))
        if len(old) == PAGE:
            gone[name].update(cells(old, number))
    rows = collections.Counter()
    for name in {*added, *gone}:
        n = max((added[name] - gone[name]).total(), (gone[name] - added[name]).total())
        if n:
            rows[name] = n
    return rows
