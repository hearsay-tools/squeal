from probe import *
def smoke(args):
 try:one('539',*args)
 except Exception:traceback.print_exc()
with concurrent.futures.ThreadPoolExecutor(2) as pool:
 list(pool.map(smoke,[(r,b,c,p) for r in ['node-test','vitest'] for b in [False,True] for c,p in [('edit','fence'),('create','drop-fence'),('env','drop-during'),('edit','cold')]]))
