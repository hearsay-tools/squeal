
q1:

| tag | starts | watches | instances | by kind | file watches covered by their directory's | start: main-thread CPU ms (around watch) | start: scan's own CPU ms | start: wall ms | first pass candMs | RSS MiB 30 s after |
|---|---|---|---|---|---|---|---|---|---|---|
| bef | 3 | 31743 (31743–31743) | 1 | file:tree 27084, dir:tree 4656, dir:node_modules 3 | 27084 | 2534 (2267–3302) | – | 2600 (2353–3496) | 389 (334–399) | 405 (350–706) |
| aft | 3 | 4659 (4659–4659) | 1 | dir:tree 4656, dir:node_modules 3 | 0 | 329 (308–355) | 294 (279–323) | 329 (308–356) | 315 (301–321) | 241 (240–241) |
| bef22 | 3 | 31743 (31743–31743) | 1 | file:tree 27084, dir:tree 4656, dir:node_modules 3 | 27084 | 3162 (2918–3303) | – | 3267 (3033–3413) | 354 (347–373) | 300 (298–300) |
| aft22 | 3 | 4659 (4659–4659) | 1 | dir:tree 4656, dir:node_modules 3 | 0 | 381 (379–387) | 336 (333–339) | 386 (381–392) | 303 (281–307) | 173 (173–173) |

q1rep:

| tag | starts | watches | instances | by kind | file watches covered by their directory's | start: main-thread CPU ms (around watch) | start: scan's own CPU ms | start: wall ms | first pass candMs | RSS MiB 30 s after |
|---|---|---|---|---|---|---|---|---|---|---|
| aft | 3 | 4659 (4659–4659) | 1 | dir:tree 4656, dir:node_modules 3 | 0 | 327 (324–335) | 299 (297–306) | 328 (325–336) | 293 (289–317) | 240 (190–243) |
| rep | 3 | 4659 (4659–4659) | 1 | dir:tree 4656, dir:node_modules 3 | 0 | 393 (388–427) | 331 (329–363) | 394 (389–428) | 330 (310–332) | 241 (241–245) |

| case | bef | aft | rep |
|---|---|---|---|
| write | 1/1 1/1 1/1 watch; batch 130 (126–132) ms; rev watch 0.3 s, watch 0.3 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 125 (122–127) ms; rev watch 0.2 s, watch 0.3 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 126 (125–127) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s |
| atomic | 1/1 1/1 1/1 watch; batch 156 (152–177) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 145 (143–148) ms; rev watch 0.3 s, watch 0.3 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 147 (142–152) ms; rev watch 0.3 s, watch 0.3 s, watch 0.2 s |
| rename-file | 2/2 2/2 2/2 watch; batch 144 (142–146) ms; rev watch 0.2 s, watch 0.3 s, watch 0.3 s | 2/2 2/2 2/2 watch; batch 145 (131–146) ms; rev watch 0.3 s, watch 0.2 s, watch 0.3 s | – |
| delete-file | 1/1 1/1 1/1 watch; batch 138 (137–142) ms; rev watch 0.3 s, watch 0.2 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 136 (133–140) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s | – |
| rename-dir | 6/6 6/6 6/6 watch; batch 194 (192–215) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | 6/6 6/6 6/6 watch; batch 177 (175–188) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | – |
| write-in-renamed | 1/1 1/1 1/1 watch; batch 129 (125–138) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 132 (130–134) ms; rev watch 0.3 s, watch 0.2 s, watch 0.2 s | – |
| delete-dir | 3/3 3/3 3/3 watch; batch 162 (162–166) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | 3/3 3/3 3/3 watch; batch 169 (164–170) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | – |
| new-dir | 3/3 3/3 3/3 watch; batch 180 (172–183) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | 3/3 3/3 3/3 watch; batch 162 (158–180) ms; rev watch 0.2 s, watch 0.3 s, watch 0.3 s | 3/3 3/3 3/3 watch; batch 170 (167–175) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s |
| new-dir-late-write | 1/1 1/1 1/1 watch; batch 137 (136–150) ms; rev watch 0.3 s, watch 0.2 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 128 (121–130) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 133 (133–135) ms; rev watch 0.2 s, watch 0.2 s, watch 0.3 s |
| checkout-100 | 100/100 100/100 100/100 watch; batch 238 (212–260) ms; rev watch 0.4 s, watch 0.4 s, watch 0.4 s | 100/100 100/100 100/100 watch; batch 212 (209–246) ms; rev watch 0.3 s, watch 0.3 s, watch 0.4 s | 100/100 100/100 100/100 watch; batch 247 (235–251) ms; rev watch 0.4 s, watch 0.4 s, watch 0.4 s |
| via-symlinked-dir | 2/2 2/2 2/2 watch; batch 148 (148–149) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | 2/2 2/2 2/2 watch; batch 138 (138–142) ms; rev watch 0.2 s, watch 0.3 s, watch 0.2 s | 2/2 2/2 2/2 watch; batch 148 (146–149) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s |
| behind-linked-dir | 1/1 1/1 1/1 watch; batch 139 (132–144) ms; rev watch 0.2 s, watch 0.3 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 137 (132–140) ms; rev watch 0.3 s, watch 0.2 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 140 (135–147) ms; rev watch 0.3 s, watch 0.2 s, watch 0.3 s |
| behind-linked-dir-new | 1/1 1/1 1/1 watch; batch 152 (143–153) ms; rev watch 0.2 s, watch 0.3 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 138 (134–138) ms; rev watch 0.3 s, watch 0.3 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 136 (134–139) ms; rev watch 0.2 s, watch 0.2 s, watch 0.3 s |
| hard-link-elsewhere | 1/1 1/1 1/1 watch; batch 125 (124–127) ms; rev watch 0.2 s, watch 0.2 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 121 (116–121) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 124 (117–126) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s |
| mmap | 0/1 0/1 0/1 watch; missed; rev interval 27.8 s, interval 27.9 s, interval 27.9 s | 0/1 0/1 0/1 watch; missed; rev interval 27.8 s, interval 27.8 s, interval 27.7 s | 0/1 0/1 0/1 watch; missed; rev interval 27.9 s, interval 27.9 s, interval 27.7 s |
| gi-setup | 1/1 1/1 1/1 watch; batch 176 (161–185) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 163 (151–163) ms; rev watch 0.2 s, watch 0.3 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 166 (163–166) ms; rev watch 0.3 s, watch 0.3 s, watch 0.3 s |
| gi-exclude | 1/1 1/1 1/1 watch; batch 2819 (2734–3009) ms; rev watch 3.0 s, watch 3.1 s, watch 2.9 s | 1/1 1/1 1/1 watch; batch 278 (274–284) ms; rev watch 0.4 s, watch 0.4 s, watch 0.4 s | 1/1 1/1 1/1 watch; batch 273 (272–282) ms; rev watch 0.4 s, watch 0.4 s, watch 0.4 s |
| gi-excluded-write | 0/1 0/1 0/1 watch; missed; rev interval 28.6 s, interval 28.9 s, interval 28.8 s | 0/1 0/1 0/1 watch; missed; rev interval 28.5 s, interval 28.3 s, interval 28.3 s | 0/1 0/1 0/1 watch; missed; rev interval 28.5 s, interval 28.4 s, interval 28.4 s |
| gi-include | 1/2 1/2 1/2 watch; missed; rev 1/2, 1/2, 1/2 | 1/2 1/2 1/2 watch; missed; rev 1/2, 1/2, 1/2 | 1/2 1/2 1/2 watch; missed; rev 1/2, 1/2, 1/2 |
| gi-included-write | 1/1 1/1 1/1 watch; batch 130 (130–138) ms; rev watch 0.2 s, watch 0.2 s, watch 0.3 s | 1/1 1/1 1/1 watch; batch 130 (125–132) ms; rev watch 0.2 s, watch 0.2 s, watch 0.2 s | 1/1 1/1 1/1 watch; batch 131 (131–132) ms; rev watch 0.3 s, watch 0.3 s, watch 0.2 s |
| nested-repo | none (correct when absent): 0/1 0/1 0/1 watch; missed; rev 0/1, 0/1, 0/1 | none (correct when absent): 0/1 0/1 0/1 watch; missed; rev 0/1, 0/1, 0/1 | none (correct when absent): 0/1 0/1 0/1 watch; missed; rev 0/1, 0/1, 0/1 |
| nested-repo-write | none (correct when absent): 0/1 0/1 0/1 watch; missed; rev 0/1, 0/1, 0/1 | none (correct when absent): 0/1 0/1 0/1 watch; missed; rev 0/1, 0/1, 0/1 | none (correct when absent): 0/1 0/1 0/1 watch; missed; rev 0/1, 0/1, 0/1 |

| tag | update() adding an exclusion: main-thread CPU ms | update() wall ms | n | rescan window: main-thread CPU s | rescan window: wall s to quiet |
|---|---|---|---|---|---|
| bef | 2320.5 (2092–2636.8) | 2393.1 (2161.7–2722.3) | 9 | 2.69 (2.62–2.87) | 10.4 (10.4–10.4) |
| aft | 5.9 (2–7) | 6 (2.3–7) | 9 | 0.45 (0.44–0.49) | 7.4 (7.4–7.4) |
| bef22 | 3216.6 (2924.1–3429.3) | 3319.4 (3007.2–3520.6) | 3 | 3.88 (3.46–4.04) | 11.4 (10.4–11.4) |
| aft22 | 10.4 (4.6–11.7) | 12 (4.8–12.5) | 3 | 0.55 (0.5–0.65) | 7.4 (7.4–8.4) |
| rep | 6 (2–8) | 6 (2.1–7.6) | 9 | 0.46 (0.45–0.49) | 7.4 (7.4–7.4) |

Limit run, aft: 15 daemons; totals {"userWatches":1,"userInstances":2}

| root | watches | instances | refused note logged | start CPU ms |
|---|---|---|---|---|
| repo | 4695 | 1 | 0 | 358 |
| wt1 | 4674 | 1 | 0 | 367 |
| wt2 | 4674 | 1 | 0 | 351 |
| wt3 | 4674 | 1 | 0 | 489 |
| wt4 | 4674 | 1 | 0 | 435 |
| wt5 | 4674 | 1 | 0 | 349 |
| wt6 | 4674 | 1 | 0 | 341 |
| wt7 | 4674 | 1 | 0 | 372 |
| wt8 | 4674 | 1 | 0 | 353 |
| wt9 | 4674 | 1 | 0 | 348 |
| wt10 | 4674 | 1 | 0 | 366 |
| wt11 | 4674 | 1 | 0 | 367 |
| wt12 | 4674 | 1 | 0 | 340 |
| wt13 | 4674 | 1 | 0 | 383 |
| wt14 | 13 | 1 | 1 | 448 |

| root | write | trigger | write to revision s | kept by a watch batch ms |
|---|---|---|---|---|
| wt14 | 1 | interval | 7.39 | – |
| wt1 | 1 | watch | 0.28 | 120 |
| wt14 | 2 | interval | 20.58 | – |
| wt1 | 2 | interval | 0.21 | – |
| wt14 | 3 | interval | 20.54 | – |
| wt1 | 3 | interval | 0.23 | – |
