# Render performance

`RENDER_BUDGET` (`crates/render/src/browser.rs`) is 3 s: the longest one screen, in one theme at one
breakpoint, may take to render after its spec changes. The time runs from the edited files on
disk to the PNG: `load`, HTML generation, opening a page, navigation, `document.fonts.ready` and the full-page
screenshot. The browser is long-lived and already warm; its pages are reused between renders.

`crates/render/tests/browser.rs` (`a_spacex_screen_renders_within_budget_after_a_spec_change`) measures it on
examples/spacex at both breakpoints:

```sh
RENDERWRIGHT_CHROME=$(tools/chromium.sh) cargo test -j2 -p renderwright-render --test browser -- --test-threads=1 --nocapture
```

| Spec | Cell | Build | Time |
|---|---|---|---|
| examples/spacex | screens/home/desktop/dark (1280×3971) | debug test profile | 637–962 ms over 3 runs |
| examples/spacex | screens/home/mobile/dark (390×7793) | debug test profile | 538–808 ms over 3 runs |

Machine: fleet project VM, 4 vCPU (Intel Core i9-9900K @ 3.60GHz), 7.7 GB RAM, Linux.
Browser: Playwright chrome-headless-shell build 1243 (Chrome 153.0.8010.12, Playwright 1.63.0).

PNG bytes are the same between renders on one machine and one Chromium build; `two_renders_of_one_spec_are_byte_identical`
checks minimal and both spacex home cells, warm and cold. They are not
promised across CPUs or builds.

## Agent loop benchmark

`crates/render/src/bin/bench.rs` times the agent loop on an example: an edited spec on disk is loaded, then
rendered and exported (L0/L1/L2) at every breakpoint at once, with the browser warm. It also times cold browser
launch, load, validation, diff and HTML generation on their own. Each figure is the median over `--repeat` runs.

```sh
cargo build --release -j2 -p renderwright-render --bin bench
RENDERWRIGHT_CHROME=$(tools/chromium.sh) ./target/release/bench examples/seatropy --breakpoints desktop,mobile --theme dark --repeat 5 --format json
```

Before is the base commit 8ee7f92; after is HEAD. Both are examples/seatropy, screen home, dark theme, desktop and mobile at once, 5 repeats, release build. `load_ms` is measured after an edit each repeat (not a repeated unedited read), since that is what an agent's loop actually pays for; a repeated unedited read instead hits the in-process parse cache (`crates/spec/src/io.rs`) and reads far faster.

| Step | Before (ms) | After (ms) | Speed-up |
|---|---:|---:|---:|
| `cold_launch_ms` | 91.21 | 126.44 | 0.7x |
| `load_ms` | 4.09 | 1.49 | 2.7x |
| `validate_ms` | 0.48 | 0.50 | 1.0x |
| `diff_ms` | 2.95 | 4.58 | 0.6x |
| `desktop.html_ms` | 1.43 | 1.60 | 0.9x |
| `mobile.html_ms` | 1.11 | 1.03 | 1.1x |
| `desktop.open_ms` | 119.23 | 92.73 | 1.3x |
| `desktop.screenshot_ms` | 450.48 | 245.27 | 1.8x |
| `desktop.export_ms` | 269.47 | 66.96 | 4.0x |
| `desktop.export_l0_ms` | 0.10 | 0.14 | 0.7x |
| `desktop.export_l1_ms` | 0.39 | 0.63 | 0.6x |
| `desktop.export_l2_ms` | 0.32 | 0.36 | 0.9x |
| `mobile.open_ms` | 98.74 | 80.98 | 1.2x |
| `mobile.screenshot_ms` | 262.98 | 225.05 | 1.2x |
| `mobile.export_ms` | 261.50 | 87.56 | 3.0x |
| `mobile.export_l0_ms` | 0.10 | 0.11 | 0.9x |
| `mobile.export_l1_ms` | 0.42 | 0.48 | 0.9x |
| `mobile.export_l2_ms` | 0.38 | 0.41 | 0.9x |
| `loop_ms` | 952.78 | 324.57 | 2.9x |

The ticket's bar is 3x on `loop_ms`; this run reaches 2.9x, not 3x. A same-session A/B at `--repeat 15`,
alternating between the pre-phase-6 commit (45e638a) and HEAD, found HEAD no clearly faster than 45e638a
(323–496 ms at HEAD against 376–480 ms at 45e638a); `loop_ms` medians across runs of this bench range from
about 230 to 500 ms on this host. `cold_launch_ms`, `validate_ms` and `diff_ms` touch no code this branch
changed; their before/after numbers move inside that same run-to-run noise, not from a real slowdown.

An agent reaches this loop's render+export saving through the MCP `snapshot` tool (and the server's
`GET /v1/specs/{id}/snapshot`), which renders and exports a cell from one page load, same as this benchmark;
the separate `render` and `export` tools still each open their own page.

Machine: fleet project VM, 4 vCPU (Intel Core i9-9900K @ 3.60GHz), 7.7 GB RAM, Linux, shared host: CPU steal ran at
9–47% across runs in this session.
