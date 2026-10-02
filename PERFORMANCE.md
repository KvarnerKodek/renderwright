# Render performance

`RENDER_BUDGET` (`crates/render/src/browser.rs`) is 3 s: the longest one screen, in one theme at one
breakpoint, may take to render after its spec changes. The time runs from the edited files on
disk to the PNG: `load`, HTML generation, opening a page, navigation, `document.fonts.ready` and the full-page
screenshot. The browser is long-lived and already warm; each render opens a fresh page in it.

`crates/render/tests/browser.rs` (`a_spacex_screen_renders_within_budget_after_a_spec_change`) measures it on
examples/spacex at both breakpoints:

```sh
RENDERWRIGHT_CHROME=$(tools/chromium.sh) cargo test -j2 -p renderwright-render --test browser -- --test-threads=1 --nocapture
```

| Spec | Cell | Build | Time |
|---|---|---|---|
| examples/spacex | screens/home/desktop/dark (1280×3938) | debug test profile | 437–616 ms over 3 runs |
| examples/spacex | screens/home/mobile/dark (390×7315) | debug test profile | 358–471 ms over 3 runs |

Machine: fleet project VM, 4 vCPU (Intel Core i9-9900K @ 3.60GHz), 7.7 GB RAM, Linux.
Browser: Playwright chrome-headless-shell build 1243 (Chrome 153.0.8010.12, Playwright 1.63.0).

PNG bytes are the same between renders on one machine and one Chromium build; `two_renders_of_one_spec_are_byte_identical`
checks minimal and both spacex home cells, warm and cold. They are not
promised across CPUs or builds.
