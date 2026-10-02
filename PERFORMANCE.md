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

Before is the base commit 8ee7f92; after is 72ae7dc. Both are examples/seatropy, screen home, dark theme, desktop and mobile at once, 5 repeats, release build.

| Step | Before (ms) | After (ms) | Speed-up |
|---|---:|---:|---:|
| `cold_launch_ms` | 91.21 | 101.99 | 0.9x |
| `load_ms` | 4.09 | 0.55 | 7.5x |
| `validate_ms` | 0.48 | 0.60 | 0.8x |
| `diff_ms` | 2.95 | 5.18 | 0.6x |
| `desktop.html_ms` | 1.43 | 1.20 | 1.2x |
| `mobile.html_ms` | 1.11 | 4.14 | 0.3x |
| `desktop.open_ms` | 119.23 | 79.21 | 1.5x |
| `desktop.screenshot_ms` | 450.48 | 227.81 | 2.0x |
| `desktop.export_ms` | 269.47 | 56.39 | 4.8x |
| `desktop.export_l0_ms` | 0.10 | 0.14 | 0.7x |
| `desktop.export_l1_ms` | 0.39 | 0.43 | 0.9x |
| `desktop.export_l2_ms` | 0.32 | 1.07 | 0.3x |
| `mobile.open_ms` | 98.74 | 95.72 | 1.0x |
| `mobile.screenshot_ms` | 262.98 | 241.32 | 1.1x |
| `mobile.export_ms` | 261.50 | 49.38 | 5.3x |
| `mobile.export_l0_ms` | 0.10 | 0.12 | 0.8x |
| `mobile.export_l1_ms` | 0.42 | 0.43 | 1.0x |
| `mobile.export_l2_ms` | 0.38 | 0.40 | 0.9x |
| `loop_ms` | 952.78 | 449.83 | 2.1x |

Machine: fleet project VM, 4 vCPU (Intel Core i9-9900K @ 3.60GHz), 7.7 GB RAM, Linux, shared host: CPU steal ran at
25–47% during some runs. The loop median moves between about 270 and 500 ms from run to run, and so does each step.
