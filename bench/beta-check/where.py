"""Where the tests run: on the private guest, or with --local on this machine."""
from inputs import opt
if opt.local:
    from local import *
else:
    from provider import *
