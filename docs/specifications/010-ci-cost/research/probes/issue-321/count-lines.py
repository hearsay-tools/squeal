# Throwaway probe: count physical lines in tracked nonbinary src files at origin/main.
import subprocess

paths = subprocess.check_output(
    ['git', 'ls-tree', '-r', '--name-only', 'origin/main', '--', 'src/'], text=True
).splitlines()
raw = subprocess.check_output(
    ['git', 'cat-file', '--batch'],
    input=''.join(f'origin/main:{path}\n' for path in paths).encode(),
)
offset = 0
counts = []
for path in paths:
    end = raw.index(b'\n', offset)
    size = int(raw[offset:end].split()[-1])
    start = end + 1
    body = raw[start:start + size]
    offset = start + size + 1
    if b'\0' not in body:
        counts.append((len(body.splitlines()), path))
print(f'nonbinary src files: {len(counts)}; above 300 lines: {sum(n > 300 for n, _ in counts)}')
for lines, path in sorted(counts, reverse=True)[:3]:
    print(lines, path)
