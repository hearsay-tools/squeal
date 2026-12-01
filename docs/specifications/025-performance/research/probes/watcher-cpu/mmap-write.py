# Throwaway: replaces the byte at <offset> of <file> with <char> through a shared mmap, which
# inotify does not report (inotify(7): "modifications that may occur because of mmap(2)").
import mmap, sys
path, offset, char = sys.argv[1], int(sys.argv[2]), sys.argv[3].encode()
with open(path, "r+b") as f:
    m = mmap.mmap(f.fileno(), 0)
    m[offset:offset + 1] = char
    m.flush(); m.close()
