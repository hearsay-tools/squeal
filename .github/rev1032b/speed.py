"""One host, same fixture and delay, actual comparisons before timing claims."""
from full import *
lab=Lab();errors=[]
try:
    for tag in ['stable','merge','base']:
        try:sequence(lab,tag)
        except Exception as e:errors.append(repr(e));emit(type='cell_error',tag=tag,error=repr(e),trace=traceback.format_exc())
    assert not errors,errors
finally:lab.close()
