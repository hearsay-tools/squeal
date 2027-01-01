from extra import *
x=Trial('head');s=None
try:
 s=LocalServer(x);x.warm();d=x.d;(d/'gate').write_text('testFiles');(d/'longwait').touch();put(x.a/'b.test.mjs',x.body('hung',True));wait(lambda:(d/'held').exists(),10);at=ms()
 wait(lambda:'unreachable' in str(x.summary()),128);elapsed=ms()-at;log('HUNG',elapsed,x.summary(),x.cli('status','--full')[1][:770]);(d/'release').touch()
 wait(lambda:x.current(at),55);log('RECONNECTED',ms()-at,x.transitions(),x.summary(),x.wire().count('open'));assert 119000<elapsed<123000 and x.current(at)[0][1]=='fail'
finally:
 (x.d/'release').touch();x.stop()
 if s:s.end()
 sleep(.65);log('TIMER-left',x.processes())
