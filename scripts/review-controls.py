import os, pathlib
b={};exec((pathlib.Path(__file__).parent/'review1178-probe.py').read_text().split('\ntry:\n for v in')[0],b)
try:
 for v in b['VERSIONS']:b['sequence'](v,'container')
finally:
 for r in b['LIVE']:r.close()
 for h in set(r.home for r in b['LIVE']):b['shutil'].rmtree(h,ignore_errors=True)
