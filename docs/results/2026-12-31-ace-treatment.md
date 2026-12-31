# What recording ACE treatment costs

Issue #5: `ace.treat`, `ace.body` and `ace.vitals` (`docs/plugins.md`). Measured with
`tools/probes/rec_check.sh 144 acecost 5`: 144 AI fight for five minutes on the dev host (the one of
[the load check](2026-11-28-vr-load.md), so an upper bound), ACE 3.21.3, basic preset.

| | whole ACE poll | of it treatment, state, vitals | longest poll |
|---|---|---|---|
| before (wounds only, every man every 0.5 s) | 840 ms = 0.28 % | - | 3 ms |
| first version | 3784 ms = 1.26 % | not measured apart | 20 ms |
| state read only when something changed | 1614 ms = 0.54 % | 718 ms = 0.24 % | 7 ms |
| each man once a second, vitals every 20 s (as it is) | 934 ms = 0.31 % | 429 ms = 0.14 % | 4 ms |

The agreed limit was 0.1 % more than before; it is 0.03 % more. The fights differ from run to run
(60 to 100 wounded men), so take differences under 0.05 % for noise.

- **The first version** compared arrays that held a nil. In SQF such an array is not equal to itself, so
  the whole state of nearly every wounded man was read every second. Every value now has a default.
- **What the last step costs:** the wounds of another machine's men are seen up to 1 s late, before it was
  0.5 s. Those of the server's own men still come the frame after ACE makes them.
- `rec_check.sh acecost` now fails above 0.38 % (0.5 % before).

Not tested here: a person's treatment through ACE's menu, on a PC with the mod. The check calls the
code that ACE runs at the end of its progress bar, on headless clients with and without the mod.
