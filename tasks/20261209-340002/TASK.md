# Bench on EC2

- STATUS: OPEN
- PRIORITY: 50

Run make bench on EC2 (nice 19) and record ns per op on the design
page. Measure allocations per op once warm with a heap profiler; tests
cannot count them because unsafe_code is forbidden.
