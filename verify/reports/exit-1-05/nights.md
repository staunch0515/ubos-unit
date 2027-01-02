# Night log — consecutive clean simulation nights (VER-SIM-0001, EXIT-1-05)

One row per night, appended by the nightly workflow (`.github/workflows/nightly.yml`,
`verify/tools/night.py`) on the branch `nightly-log` and merged into `main` by the next
session. A night is clean when `ubos-sim` ran 10,000 seeds (the seed range moves with the
day) with 0 violations; the streak counts the consecutive clean nights ending with the row.
EXIT-1-05 needs a streak of 30. The properties column is the long property run of the night
and the replay column the corpus check on the three platforms (EXIT-1-08), which runs on
Sundays from 2026-10-14 on (the mutation shard too), within the Actions budget.

| Night (UTC) | Seeds | Violations | Verdict | Streak | Properties (100,000 cases each) | Replay corpus |
|---|---|---|---|---|---|---|
| 2026-10-06 | 207320000–207329999 | 0 | clean | 1 | 9 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-10-07 | 207330000–207339999 | 0 | clean | 2 | 9 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-10-15 | 207410000–207419999 | 0 | clean | 3 | 9 properties, 0 failures | no run |
| 2026-10-16 | 207420000–207429999 | 0 | clean | 4 | 10 properties, 0 failures | no run |
| 2026-10-17 | 207430000–207439999 | 0 | clean | 5 | 10 properties, 0 failures | no run |
| 2026-10-18 | 207440000–207449999 | 0 | clean | 6 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-10-19 | 207450000–207459999 | 0 | clean | 7 | 10 properties, 0 failures | no run |
| 2026-10-20 | 207460000–207469999 | 0 | clean | 8 | 10 properties, 0 failures | no run |
| 2026-10-21 | 207470000–207479999 | 0 | clean | 9 | 10 properties, 0 failures | no run |
| 2026-10-22 | 207480000–207489999 | 0 | clean | 10 | 10 properties, 0 failures | no run |
| 2026-10-23 | 207490000–207499999 | 0 | clean | 11 | 10 properties, 0 failures | no run |
| 2026-10-24 | 207500000–207509999 | 0 | clean | 12 | 10 properties, 0 failures | no run |
| 2026-10-25 | 207510000–207519999 | 0 | clean | 13 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-10-26 | 207520000–207529999 | 0 | clean | 14 | 10 properties, 0 failures | no run |
| 2026-10-27 | 207530000–207539999 | 0 | clean | 15 | 10 properties, 0 failures | no run |
| 2026-10-28 | 207540000–207549999 | 0 | clean | 16 | 10 properties, 0 failures | no run |
| 2026-10-29 | 207550000–207559999 | 0 | clean | 17 | 10 properties, 0 failures | no run |
| 2026-10-30 | 207560000–207569999 | 0 | clean | 18 | 10 properties, 0 failures | no run |
| 2026-10-31 | 207570000–207579999 | 0 | clean | 19 | 10 properties, 0 failures | no run |
| 2026-11-01 | 207580000–207589999 | 0 | clean | 20 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-11-02 | 207590000–207599999 | 0 | clean | 21 | 10 properties, 0 failures | no run |
| 2026-11-03 | 207600000–207609999 | 0 | clean | 22 | 10 properties, 0 failures | no run |
| 2026-11-04 | 207610000–207619999 | 0 | clean | 23 | 10 properties, 0 failures | no run |
| 2026-11-05 | 207620000–207629999 | 0 | clean | 24 | 10 properties, 0 failures | no run |
| 2026-11-06 | 207630000–207639999 | 0 | clean | 25 | 10 properties, 0 failures | no run |
| 2026-11-07 | 207640000–207649999 | 0 | clean | 26 | 10 properties, 0 failures | no run |
| 2026-11-08 | 207650000–207659999 | 0 | clean | 27 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-11-09 | 207660000–207669999 | 0 | clean | 28 | 10 properties, 0 failures | no run |
| 2026-11-10 | 207670000–207679999 | 0 | clean | 29 | 10 properties, 0 failures | no run |
| 2026-11-11 | 207680000–207689999 | 0 | clean | 30 | 10 properties, 0 failures | no run |
| 2026-11-12 | 207690000–207699999 | 0 | clean | 31 | 10 properties, 0 failures | no run |
| 2026-11-13 | 207700000–207709999 | 0 | clean | 32 | 10 properties, 0 failures | no run |
| 2026-11-14 | 207710000–207719999 | 0 | clean | 33 | 10 properties, 0 failures | no run |
| 2026-11-15 | 207720000–207729999 | 0 | clean | 34 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-11-16 | 207730000–207739999 | 0 | clean | 35 | 10 properties, 0 failures | no run |
| 2026-11-17 | 207740000–207749999 | 0 | clean | 36 | 10 properties, 0 failures | no run |
| 2026-11-18 | 207750000–207759999 | 0 | clean | 37 | 10 properties, 0 failures | no run |
| 2026-11-19 | 207760000–207769999 | 0 | clean | 38 | 10 properties, 0 failures | no run |
| 2026-11-20 | 207770000–207779999 | 0 | clean | 39 | 10 properties, 0 failures | no run |
| 2026-11-21 | 207780000–207789999 | 0 | clean | 40 | 10 properties, 0 failures | no run |
| 2026-11-22 | 207790000–207799999 | 0 | clean | 41 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-11-23 | 207800000–207809999 | 0 | clean | 42 | 10 properties, 0 failures | no run |
| 2026-11-24 | 207810000–207819999 | 0 | clean | 43 | 10 properties, 0 failures | no run |
| 2026-11-25 | 207820000–207829999 | 0 | clean | 44 | 10 properties, 0 failures | no run |
| 2026-11-26 | 207830000–207839999 | 0 | clean | 45 | 10 properties, 0 failures | no run |
| 2026-11-27 | 207840000–207849999 | 0 | clean | 46 | 10 properties, 0 failures | no run |
| 2026-11-28 | 207850000–207859999 | 0 | clean | 47 | 10 properties, 0 failures | no run |
| 2026-11-29 | 207860000–207869999 | 0 | clean | 48 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-11-30 | 207870000–207879999 | 0 | clean | 49 | 10 properties, 0 failures | no run |
| 2026-12-01 | 207880000–207889999 | 0 | clean | 50 | 10 properties, 0 failures | no run |
| 2026-12-03 | 207900000–207909999 | 0 | clean | 51 | 10 properties, 0 failures | no run |
| 2026-12-04 | 207910000–207919999 | 0 | clean | 52 | 10 properties, 0 failures | no run |
| 2026-12-05 | 207920000–207929999 | 0 | clean | 53 | 10 properties, 0 failures | no run |
| 2026-12-06 | 207930000–207939999 | 0 | clean | 54 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-12-07 | 207940000–207949999 | 0 | clean | 55 | 10 properties, 0 failures | no run |
| 2026-12-08 | 207950000–207959999 | 0 | clean | 56 | 10 properties, 0 failures | no run |
| 2026-12-09 | 207960000–207969999 | 0 | clean | 57 | 10 properties, 0 failures | no run |
| 2026-12-10 | 207970000–207979999 | 0 | clean | 58 | 10 properties, 0 failures | no run |
| 2026-12-11 | 207980000–207989999 | 0 | clean | 59 | 10 properties, 0 failures | no run |
| 2026-12-12 | 207990000–207999999 | 0 | clean | 60 | 10 properties, 0 failures | no run |
| 2026-12-13 | 208000000–208009999 | 0 | clean | 61 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-12-14 | 208010000–208019999 | 0 | clean | 62 | 10 properties, 0 failures | no run |
| 2026-12-15 | 208020000–208029999 | 0 | clean | 63 | 10 properties, 0 failures | no run |
| 2026-12-16 | 208030000–208039999 | 0 | clean | 64 | 10 properties, 0 failures | no run |
| 2026-12-17 | 208040000–208049999 | 0 | clean | 65 | 10 properties, 0 failures | no run |
| 2026-12-18 | 208050000–208059999 | 0 | clean | 66 | 10 properties, 0 failures | no run |
| 2026-12-19 | 208060000–208069999 | 0 | clean | 67 | 10 properties, 0 failures | no run |
| 2026-12-20 | 208070000–208079999 | 0 | clean | 68 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-12-21 | 208080000–208089999 | 0 | clean | 69 | 10 properties, 0 failures | no run |
| 2026-12-22 | 208090000–208099999 | 0 | clean | 70 | 10 properties, 0 failures | no run |
| 2026-12-23 | 208100000–208109999 | 0 | clean | 71 | 10 properties, 0 failures | no run |
| 2026-12-24 | 208110000–208119999 | 0 | clean | 72 | 10 properties, 0 failures | no run |
| 2026-12-25 | 208120000–208129999 | 0 | clean | 73 | 10 properties, 0 failures | no run |
| 2026-12-26 | 208130000–208139999 | 0 | clean | 74 | 10 properties, 0 failures | no run |
| 2026-12-27 | 208140000–208149999 | 0 | clean | 75 | 10 properties, 0 failures | macos-aarch64: 10000/10000, replays 1000/1000; linux-aarch64: 10000/10000, replays 1000/1000; linux-x86_64: 10000/10000, replays 1000/1000 |
| 2026-12-28 | 208150000–208159999 | 0 | clean | 76 | 10 properties, 0 failures | no run |
| 2026-12-29 | 208160000–208169999 | 0 | clean | 77 | 10 properties, 0 failures | no run |
| 2026-12-30 | 208170000–208179999 | 0 | clean | 78 | 10 properties, 0 failures | no run |
| 2026-12-31 | 208180000–208189999 | 0 | clean | 79 | 10 properties, 0 failures | no run |
| 2027-01-01 | 208190000–208199999 | 0 | clean | 80 | 10 properties, 0 failures | no run |
| 2027-01-02 | 208200000–208209999 | 0 | clean | 81 | 10 properties, 0 failures | no run |
