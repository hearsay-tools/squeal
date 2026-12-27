"""Reach the post-run installation window independently of the earlier window."""
from races import *
lab=Lab();errors=[]
try:
    for tag in ['base','merge','stable']:
        try:install_change(lab,tag,['save'])
        except Exception as e:errors.append(repr(e));emit(type='cell_error',tag=tag,error=repr(e),trace=traceback.format_exc())
    assert not errors,errors
finally:lab.close()
