"""Does a lock line of fdinfo carry stat's inode where it can carry another device?"""
import fcntl,os,sys
for path in sys.argv[1:]:
    f=open(path+'/held.sqlite','w'); fcntl.lockf(f,fcntl.LOCK_EX); s=os.stat(f.name)
    line=[l for l in open(f'/proc/self/fdinfo/{f.fileno()}') if l.startswith('lock:')][0]
    dev,ino=line.split()[6].rsplit(':',1); stat=f'{os.major(s.st_dev):02x}:{os.minor(s.st_dev):02x}'
    print(f'RESULT {path}: device lock {dev} stat {stat} same={dev==stat}; inode same={int(ino)==s.st_ino}')
