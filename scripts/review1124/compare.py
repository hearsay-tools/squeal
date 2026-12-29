"""Corrected preservation assertion, and stable evaluated on the identical bytes.
This is a new bounded diagnostic trial, never a retry-until-pass loop.
"""
from native import *
import fcntl
import re

