"""Counts the rows each transaction changed, from the frames that recorder.py kept.

A row counts once when it is added, removed or changed. A row written again with the same bytes does not count: the
bytes written show that. A row is the same one by its rowid or primary key, so 5 rows removed and 5 others added are 10.
Entries of secondary indexes do not count. Of a row longer than a page only the part in the tree is compared."""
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


class Store:
    """The pages of one database as the log changes them, and which tree each page is in."""
    def __init__(self, base, final):
        self.base, self.pages, self.children, self.owner = base, {}, {}, {}
        self.roots, self.keys = [], {'sqlite_schema': 0}        # table -> values in its primary key, 0 with a rowid
        if final.exists():
            with contextlib.closing(sqlite3.connect(final.as_uri() + '?mode=ro&immutable=1', uri=True)) as db:
                self.roots = db.execute('select type,tbl_name,rootpage from sqlite_schema where rootpage>0').fetchall()
                bare = {name for name, without in db.execute('select name,wr from pragma_table_list') if without}
                for kind, name, _ in self.roots:
                    if kind == 'table':
                        self.keys[name] = db.execute('select count(*) from pragma_table_info(?) where pk>0', (name,)).fetchone()[0] if name in bare else 0
        self.owner = self.trees()

    def page(self, number):
        return self.pages.get(number) or self.base[(number - 1) * PAGE:number * PAGE]

    def below(self, number):
        """The pages under a node. None for a leaf."""
        if number not in self.children:
            page = self.page(number)
            kind, places = pointers(page, number) if len(page) == PAGE else (None, [])
            node = kind in (TABLE_NODE, INDEX_NODE)
            self.children[number] = [be(page, x, 4) for x in places if x < PAGE - 3] + [be(page, 108 if number == 1 else 8, 4)] if node else None
        return self.children[number]

    def trees(self):
        """page -> table name, or None for a secondary index. A page that is free or holds the rest of a long row is not in it."""
        owner = {}
        for kind, name, root in [('table', 'sqlite_schema', 1), *self.roots]:
            todo = [root]
            while todo:
                number = todo.pop()
                if number not in owner:
                    owner[number] = name if kind == 'table' else None
                    todo += self.below(number) or ()
        return owner

    def commit(self, new):
        """Rows by table that these new pages change."""
        added, gone = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
        def count(to, numbers):
            for n in numbers:
                if self.owner.get(n) and len(self.page(n)) == PAGE:
                    to[self.owner[n]].update(cells(self.page(n), n))
        new = {n: page for n, page in new.items() if page != self.page(n)}
        was, old, nodes = self.owner, {n: self.page(n) for n in new}, {n for n in new if self.below(n)}
        self.pages.update(new)
        for n in new:
            self.children.pop(n, None)
        # Only a page with pages below it can move others in or out of a tree. A page that left is often not written.
        now = self.trees() if nodes or any(self.below(n) for n in new) else was
        moved = {n for n in {*was, *now} if was.get(n) != now.get(n)} if now is not was else set()
        self.pages.update(old)
        count(gone, {*new, *moved})
        self.pages.update(new)
        self.owner = now
        count(added, {*new, *moved})
        rows = collections.Counter()
        for name in {*added, *gone}:
            changed = [*(added[name] - gone[name]), *(gone[name] - added[name])]
            if changed:
                rows[name] = len({identity(c, self.keys[name]) for c in changed})
        return rows


def changes(folder, final):
    """Yields (time, store, Counter of rows by table, pages, generations not seen) for each transaction."""
    stores = []
    for name in STORES:
        base = folder / f'{name}.base'
        stores.append(Store(base.read_bytes() if base.exists() else b'', final / f'{name}.sqlite'))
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
                yield at, STORES[store], stores[store].commit(new), pages, lost
                new, pages, lost = {}, 0, 0


def identity(cell, keys):
    """What names a row: its rowid, or in a table without one the `keys` first values, its primary key."""
    size, i = varint(cell, 0)
    if not keys:
        return varint(cell, i)[0]
    head, at = varint(cell, i)
    end = body = i + head
    for _ in range(keys):
        kind, at = varint(cell, at)
        end += (kind - 12) // 2 if kind >= 12 else (0, 1, 2, 3, 4, 6, 8, 8, 0, 0, 0, 0)[kind]
    return cell[i:at] + cell[body:end] if end <= len(cell) else cell
